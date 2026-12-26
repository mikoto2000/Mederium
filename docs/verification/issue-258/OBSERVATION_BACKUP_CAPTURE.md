# Issue #258 第2段階 観察状態バックアップ（停止境界と捕捉）検証

2026-12-26、第2段階の捕捉側（停止境界の検証と確定観察スナップショット）を実装した。土台の論理コンテナは [OBSERVATION_BACKUP_CONTAINER.md](OBSERVATION_BACKUP_CONTAINER.md) を参照する。

## 実装した範囲

- `crates/mederium-desktop/src/generation2/observation_backup_capture.rs`
  - `Scope`（`worldId` / `worldRevision` / `placeId` / `placeRevision` / `runGeneration`）を照合する。
  - `Generation2Store::capture_observation_backup` が一つの SQLite 読取トランザクションで停止境界を検証し、型付きレコードを既存の論理コンテナ（`manifest_for` / `build_backup`）へ渡す。
  - 元の停止・選択・在席は変更しない。ファイル選択・暗号化・受入・UI は扱わない。
  - 再照合のため内容の `digest` と版（世界・場・住人・所属・資源・記憶・会計期間など）を返す。
  - プレビューは世界名、場・住人の名前と件数、参考期間数、時点、パッケージ ID だけを持つ。本文・パス・鍵は返さない。

## 停止境界（拒否条件）

- 世界が retired でないこと、世界・選択場の版、選択場の `runGeneration` が `Scope` と一致すること（不一致は `Conflict`）。
- 対象世界の全場が `Stopped` または `Paused` で `run_intent=0`。対象世界が選択中なら全体 `checkpoint` も同様。
- 所有者を特定できない行: `observation_turn_origins` のないターン、未確定ターン、`observation_turn_positions` のない履歴、場所の付かない公開待ち、世界をまたぐ経験行。
- 未適用・実行中: `Accepted` の管理コマンド（対象世界または不明）、未完了の手入れ、実行中の記憶ジョブ・記憶回復実行、`Evaluating` の住人、H1 リセット待ち、`observation_runtime_details` の復旧待ちまたは停止理由。
- 未確定の会計・保持: 世界・住人の保留トークンまたは元気、時計レビュー、終端・結果・usage・必要口座・未送信の照合が揃わない世界観察実行、不確かなメタデータ計数・期間付きモデル一覧。

## 捕捉する論理ファイル（型付き許可リスト）

- Definition: `definition/world.jsonl`、`places.jsonl`、`residents.jsonl`（SOUL、正規化 PNG）、`retired.jsonl`（履歴用の退役話者参照）。
- Observation: `observation/states.jsonl`（場の境界・運転世代・確定位置）、`residents.jsonl`（所属、在席、現在行動と根拠ターン、資源状態、評価容量・版、確定元気、記憶特性。評価理由と実行 ID を含めない）、`history-turns.jsonl`（確定順・位置・結果・中断理由）、`history-events.jsonl`（公開イベントのみ）、`publications.jsonl`（次の正常ターンを待つ公開項目）。
- ResidentMemory: `memory/heads.jsonl`（H1 正準本文・ブロック範囲・照合値・出典、整理済み境界、高水位、ヘッド有無・版）と `memory/experiences.jsonl`（位置ごとの経験。経験0件のターンを含む）。既存の `memory::transfer_snapshot::capture_in` と `H1Snapshot::validate` で検証する。
- ReferenceAccounting: `accounting/settings.jsonl`、`periods.jsonl`（期間と上限・確定合計・`seriesComplete`）、`settlements.jsonl`（期間内の適用順・確定 UTC（欠測は null）・符号付き差分）。
- 期間の差分合計は確定合計と照合し、矛盾は拒否する。時刻欠測や旧データの期間合計だけの場合は欠測を残す。

## 実行した検証

`cargo test -p mederium-desktop --lib observation_backup_capture` -> **5 passed / 0 failed**（2026-12-26、コンパイル含め約 19 秒）。

- 往復の捕捉内容（定義・観察・記憶・会計）、プレビューの本文非含有、対象外項目の非含有、内容 digest の不変と変化。
- 版・場の実行状態・全体 checkpoint・保留トークン・時計レビューによる拒否。
- 進行中ターン・実行中記憶ジョブ・H1 リセット待ち・復旧待ち／停止理由による拒否。
- 所有者不明行、未完了の手入れ、未精算の世界観察実行による拒否。
- 正規化 PNG の捕捉。

## 未検証・残り

- 新世界への一括受入・ロールバック・冪等性（同一アーカイブの再取込、同一 ID 競合）。
- 参考消費履歴の復元・表示と予算の分離。
- Native 入口・Tauri IPC・通常 UI の配線と利用手順。
- ターンの壁時計時刻は現行スキーマに列がなく、順序・位置・確定結果と会計の確定時刻だけを保持する。
- 独立レビュー、負荷測定、実機確認、上限超過時の計測。
