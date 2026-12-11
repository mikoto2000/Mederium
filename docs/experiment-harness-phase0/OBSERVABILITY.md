# 観測・成果物契約

## 現在の取得可否

| 対象 | 現状の取得・根拠 | 実験で補うもの |
|---|---|---|
| ターン開始／完了 | C5 の turnStart/turnEnd と G2 の begin/terminal outcome | 正常数、耐久 watermark、欠損時の DB 照合 |
| 発言／行動 | 通常の公開 timeline、公開行動の現在値・DB。C5 の行動種別 | 全期間の確定公開本文と行動履歴を版付きイベントへ。通常 timeline は最大1000行 |
| 発言権・元気 | C5 の decision、lotteryCandidate/lottery、residentStart/End、recovery | 既存順序と確定発話の相関、追加計算なし |
| 推論開始／成功／失敗 | C5 execution の予約・受領・精算など。厳密な送信境界は ledger/transport、時間は profile の LlmRequest 等 | execution ID で dispatch/terminal と計測を結合。予約を送信と数えない |
| モデル・接続先／履歴 | 設定と immutable execution、usage report の集約。C5 に生の接続名・モデル名なし | 承認した別名と版、切替差分の耐久記録 |
| 入出力 token と時間 | C5 と usage report に token/根拠、profile に経過時間。部分値・Unknown・推定あり | 根拠・revision を継承。profile 欠損時は欠測 |
| 生リクエスト／応答 | C5/通常 profile から採取不可。gateway/transport の検証境界から限定拡張可能 | 許可した論理本文のみ。raw header、任意レスポンス、思考トークン本文は採取対象外 |
| 記憶整理前の累積要約・対象経験・整理後の累積要約／成否 | Inspector の detail/step、DB の記憶/source/job/step。C5 の数値だけでは本文を復元できない | 一つの job と承認範囲で、選んだ source/candidate/commit を関連付け。失敗時は旧 head の維持と結果コード |
| 世界・場所・住人 | Tauri の snapshot と G2 の定義・公開状態。snapshot は通常表示用 | 詳細を別スナップショットへ。ハーネスには製品型を透過しない |

根拠は [C5形式](../design/DIAGNOSTIC_TRACE_FORMAT.md)・[profile](../../crates/mederium-desktop/src/profile.rs)・[公開投影](../../crates/mederium-desktop/src/resource_player.rs)・[usage集計](../../crates/mederium-desktop/src/resource_ledger/usage_report.rs)・[Inspector](../../crates/mederium-desktop/src/memory/inspector.rs)・[gateway](../../crates/mederium-desktop/src/resource_gateway.rs)。

## 実験イベントの提案

共通エンベロープを JSONL に保存する。例の `product` と `payload` は製品側の契約。

```json
{"schemaVersion":1,"eventId":"trial-a:41","seq":41,"experimentId":"exp-a","trialId":"trial-a","sessionId":"session-b","recordedAt":"2026-12-11T00:00:00Z","sessionElapsedMs":7800,"product":"mederium","kind":"mederium.turnCommitted","payloadVersion":1,"refs":{"progress":{"unit":"completed_turn","index":500},"turnId":"turn-500","snapshotId":null,"executionIds":[]},"payload":{"turnNumber":500,"outcome":"silent"}}
```

- 試行の耐久イベントは単一 writer が `seq` を割当て、再起動後も連続させる。重複は trialId+seq とハッシュで照合する。時刻は UTC と process 内単調経過を区別し、並列処理の発生順を壁時計から推定しない。snapshot event は直前の cursor と snapshot ID、DB watermark を結ぶ。原本 C5 の runId/recordSequence と execution stage/usage revision は別フィールドで保持する。
- 少数の確定マイルストーンは耐久 journal から再出力できるようにする。詳細は既存 bounded writer/別採取 spool を利用し、上限・欠番・破損・終了マーカーを独立で検査する。必須資料が欠落したら実験を停止または「評価不能」と記録し、計測値や本文を補作しない。順序はソースの cursor も付ける。Unknown は0へ変換しない。集計は execution と口座別の最新 revision を採る。
- `metadata` は既定。 `publicTranscript`、`memoryDiffs`、`llmLogicalIO` は個別 opt-in、対象 phase/用途/件数/バイト/期間の上限を持つ。本文は分離保管しイベントは ID/digest のみ。秘密の可能性を排除できない値は保存せず省略理由を記録。記録のための追加推論やゲーム時計/乱数消費は発生させない。既存の通常版、C5、profile の形式は維持。未知の major は実行・評価を拒否し、同じ major の未知な任意イベントは保持して飛ばせる。

## チェックポイントと保存レイアウト

```text
experiments/<experiment-id>/
  plan.json
  trials/<trial-id>/
    manifest.json
    journal.sqlite
    events/part-*.jsonl
    diagnostics/
    private/
    checkpoints/<id>/manifest.json
    checkpoints/<id>/state/
    evaluation/
```

ReadyStopped の owner lease を保持し、SQLite の整合コピーを staging へ作る。必要な DB 外データがあれば同じ境界で含める。manifest に製品/スキーマ/DB 世代・ビルド SHA、計画 hash、経路とモデル設定の版、相対ファイル一覧/hash、時間、正常数と物理番号、進行/イベント watermark、精算境界を記録し、flush・検証後に公開する。途中ファイルは再開対象から除外。外部の予算 journal、OS キー、申請済みの利用許可は checkpoint に内包しない。旧 snapshot を新試行へ分岐しても、既消費と不明保留を現在の予算正本と照合する。再開前に破損、リンク・パス外参照、予期しないファイル、schema 互換性を検証し、現在試行を上書きしない。[隔離と復元](SECURITY_AND_ISOLATION.md)
