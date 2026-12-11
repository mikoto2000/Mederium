# 外部操作契約

EH-D01 の採用契約。子プロセスの標準入出力を継承し、UTF-8 の1行 JSON を使用する。標準エラーは固定診断コード。コマンドは直列に受理し、実行中も status/停止要求を受け付ける。要求は `protocolVersion`、`trialId`、`operationId`、`method`、`expectedRevision`（変更時）、型付き `params`。応答は `operationId`、`stateRevision`、`accepted|completed|rejected`、`result` または固定エラー。未対応 major・未知コマンド・余分な引数・サイズ超過は拒否する。標準出力でモデル本文を返さない。

| 操作 | 入力 | 出力・条件 |
|---|---|---|
| hello / status | client version、試行 ID | 能力、owner epoch、進行単位、state/revision、現在の turn ID/連番、最後の確定 ID/番号、正常数、pending 操作、hold/usage の概要、停止理由 |
| initialize | 凍結済み definitions digest、設定版、許可参照 | 空の実験 DB を準備し Paused。既存試行を上書きしたら衝突 |
| advance | `unit: completed_turn`、絶対 `target`、実験 phase、凍結した停止方針の参照、有限の予算/期限参照 | `accepted` 後に Running。手前から同じ目標へ進め、達成済みなら実行なし。不整合な低い目標は拒否 |
| pause / stop | 留める理由 | 新サイクル admission を閉じ Draining。pause は計画を残し、stop は実行許可も失効。共に保存済み結果を返す |
| previewChange / applyChange | 明示対象住人と設定参照・版、差分 digest、承認参照 | 適合性、予算と送信先、影響のある記憶作業を返す。適用は ReadyStopped と一致した差分に限り一括確定。自動再開なし |
| observe | 採取対象、期待する確定境界 | observation ID、digest、watermark または欠測理由。稼働中も確定版から取得可能。 |
| checkpoint | 静止境界 revision、期待する正常数 | 完全 checkpoint の manifest ID、digest、event と journal の watermark。ファイル名は内部生成 |
| resume / restore | plan digest、checkpoint ID または現行 journal、再承認参照 | 安全性を再照合。restore は空の分岐 root へ構築して Paused。resume は明示された残目標に対してのみ admission を開く |
| events | `afterSeq`、上限 | 不変イベント、次cursor、確定watermark、欠損情報 |

## 実行状態と確定境界

`Empty → Paused → Running → Draining → ReadyStopped` が正常系。初期 Paused と復元後 Paused は点検・承認済みの場合のみ ReadyStopped 相当。予算・タイムアウト・Unknown・異常終了は `Blocked`。復旧処理後に改めて ReadyStopped を判定する。ReadyStopped は **新しい推論の admission が閉じ、driver lease と Memory/派生活動・DB 書込が idle、DB が Paused/Stopped かつ intent なし、未終了ターンなし、当該実行の通信・結果・usage/口座別精算が確定し、対象となる未確定利用・関連処理がない** 状態。ローカルで停止を証明できない場合、クライアントのキャンセルや応答切断だけで成立させない。通常の pause/stop と別に、期限内の graceful drain が失敗したら現行の取消/復旧を起動し Blocked を返す。異常時に封印する調査用 DB は ReadyStopped の再開チェックポイントと区別する。

**ちょうど N。** 正常に commit した `spoken` または `silent` を DB の確定 receipt で一度だけ数える。失敗、中断、休眠、準備専用、memory-only は除外する。毎サイクルの準備・記憶・計数・生成より前に、同じ owner の admission 境界内で永続目標と確定数を比較する。目標到達・停止要求、または後述の分類と方針による停止時は次のサイクルを受理しない。最終 commit 後にプロセスが落ちても、DB の正常数を再照合してから admission を開く。正常数と物理連番は両方保存する。実験方針による継続は同じ送信の再実行を含まない。[確定の根拠](../../crates/mederium-desktop/src/generation2/turns.rs)

## 異常の分類と実験方針

