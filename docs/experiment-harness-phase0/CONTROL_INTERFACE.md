# 外部操作契約

提案。子プロセスの標準入出力を継承し、UTF-8 の1行 JSON を使用する。標準エラーは固定診断コード。コマンドは直列に受理し、実行中も status/停止要求を受け付ける。要求は `protocolVersion`、`trialId`、`operationId`、`method`、`expectedRevision`（変更時）、型付き `params`。応答は `operationId`、`stateRevision`、`accepted|completed|rejected`、`result` または固定エラー。未対応 major・未知コマンド・余分な引数・サイズ超過は拒否する。標準出力でモデル本文を返さない。

| 操作 | 入力 | 出力・条件 |
|---|---|---|
| hello / status | client version、試行 ID | 能力、owner epoch、進行単位、state/revision、現在の turn ID/連番、最後の確定 ID/番号、正常数、pending 操作、hold/usage の概要、停止理由 |
| initialize | 凍結済み definitions digest、設定版、許可参照 | 空の実験 DB を準備し Paused。既存試行を上書きしたら衝突 |
| advance | `unit: completed_turn`、絶対 `target`、実験 phase、有限の予算/期限参照 | `accepted` 後に Running。手前から同じ目標へ進め、達成済みなら実行なし。不整合な低い目標は拒否 |
| pause / stop | 留める理由 | 新サイクル admission を閉じ Draining。pause は計画を残し、stop は実行許可も失効。共に保存済み結果を返す |
| previewChange / applyChange | 明示対象住人と設定参照・版、差分 digest、承認参照 | 適合性、予算と送信先、影響のある記憶作業を返す。適用は ReadyStopped と一致した差分に限り一括確定。自動再開なし |
| checkpoint | 静止境界 revision、期待する正常数 | manifest ID、digest、event watermarks。ファイル名は内部生成 |
| resume / restore | plan digest、checkpoint ID または現行 journal、再承認参照 | 安全性を再照合。restore は空の分岐 root へ構築して Paused。resume は明示された残目標に対してのみ admission を開く |
| events | `afterSeq`、上限 | 不変イベント、次cursor、確定watermark、欠損情報 |

## 実行状態と確定境界

`Empty → Paused → Running → Draining → ReadyStopped` が正常系。初期 Paused と復元後 Paused は点検・承認済みの場合のみ ReadyStopped 相当。予算・タイムアウト・Unknown・異常終了は `Blocked`。復旧処理後に改めて ReadyStopped を判定する。ReadyStopped は **新しい推論の admission が閉じ、driver lease と Memory/派生活動・DB 書込が idle、DB が Paused/Stopped かつ intent なし、未終了ターンなし、当該実行の通信・結果・usage/口座別精算が確定し、対象となる未確定利用・関連処理がない** 状態。ローカルで停止を証明できない場合、クライアントのキャンセルや応答切断だけで成立させない。通常の pause/stop と別に、期限内の graceful drain が失敗したら現行の取消/復旧を起動し Blocked を返す。異常時に封印する調査用 DB は ReadyStopped の再開チェックポイントと区別する。

**ちょうど N。** 正常に commit した `spoken` または `silent` を DB の確定 receipt で一度だけ数える。失敗、中断、休眠、準備専用、memory-only は除外する。毎サイクルの準備・記憶・計数・生成より前に、同じ owner の admission 境界内で永続目標と確定数を比較する。目標到達・異常・停止要求なら次のサイクルを受理しない。最終 commit 後にプロセスが落ちても、DB の正常数を再照合してから admission を開く。正常数と物理連番は両方保存する。予期しない失敗を補う自走リトライは初回の既定にしない。[確定の根拠](../../crates/mederium-desktop/src/generation2/turns.rs)

**再送とクラッシュ。** 試行内で operation ID・正規化入力 digest・期待 revision・状態・receipt を耐久化。既知 ID の同一入力は先に記録済みの受付/結果を返し、入力が変わった再使用は `IdConflict`。DB 変更と操作 receipt は同一 transaction か復旧時に一意に照合できる記録を残す。ファイル公開は staging とハッシュ/manifest で再照合。スナップショットに journal の watermark を記録する。電源断、EOF、owner 喪失時は admission を閉じて残処理を照合し、完了不明の外部送信を再発行しない。単なる接続再確立は同じ operation の status を照会する。provider execution ID は操作 ID と別で、既存 ID の自動再送は常に禁止。必要な復旧は別の明示承認・新 reservation・新 execution ID。Unknown と過去の hold は保持する。

主なエラーは `VersionMismatch`、`UnsupportedCapability`、`InvalidInput`、`StaleRevision`、`IdConflict`、`Busy`、`QuiescenceRequired`、`ReadinessBlocked`、`BudgetLimit`、`ResourceUnavailable`、`UnresolvedExecution`、`ArtifactIncomplete`、`IncompatibleSnapshot`。返却は安全な理由コード・再照合に必要な ID・現在 revision に限る。[安全性](SECURITY_AND_ISOLATION.md)
