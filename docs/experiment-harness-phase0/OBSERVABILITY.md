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

## 実験イベント契約

共通エンベロープを JSONL に保存する。例の `product` と `payload` は製品側の契約。

```json
{"schemaVersion":1,"eventId":"trial-a:41","seq":41,"experimentId":"exp-a","trialId":"trial-a","sessionId":"session-b","recordedAt":"2026-12-11T00:00:00Z","sessionElapsedMs":7800,"product":"mederium","kind":"mederium.turnCommitted","payloadVersion":1,"refs":{"progress":{"unit":"completed_turn","index":500},"turnId":"turn-500","snapshotId":null,"executionIds":[]},"payload":{"turnNumber":500,"outcome":"silent"}}
```

- 試行の耐久イベントは単一 writer が `seq` を割当て、再起動後も連続させる。重複は trialId+seq とハッシュで照合する。時刻は UTC と process 内単調経過を区別し、並列処理の発生順を壁時計から推定しない。観測／完全 checkpoint のイベントは、種別、成果物 ID、確定境界の cursor、DB watermark を結ぶ。原本 C5 の runId/recordSequence と execution stage/usage revision は別フィールドで保持する。
- 少数の確定マイルストーンは耐久 journal から再出力できるようにする。詳細は既存 bounded writer/別採取 spool を利用し、上限・欠番・破損・終了マーカーを独立で検査する。必須資料が欠落したら実験を停止または「評価不能」と記録し、計測値や本文を補作しない。順序はソースの cursor も付ける。Unknown は0へ変換しない。集計は execution と口座別の最新 revision を採る。
- `metadata` は既定。初回実験では `publicTranscript`（公開会話・行動）と `memoryDiffs`（前要約・対象経験・後要約・成否と関連メタデータ）を承認範囲で採る。`llmLogicalIO` 全文は用途・区間・件数を限定した個別許可時のみ有効化。各本文採取は phase/対象/用途/件数/バイト/期間の上限を持ち、開始前に閲覧範囲と保持期間を確定する。本文は分離保管しイベントは ID/digest のみ。秘密の可能性を排除できない値は保存せず省略理由を記録。記録のための追加推論やゲーム時計/乱数消費は発生させない。既存の通常版、C5、profile の形式は維持。未知の major は実行・評価を拒否し、同じ major の未知な任意イベントは保持して飛ばせる。

## 保存レイアウト

```text
experiments/<experiment-id>/
  plan.json
  trials/<trial-id>/
    manifest.json
    journal.sqlite
    events/part-*.jsonl
    diagnostics/
    private/
    observations/<id>.json
    checkpoints/<id>/manifest.json
    checkpoints/<id>/state/
    evaluation/
```

## 観測スナップショットと完全チェックポイント

| 種別 | 取得境界と用途 | 内容 |
|---|---|---|
| `observation` | 確定済みのターン／記憶 job／設定変更の境界から、対応する版の投影を一貫した read transaction または不変 receipt で取得。次ターンへの勝手な切替や停止を発生させず、時系列・切替前後の評価に用いる | 観測 ID・種別、正常ターン数、物理ターン番号、確定イベント watermark、UTC 取得時刻、モデル別名と設定版、採取対象・欠損と理由、内容 digest。会話・公開行動、記憶量、住人・元気、評価に必要な状態。人格・関係は資料から事後評価 |
| `checkpoint` | ReadyStopped と owner lease。再開・分岐・切替前保全・完全復元 | SQLite 整合コピーと必要な DB 外ファイル。manifest にレイアウト版、製品バージョン・DB 世代・スキーマ・ビルド SHA、計画 hash、設定版、相対ファイルと digest、正常数/物理番号、イベント・journal watermark、精算境界 |

観測は `observe` で取得し、要求した確定境界と一致する投影を得られない場合は欠測と記録する。スナップショットを復元入力として扱わない。初回の例は25正常ターンごと、記憶整理の前後に対応データ、モデル変更の直前・直後。頻度・対象は計画で指定する。追加 LLM、乱数消費、ゲーム内状態変更は発生させず、読み取り量・保存量を有界にし、必要に応じ時間と待ちを計測する。元の C5/通常 profile を用いて負荷と欠測を分析する。

完全 checkpoint は500・600正常ターンの停止時に staging で作成し、flush とハッシュ検証後に公開。restore は同じ DB 世代かつ互換と確認できる製品ビルドだけを許容し、破損・不適合・パス逸脱を拒否する。OS キー、使用許可、現行実験の予算記録は外部に保持し、復元・分岐時に照合する。耐久 journal はプロセス中断時の進行・操作結果・会計参照を追跡する。500・600時の完全 checkpoint の作成とは独立して逐次保存する。 [安全性](SECURITY_AND_ISOLATION.md)

### 資源監視

phase の実モード・資源の識別子と権利、占有・監視 evidence、競合区間と監視欠損を成果物に記録する。要求の処理時間や失敗は execution ID で結び、観測時刻と別の要求を区別する。shared の競合・欠測区間は集計に含める条件と理由を報告し、exclusive の比較群から区別する。 [条件と停止方針](SECURITY_AND_ISOLATION.md)
