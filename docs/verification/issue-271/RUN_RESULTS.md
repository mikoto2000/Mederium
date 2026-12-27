# #271 Fresh 比較の Windows 既定起動と予約中断からの復旧

[Issue #271](https://github.com/mikoto2000/Mederium/issues/271) の実装・検証記録。基点は `48515686c0236761f8813dc7e93bcdae99258df8`、独立設計は `fb3de8d`。関連は R29・R30（AC77〜87）、R33（AC95〜100）、R42（AC123）、R44（AC128〜131）、#254 の受入条件1〜3。変更は既存要件の不具合修正で、改善台帳の採否を変える対象となる IMP はない。依存・ライセンス、SQLite スキーマ、公開 v4 の形式に変更なし。

## 原因と対応

- 独立調査では Windows x64 Debug Native Fake の既定スタックで `prepare_initial_stamina_draft` の poll に入り `0xC00000FD`。2,228,224 バイトの対照では初回予約コミット直後の `execute_stamina` の poll が `0x42BE8` バイト、2,621,440 バイトの対照では次の `attempt` が `0x5CF48` バイトを要求して失敗した。3,145,728 バイトの対照では送信前処理の poll まで進み失敗した。予約後の各終了点は予約1、評価受付・送信意図・claim・usage・正常ターンが各0。#243 のバイナリ固有のフレームは独立調査でも未取得。
- 準備 draft、予約、送信前確認と claim、通信、持続力評価の結果確定を別々の async state にした。大きい子 future は境界で pin し、親が保持する状態を縮小した。製品の OS スレッド、Tokio、リンカー、起動スクリプトのスタック設定に変更なし。既存の全体回帰向け設定とは別に、CI で既定スタックの比較試験を実行する。
- 比較の再開確認は、隔離 DB の binding、最初に未完了の準備ステップ、全過去試行と住人 revision、予約・取消・失敗完了、受付・送信・通信・結果・usage・精算の不在を照合する。ホットジャーナルが必要な場合は固定した DB ファイル上で SQLite のロールバックを行う。アプリ台帳の復旧は保存承認後の再照合から行う。
- 保存操作は既存の取消と失敗完了を使う。成立した証拠を再開確認に含め、draft と `BEGIN IMMEDIATE` の予約時にも照合する。新しい実行 ID で既存の受付・送信意図・claim を通り、過去の ID は台帳に保存する。A1 の目標正常数と全会計・結果・DB 解放・引渡しが確定してから B1 を開始する。

## 受入条件の実測

2026-12-27〜28 JST。Windows x64、Rust 1.99.1。検証対象のコードは `50d981ecc0bf3dd8a1cb07a2606421fc77e8fe2a`（tree `2b01f5c5466a67b12f39f2b45e7dac0bec590c69`）。`RUST_MIN_STACK` 未設定の Native Fake 重点7件と、実 WebView2 の Debug・Release 各3件が、この固定コードで成功した。重点試験には期限後の引渡し拒否も含む。既存の4秒の実時間に依存した期限試験は、A1 が完了した後に差替え時計で期限後へ進める形にした。

| #271 の受入条件 | 実測 |
| --- | --- |
| 1．Windows 既定スタック | 通常画面から短文・長文の A1、B1 を開始。2試行とも持続力評価3、記憶特性評価3、入場3、正常ターン2、欠測0。長文の SOUL は37,142 UTF-8 バイトで原文一致、親開始記録は138,121バイト。 |
| 2．予約直後の強制終了と保存 | プロセス終了時は予約1、受付・意図・claim・通信・usage・正常ターンが各0。再起動後に「再開条件を確認」から「保存結果を確定」を選ぶと、旧 ID の解放・失敗完了が各1、精算と生成が各0。再操作は失効し、解放・精算に重複なし。取消コミット済み・失敗完了前と、ロールバックが必要な SQLite ジャーナルからの再起動も成功。確認画面を開いた時点では取消・失敗完了が増えなかった。 |
| 3．承認付き再開と引渡し | 保存結果は A1 の欠測2、B1 の開始記録・DB なし。本人の非課金確認後に同じ比較・試行 ID を使用し、A1 の新セグメントで新しい持続力実行3件を受付。A1 正規完了後に B1 を開始し、両試行が正常2・欠測0。独立 reader が親子の公開結果を受理。正常ターン1で止めた別ケースでは、確定済みの A1 の結果とイベントのバイト列、B1 再開前後の A1 確定結果を保持した。 |
| 4．Unknown・既知未精算 | claim 直後の終了で受付・意図・claim が各1、通信・usage・取消が各0。再開条件は `terminalUnconfirmed`。既知 usage 1件に対し World 精算が失敗し続けるケースでは精算・取消が各0。両ケースとも追加生成0、B1 未開始。 |
| 5．隔離 | 各ケースで新しい合成 DB・架空3住人・Fake 応答を使用した。#243・#258 の保存データ、実 LLM、実利用の資格情報へのアクセスは0。 |

固定コードの全回帰は、Windows ワークスペース759件成功・34件既定除外（デスクトップ lib は486件成功・33件既定除外）、Tauri コマンド回帰507件成功・36件既定除外。両方の終了コードは0。通常 Windows Tauri のビルド、React の本番ビルド、UI 単体69件、Chrome 回帰87件、独立 Python reader・体験 CLI 36件、Rust 整形、製品境界、文書検査にも成功した。

Debug の WebView2 テスト実行体は、MSVC の実行ファイルロック解消後、Rust の増分キャッシュ内部エラーを回避するため `CARGO_INCREMENTAL=0` で再ビルドした。この設定はビルドにだけ適用した。実測ログは専用 worktree の `issue271-default-50d981e.log`、`issue271-webview-{debug,release}-50d981e-*.log`、`issue271-workspace-50d981e.log`、`issue271-tauri-suite-50d981e.log`、`issue271-product-50d981e.log`。

## 安全性の確認範囲

比較の callback・承認、起動時の SQLite ロールバックと台帳変更、予約時の再照合、請求保護をコードと合成テストで確認した。送信権取得後の Unknown と既知未精算は旧 ID に保持され、未送信の取消条件を満たさない。復旧承認の識別子に含まれる準備証拠は内部データから得たハッシュで、通常 UI からは既存の確認項目だけを返す。計画・公開結果へ鍵や非公開本文を追加する経路はない。

#269 との共通箇所は比較実行の `multi.rs`、予算・確認の `selected_plan.rs`、再開の `comparison_resume.rs`。今回の変更は保存済み子試行の準備と予約に関するもの。取り込みからの開始・承認は統合後の照合対象となる。修正後のフレームごとのピークバイト数と、別途の独立レビュー・GitHub CI は未確認。

## 再現コマンド

Windows の既定スタックと通常 WebView2 で、Fake port と隔離 SQLite を使う。WebView2 の確認は、通常版の React アセット・CSP・Tauri コマンドレジストリ・Wry を読み込むテスト実行体で行う。実行体パスは Cargo が出力した `mederium_desktop-<hash>.exe` を指定する。

```powershell
Remove-Item Env:RUST_MIN_STACK -ErrorAction SilentlyContinue
cargo test --offline --locked -p mederium-desktop --lib comparison_resume_finishes_a_before_b_then_keeps_a_untouched
cargo test --offline --locked -p mederium-desktop --lib comparison_recovers_stamina_reserved_before_intake_after_process_exit
npm run build
cargo test --offline --locked -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test --no-run
node verification/issue-271/webview.mjs <test-exe> short
node verification/issue-271/webview.mjs <test-exe> long
node verification/issue-271/webview.mjs <test-exe> recovery
```

合成比較は `scripts.evaluation.comparison_result` が比較親と子の公開世代を検証する。単一試行 CLI `scripts.evaluation.selected_result` は単一評価とその既存回帰で使う。WebView2 の実行記録には合成用の専用フォルダーが表示される。
