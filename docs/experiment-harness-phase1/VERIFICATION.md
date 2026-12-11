# 検証記録

## Phase 1a — PASS（Windows x64）

| 検証 | 結果 |
|---|---|
| 実 worker による JSON Lines 操作、初期化、異常入力、競合、EOF | Debug／Release 各4件 PASS |
| junction、保護 DACL 不一致、合成の対象ファイルの保全 | PASS |
| 実験 build の資格情報 namespace 選択 | PASS |
| 隔離 G2 と通常 G2 を用いた Native Fake 比較 | 36正常ターン。公開履歴、確定結果、元気、記憶、会計、Fake リクエスト数、乱数列、時計呼出数が一致 |
| 通常 Rust 回帰・UI | `cargo test --workspace --offline --locked` PASS（既定の ignored は除く）。`npm test` 50件 PASS |
| 通常／Diagnostic DEV／Memory Inspector | Windows 実行ファイルのビルド PASS。実験マーカー除外と既存診断マーカーの有無を確認。Diagnostic の確定ターン、異常停止時の観測、Memory Inspector の読み取り専用検査を実行 |
| 混合 feature | `app-shell`、`diagnostic-dev`、`memory-dev`、`memory-inspector` と `experiment-dev` の組合せ4件を拒否 |
| 製品・起動・文書契約 | `check_product.py`、`test_tauri_startup.py`、`check_memory_builds.py`、`test_resource_diagnostic_build.py`、`check_docs.py` PASS |

Red は `experiment-dev` 未定義で実 worker テストが失敗したことを確認。既存 C5 の500正常ターンは Phase 1 の統合シナリオとは独立した長時間回帰。実 LLM と実 API の呼び出しは 0 回。
