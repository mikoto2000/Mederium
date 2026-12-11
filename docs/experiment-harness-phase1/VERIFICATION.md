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

## Phase 1b

- 実 worker の外部操作8件 PASS。初期化の再送、所有者再取得、非同期進行・pause／resume／stop、切替、入力境界を継承パイプで確認した。
- テスト時計と in-process Fake で500と600の正常ターン境界に到達。停止境界へ再度 tick を要求しても生成・記憶 job・計数の件数は増えなかった。500で別の合成接続へ切り替え、600で停止した。
- 最終正常 commit の次、操作完了の書き込み前に中断した状態を再現。再開時の照合で receipt が復旧し、正常数は1、run intent は false。
- 生成結果が不正でも精算できる場合は `continuable`。入力・結果とは独立の使用量が不明な場合は `blocking`。どちらも正常ターンへ計上しない。
- 実験 build の利用許可は Fake だけ。stub 未設定でソケットを拒否し、`NotDispatched` を保った。公式 remote count を .invalid に認めず、Native の互換 Responses 経路で検証した。
- Phase 1a の追加回帰として、既存 C5 の7件（500正常ターンを含む）と既存 Memory Inspector の2件も通過。

## Phase 1c

| 検証 | 結果 |
|---|---|
| 500 → 600 のディスク統合 | A で500、B へ変更後600。正常数と物理番号、記憶・経験・元気・履歴・会計、境界後に追加処理がないことを照合 |
| 定期観測 | 25 正常ターンごとに24件。記憶の対象経験を採取し、観測前後の実行・記憶 job・計数件数が同一 |
| 成果物 | 500／600の2完全 checkpoint。イベントをページングし、600正常ターン分が連続。最新 checkpoint を別試行へ復元して Paused と実行・記憶・計数件数を照合 |
| 外部プロトコル | Debug／Release の実 worker 10件。観測・完全 checkpoint の型区別、破損、非互換、余分なファイル、未公開 staging、操作再送、停止状態への復元を確認 |
| 書込み失敗・情報境界 | Win32 のディスク満杯相当を注入して公開拒否を確認。公開発話は承認時のみ私用スナップショットで取得でき、イベント本文には現れない |
| 製品回帰 | 通常 Rust ワークスペース、UI 50件、通常・Diagnostic DEV・Memory Inspector の実行ファイル、既存 C5 500 ターン、Memory Inspector 2件。通常と既存 DEV への実験マーカー除外を確認 |

600 の長時間試験はテスト時計で同じ Native driver と隔離ディスクを進める in-process 検証。別の短い試験が実バイナリとパイプ契約を検証する。観測・記憶の実会話品質評価、実 LLM、Windows 以外の動作、物理的な電源断はいずれも今回の検証範囲外。

## R6〜R9 の再検証

- Debug のディスク統合は、500と600で厳密停止し、定期観測24件、公開全期間のページング、記憶整理、切替前後の会計・履歴・元気・記憶の保全、完全 checkpoint 2件と別試行への停止復元を確認した。
- 外部バイナリと標準入出力では、50正常ターン完了までクライアントが待ってから観測25と50を取得した。公開直後のクラッシュ窓は実プロセスの終了と永続状態の障害注入を組み合わせ、物理電源断は検証していない。
- 合成素材の11,160バイト要約は UTF-8 のバイト単位と digest が一致。600ターンの発話・行動1,200件をページングし、全 ID・順序・本文・digest を照合。上限、欠損、承認なし、機微情報、書込み中断の負例を確認した。
- 通常 Rust ワークスペース、UI 50件、Diagnostic DEV と Memory Inspector の各関連試験。通常・診断・検査の実バイナリで実験マーカーを除外した。実 API は0回。
