# #212 起動時ライフサイクルの検証

Windows x64、Rust 1.99.1、Tauri v2。既存の利用者データと分離したファイルDBを使用する。対象は R02 / AC02・AC27・AC82。安全回帰の対応は R06、R09、R29/R33、NFR01 / AC28・AC80・AC98・AC99。[起動時の設計](../../design/STARTUP_LIFECYCLE.md)

## 検証方法

- [登録済み IPC のテスト](../../../crates/mederium-desktop/tests/support/startup_lifecycle.rs)は起動ごとにプロセスを分け、実際の SQLite、排他ロック、Driver、Tauri のコマンド登録を通す。各プロセスで終了操作前に `snapshot` を読み、`lifecycle`、`runIntent`、公開履歴、送信意図とclaimを照合する。
- 記憶特性評価の接続先はエフェメラルポートの IPv4 ループバック。登録済みの `assess_memory_traits` を呼び、Native の経路確認・承認・時計・予算・送信・精算を通して合成応答を処理する。Chrome の UI 回帰は別の偽サービスで操作順を確認する。
- 変更前の `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5` では、空DBの初回起動と `simulation_control: Stop` を保存した後の起動がどちらも `Paused,false` となり、`Stopped,false` の条件を満たさなかった。試験用プロセスを分けて両方の初回IPCを観測した。
- 終了境界では、停止確定後の遅いtickと、稼働中フライトの完了を個別に検査する。修正前は両経路で最後のチェックポイントが `Paused` へ変化した。[スケジューラの回帰テスト](../../../crates/mederium-desktop/src/resource_driver/tests/scheduler_contracts.rs)

## 再現コマンド

```powershell
$env:RUST_MIN_STACK = '16777216'
cargo +1.99.1 test --offline --locked -j 2 -p mederium-desktop --lib --features app-shell,tauri/test startup_lifecycle -- --nocapture --test-threads=2
cargo +1.99.1 test --offline --locked -j 2 -p mederium-desktop --lib --features app-shell,tauri/test -- --test-threads=2
cargo +1.99.1 test --offline --locked -j 2 --workspace -- --test-threads=2
cargo +1.99.1 test --offline --locked -j 2 -p mederium-desktop --lib --features experiment-dev experiment::integration_contracts -- --test-threads=2
npm test
npm run test:resources-e2e
npm run build
cargo +1.99.1 build --offline --locked -j 2 -p mederium-desktop --bin mederium --features app-shell,custom-protocol
python -B scripts/check_product.py
python -B scripts/check_docs.py
python -B scripts/test_tauri_startup.py
```

## セキュリティレビュー

停止状態の復旧は既存の排他ロックと SQLite トランザクションで行う。新規DBの識別にはスキーマ初期化を使う。認証・応答確認・接続先承認・送信許可の既存条件を通し、保留、Unknown、結果、使用量、口座別精算の復旧処理を通る。ユーザーに返す情報、依存関係、ライセンスに追加はない。合成評価は認証ヘッダーなしでループバックポートだけに送る。

## 起動・終了・評価の結果

製品コードと IPC の検証コミットは `bcc4eb84abc7e626855fa4d108e335842d94166e`。ファイルDBの既存テストの期待値を `fb245e68d2502b1112572303a6f8446354300dee` で更新した。基点は `6369824d93156600164c077032c711d660f8d9ea`。

| 条件 | 結果 |
| --- | --- |
| 新規DB・正常停止後・履歴を持つ保存済み停止 | 最初の IPC は `Stopped,false`。停止済みの公開履歴は再起動の前後で同一。送信意図とclaimは0件。 |
| 観察中断・既存の一時停止・不整合なチェックポイント | 最初の IPC は `Paused,false`。未完ターンを `interrupted/restart` として終端。最後の公開履歴を保持し、連続する再起動でも送信意図とclaimは0件。 |
| 明示した記憶特性評価 | 手動停止なしで評価を1回実行。古い承認は送信0件で拒否。正常応答後の短期容量14,000、長期容量5,000、世界トークン精算11、残保留0。停止と再起動後に結果・実行ID・精算を保持し、追加HTTPは0件。 |
| 保存した停止と終了時の競合 | 停止確定後のtickと、停止待ちのフライト完了の2ケースで `Stopped` を保持。 |
| Windows WebView2 の通常終了 | デバッグ用通常版を新規の worktree 専用保存先で起動。起動中と通常のウィンドウ終了後の再起動で `Stopped,false` を観測し、両プロセスは終了コード0。最後に隔離DBを読み取り、保存値 `Stopped,false`、世界・ターン・実行・送信意図・claim すべて0件を確認。 |
| UI | TypeScript 57件、Chrome Playwright 32件が成功。画面では確認を開くだけの送信は0件で、評価承認後に1回呼ぶ。並行の開発サーバーと分離するため、試験用設定でポート4282を使用。 |

記憶復旧の時計テストは、観察中に準備するfixtureから、一時停止済みのレビュー境界へ明示的に進む形に更新した。時計読取回数と送信0件の既存assertionは成功。

## 回帰試験

- ワークスペース回帰は46スイートで576件成功、失敗0件、既定の ignored は28件。通常デバッグ版のビルドと実ウィンドウの起動・終了試験も終了コード0。
- Windows `app-shell,tauri/test` のライブラリ回帰は337件成功、既定の ignored は27件。Windows 既定スタックで生じた `0xc0000409` から、既存の検証手順と同じ `RUST_MIN_STACK=16777216` とテスト2並列で再実行した。[既存の検証条件](../../experiment-evaluation/MULTI_FRESH_VERIFICATION.md)
- 実験workerの隔離検証はオフライン1ターンと500/600ターンの2件が成功した。チェックポイント復元は `Paused` で、上限後の追加ターンは0。実行コミットは `87d3b46ee187b125a70bc92310627d3a3f150a2e`。以降のRustコミットは製品テストのfixtureと期待値の変更。
- 空DBと停止中の持続力評価の復旧では、新しい `Stopped` の条件に既存テストを揃えた。観察ターンを中断したテストは `Paused` を要求する。Unknownを0として精算しないこと、記録済みの使用量と口座別精算を再処理できることを含め、関連するファイルDBの4スイート18件が成功した。
- 開始時の空き容量は C 約222 GiB、F 約726 GiB。同時作業のコンパイラーを確認してから重いコンパイルを開始し、ビルド済みの IPC テストは直接実行した。

## 残作業

#211 結合、実LLM、利用者のDB、macOS・Linux は今回の検証範囲外。独立レビュー・PR・マージ後回帰はレビュー工程で扱う。