worker は製品の復旧・記憶保全・会計・経路ガードを優先し、確定済みの結果に `continuable` または `blocking` を付ける。分類不明は `blocking`。アダプターとハーネスはより厳しく停止できる。

| 分類 | 条件と例 | 遷移 |
|---|---|---|
| `continuable` | 終了・利用量・該当口座の精算が確認され、DB 安全・製品側の進行条件が成立。確定した生成失敗、終端確認済みの一時通信エラー、旧記憶を保全して安全に終えた整理失敗、製品契約で解決済みの異常が候補 | 記録し、方針が許せば次の正規サイクルへ。停止を選んだ場合は Draining → ReadyStopped を再判定 |
| `blocking` | リモート終端不明、未確定・未精算の利用、DB 不整合、上限到達・超過のおそれ、利用権・owner・排他の喪失、安全に必要な状態・成果物の破損。製品側の guard が残る場合も含む | admission を閉じ、確定できる処理を drain し Blocked。製品の復旧後に、権限・予算・整合性を再照合して明示再開 |

`continuableFailures.mode` は `stop-first`、`record-and-continue`、`stop-after-consecutive`、`stop-after-total`。後二者は正整数の `threshold` に達した時点で停止する。初回600ターンは `stop-first`。確定した異常 ID を試行内で一度ずつ計数し、同一サイクルの派生ログを多重計数しない。連続数は異常のない正常完了サイクルでリセットし、休眠・途中再起動・phase 変更では保持する。累積数は試行内で保持する。異常が出たら worker は次回 admission を保留し、ハーネスが凍結した方針で判断する。再度開く前に、結果・カウンタ・方針の判定を耐久記録と照合する。判断未確定や owner 喪失時は保留を維持する。継続は確定境界から新しい正規処理に進むこと。同じ推論の再送や、完了不明の外部処理を実験設定で実行することはできない。失敗は正常ターンに加算しない。

**再送とクラッシュ。** 試行内で operation ID・正規化入力 digest・期待 revision・状態・receipt を耐久化。既知 ID の同一入力は先に記録済みの受付/結果を返し、入力が変わった再使用は `IdConflict`。DB 変更と操作 receipt は同一 transaction か復旧時に一意に照合できる記録を残す。ファイル公開は staging とハッシュ/manifest で再照合。スナップショットに journal の watermark を記録する。電源断、EOF、owner 喪失時は admission を閉じて残処理を照合し、完了不明の外部送信を再発行しない。単なる接続再確立は同じ operation の status を照会する。provider execution ID は操作 ID と別で、既存 ID の自動再送は常に禁止。必要な復旧は別の明示承認・新 reservation・新 execution ID。Unknown と過去の hold は保持する。

主なエラーは `VersionMismatch`、`UnsupportedCapability`、`InvalidInput`、`StaleRevision`、`IdConflict`、`Busy`、`QuiescenceRequired`、`ReadinessBlocked`、`BudgetLimit`、`ResourceUnavailable`、`UnresolvedExecution`、`ArtifactIncomplete`、`IncompatibleSnapshot`。返却は安全な理由コード・再照合に必要な ID・現在 revision に限る。[安全性](SECURITY_AND_ISOLATION.md)

## 将来の判断待ち

製品が capability を提供する場合、確定した判断境界で `AwaitingDecision` に遷移できる。未解決障害の `Blocked` と別の状態とし、進行を保留したまま `decisionId`、状態版、許容選択肢、必要な関連情報、期限を提示する。製品別アダプターが内容を解釈し、ハーネスは人間または事前承認済みの限定ポリシーへ渡す。応答は判断 ID、操作 ID、期待状態版、選択肢を束縛する。製品が有効性・期限・権限を検証して一度だけ確定し、進行を再開できる。古い判断や確定後の別応答は拒否し、同一操作 ID の再送は既存 receipt を返す。判断不能、期限切れ、介入しないという選択を別に記録する。記事・会話・生成結果はデータとして扱い、操作命令に解釈しない。この capability とポリシー実行は初期 Mederium の対象外。
