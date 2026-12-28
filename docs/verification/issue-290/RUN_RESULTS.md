# #290 タスクトレイ格納確認

2026-12-28。専用ブランチ `codex/issue-290-experience` の最終統合基点は、GitHub の `main` とローカルの `origin/main` が一致した `2efa0ad74b172f9980c95dd41ef9ee6a4be7a7ba`。コンパクト表示の PR #296 と観察しおりの PR #297 を含む。独立レビュー後の実装・試験対象は `9b4f6dd46fbb7ee507d19086383a248619b429b1`。[Issue #290](https://github.com/mikoto2000/Mederium/issues/290) ・ [PR #296](https://github.com/mikoto2000/Mederium/pull/296) ・ [PR #297](https://github.com/mikoto2000/Mederium/pull/297) ・ [R45](../../product/REQUIREMENTS.md#r45) ・ [AC132〜136](../../quality/ACCEPTANCE_CRITERIA.md#ac132-136) ・ [IMP-100](../../product/IMPROVEMENT_BACKLOG.md#imp-100)

## 利用手順

1. Windows 通常版でウィンドウの × を押す。確認のチェックは未選択で開く。未選択のまま OK で格納し、トレイから復帰すると次回も確認が出る。
2. 確認で「今後この確認を表示しない」をチェックして OK すると、格納成功後に保存する。次回から × で直接格納し、アプリを再起動しても設定を保持する。
3. 確認を戻すには「設定」→「タスクトレイ」→「トレイ格納の確認を再表示する」を選ぶ。コンパクト表示からは「通常表示に戻る」を使う。保存すると格納前に確認する状態が表示される。省略設定の保存に失敗した場合は同じ窓を表示して案内する。
4. 確認を閉じる操作やキャンセルでは格納も保存も行わない。アプリを終了するにはタスクトレイメニューの「終了」を選ぶ。

## #276 統合後の独立レビュー対応

`a2af1d54a0a9fbc2cf64f3cb59c604f48d76a659` の独立レビューでは既存回帰が成功し、確認中の再要求、終了開始後の確定、確認生成失敗の追加検証が残った。#276 統合後に、同じ非入力デスクトップ上の所有窓で次を確認した。

| AC | 追加検証 | 結果 |
| --- | --- | --- |
| AC132・AC134 | チェックを入れた確認を開いたまま、同じ親 HWND に `WM_CLOSE` を2回同期送信し、キャンセルする。 | 修正前はキャンセル後に確認が再表示された。修正後は Windows のイベント処理がモーダル中に保留した閉じる要求を処理するまでガードを保持した。ダイアログは初回の1件だけで、窓は可視、設定ファイルの書込みは0件。 |
| AC134・AC135 | チェック付きの確認を開いたまま、終了開始判定を true にしてから OK を返す。 | ダイアログは追加表示されず、窓は可視。格納と設定書込みは0件。試験では Native が参照する終了判定の入力を切り替え、実デスクトップの終了操作は使っていない。 |
| AC132・AC134 | `TaskDialogIndirect` の生成失敗を注入し、実際の所有窓付き OK・キャンセル確認に応答する。 | キャンセルで可視を維持し、OK で格納。どちらも省略設定の書込みは0件。 |

Red の出力は `.workflow-state/issue-290-review-red.stdout.log` と `issue-290-review-red.stderr.log`。修正後は `issue-290-review-green.stdout.log` と `issue-290-review-green.stderr.log`。試験用の一時ルートを削除した。UI 単体76件、Vite ビルド、書式検査が成功し、別ポート `58486` のヘッドレス Edge で Playwright 全105件が成功した。#276 の4件には、しおりで開いた履歴窓をコンパクト表示との往復後も保持する操作が含まれる。ブラウザのログは `.workflow-state/issue-290-review-playwright.log`。

- Native では通常版 IPC・シェル27件、トレイ10件、通知14件、観察範囲9件、世界削除6件、世界セット13件が成功した。しおりの再起動後の参照を含む公開投影5件、保存世代3件、ターン8件、住人登録2件も成功。ログは `.workflow-state/issue-290-review-suite-*.log` と `issue-290-review-integration276.log`。
- 静的検査で、#276 のしおり2コマンドと #275・#279・#280 の IPC、#283 による評価 IPC の撤去を維持したことを確認。通常版に追加した権限と登録は確認再表示の1件で、診断版の許可リスト、アイコンと依存ロックは統合基点と一致。製品・診断権限・文書・台帳・書式の検査も成功した。境界の出力は `.workflow-state/issue-290-review-boundaries.log`。
- 通常版 Windows x64 Debug ビルド、診断版チェック、起動検査4件が成功。通常版 PE に Common Controls v6 を確認した。検証した exe の SHA-256 は `42ea7e1fb5cee954eac7ca9abb3e02468a4cc78a66f58091130b3ac58b5bed5d`。ログは `.workflow-state/issue-290-review-windows-build.log`、`issue-290-review-diagnostic-check.log`、`issue-290-review-startup.log`。

### 独立再レビューとマージ承認

独立再レビューは `72a85c5395aee2caa5d26e416dd6f09a2858eff1` を確認し、技術判定 GO、必須修正0件。再レビューのコードは試験 SHA `9b4f6dd46fbb7ee507d19086383a248619b429b1` と一致する。利用者は 2026-12-28 13:39 JST に、この関連ローカル検証を CI の代替として受け入れ、通常マージを承認した。承認時の GitHub `main` に必須チェック・必須承認は設定されておらず、Documentation と Product Foundation の Actions は手動無効化されていた。

承認時の実装を [PR #298](https://github.com/mikoto2000/Mederium/pull/298) で追跡する。

実デスクトップの WebView2、Explorer、実トレイ・タスクバー操作、OS 通知バナーのクリック、混在 DPI は未確認。しおり操作は合成画面と隔離データを使った。実利用 GUI・DB・LLM は使用していない。

## #280 統合後の受け入れ結果

この回帰の対象は `0217ba4378d179bf0d0bb40e03929bfe441d8d1f` 上の `a518efefc2f9b1761879a34835eecb2f096c29c7`。

| 対象 | 隔離検証で確認したこと |
| --- | --- |
| AC132 確認・格納・復帰・再起動 | Windows の所有窓で未チェック OK を2回実行。2回とも格納し、次回の確認が表示された。チェック付き OK で格納後に設定を保存し、通常・コンパクトの両方で次回から直接格納した。トレイ復帰処理は元の HWND と表示モードを保持。別プロセスで同じ設定を読み、確認を省略して格納する判断と再表示設定の保存を検証した。通常版 IPC と Playwright でも再表示操作を確認した。 |
| AC133 状態投影 | トレイの Native 回帰10件で、待機、未採番の処理、失敗・沈黙、休眠、Unknown、復旧、場の切替と履歴の扱いを確認した。 |
| AC134 取消・障害・終了 | チェック後のキャンセル、ダイアログの閉鎖、Esc、Alt+F4 相当のシステム閉鎖を所有窓へ送り、格納・設定書込みが起きないことを確認。保存先への置換失敗後に元の窓と警告を表示し、確認を再表示した。トレイ登録喪失を注入した場合は、格納・省略保存をせず同じ窓を表示した。次の閉じる操作で終了を一度要求し、Native の観察が停止した。格納失敗を合成の閉じる処理に渡した場合も書込みは0件。 |
| AC135 観察継続・停止通知 | 非表示の間に制御時計を進め、同じ Native Driver で Fake の2ターン目が完了した。最小化では観察の意図を維持し、格納確認に入らなかった。停止通知の復帰処理では同じ HWND を通常表示に戻した。通知条件の Native 回帰14件と、#280 の切替有無によるターン・予約・精算の対照も成功した。 |
| AC136 ビルド・境界 | Windows x64 通常版 Debug ビルド、診断版チェック、起動4件、Native 関連51件と非入力デスクトップの合成窓1件、UI 単体75件、Playwright 63件が成功。IPC、文書、台帳、書式を確認した。 |

非入力デスクトップには、製品の閉じる処理と復帰処理を使う Tauri 合成窓を構成した。トレイの登録結果と停止通知のクリック入口を合成し、固有の保存先と Fake を使用した。確認ダイアログのチェックは Win32 の通知で観測し、未選択のままの OK の結果も照合した。失敗した試行ではコントロールの観測方法とモーダルへのメッセージ送信方法を修正し、再試行した。試験用の一時ルートは毎回削除した。[TDM_CLICK_VERIFICATION](https://learn.microsoft.com/en-us/windows/win32/controls/tdm-click-verification) ・ [TDN_VERIFICATION_CLICKED](https://learn.microsoft.com/en-us/windows/win32/controls/tdn-verification-clicked)

Native と合成窓の出力は専用 worktree の `.workflow-state/issue-290-suite-app.log`、`issue-290-suite-tray.log`、`issue-290-suite-notifications.log`、`issue-290-private-base280.stdout.log`、`issue-290-private-base280.stderr.log`。合成窓の入口は `application::observation_window::windows_test::compact_owned_window_on_private_desktop`。ビルドは `cargo test --offline --locked -j 3 -p mederium-desktop --lib --features compact-window-proof,custom-protocol,tauri/test --no-run`。専用の実行スクリプト `.workflow-state/issue-290-run-private.ps1` は、空の `mederium-imp033-<UUID>` ディレクトリの絶対パスを `MEDERIUM_IMP033_WINDOW_FIXTURE` に設定する。試験バイナリを `--ignored --exact <試験名> --nocapture --test-threads=1` 付きで別プロセスとして実行し、終了後に専用ディレクトリを削除する。

### 残る検証

WebView2 と実 Explorer のトレイ登録・実トレイメニュー操作、タスクバー表示、OS バナーのクリック、混在 DPI は未確認。非入力デスクトップでの WebView2 初期化制約は #280 の隔離検証記録にある。独立レビュー、CI、PR・マージと main の回帰は後続。実利用 GUI・DB・実 LLM は使用していない。[#280 の隔離検証と制約](../compact-observation/RUN_RESULTS.md)

## 先行チェックポイント（#280 統合前）

開始時の基点は `6e4fbcd677ced0e98c59a6d1ef98a5f5f50fc8a2`。#283 の統合後に `eaeccbc26b333a17b0cc6ee5e0cb2a405bed4cc8` へ載せ替え、当時の実装 `fdf516343d0a38443138f09dbfac0b3749fabc2e` で軽量検証を行った。次の表と軽量検証は当時の記録。

| #290 の条件 | この作業で確認したこと | 残る検証 |
| --- | --- | --- |
| 1（AC132） | 合成の閉じる処理で未チェック OK を2回試し、確認2回・格納2回・書込み0件。 | Windows の初期チェック表示、実際の格納と再表示。 |
| 2（AC132・AC134） | 合成の成功で格納後に設定を書き、同じディレクトリから読み直すと確認を省略。再表示設定の直後・再読込み後の値、読取失敗と保存失敗、再試行を確認。Playwright で設定画面の成功、保存失敗、再試行を確認。 | Windows の再起動後の直接格納と、設定 IPC の実行後に次の × で確認が戻ること。 |
| 3（AC134） | Windows API の結果変換で OK だけがチェックを使い、取消と未知のボタンは無視。合成の取消・格納失敗で書込み0件。 | 実ダイアログのキャンセル、×、Esc、Alt+F4、確認中の繰り返し操作。 |
| 4（AC132・AC134・AC135） | 既存の非表示処理の直前にトレイ登録と終了状態を確認する。既存の Windows 隔離試験に、チェック付き取消、再表示、選択付き OK、次回の直接格納、再起動時の設定 IPC 検証を追加。 | Fake 観察の継続、最小化、同じ窓の復帰、明示終了、トレイ喪失、停止通知の本体回帰。#280 を含む通常・コンパクト両モードの確認。 |
| 5（AC136） | 本記録と R45・AC・IMP-100 の一覧と詳細、関連 Issue の参照を更新。 | Windows 本体の検証結果、独立レビュー、CI・PR・マージ・main 回帰・worktree の片付け。 |

## 軽量検証

- 同じソースを参照する隔離 Cargo ハーネス（`.workflow-state/issue-290-unit`）で、`cargo test --offline --manifest-path .workflow-state/issue-290-unit/Cargo.toml --lib` が6件成功。実装前は設定型と閉じる処理が未定義で失敗した。サンドボックス内では Windows のファイル置換がアクセス拒否になり、サンドボックス外の隔離ハーネスで6件とも成功した。ハーネスは設定ファイルを一時ディレクトリに作成した。Windows API の呼出し宣言と結果変換をコンパイルし、GUI を必要としない結果変換だけを実行した。
- `npm test` は #283 統合後の実装で68件成功。Tauri アダプターの新規テストは実装前にメソッド未定義で失敗した。`npm run build` と対象ファイルの Prettier 検査も成功した。
- ヘッドレス Edge と合成 Native サービスで `tray-confirmation.spec.mjs` が2件成功。ループバックで再検証用に選んだポートは `55710`。通常の開発・試験用固定ポートは使用していない。設定画面の成功時の更新、保存失敗時の案内、再試行の送信件数を確認した。
- `python scripts/check_product.py`、格納確認の再表示権限の専用テスト、起動設定・アイコンの静的2件、バックログ契約テスト12件、変更 Rust ファイルの rustfmt 検査、`python scripts/check_docs.py` が成功した。診断版の権限一覧全体を比較する既存テストは、住人・世界セットのファイル操作権限の通常版との差で失敗した。同じ9件の差は基点 `eaeccbc` にも存在する。起動回帰スクリプトの全実行は内部の headless Cargo チェック中に中断した。

## 境界と依存

静的自己レビューでは、通常版 `main` の IPC に固定の再表示操作のみを許可し、Native がウィンドウラベルとトレイセッションの有無を検査することを確認した。snapshot は省略設定の真偽値だけを返し、ファイル名・保存先やファイルの内容を返さない。ファイルには版と真偽値のみを保存する。格納の判断はトレイ側にあり、推論・精算・記憶・通知のサービスへ新しい呼出しを追加していない。

依存追加・更新は0件。既存の `windows-sys 0.61.2` で所有ウィンドウ付きの確認を表示し、`tempfile 3.27.0` で設定を同じディレクトリ内から置換する。両方とも MIT または Apache-2.0。ビルド済みアプリおよび Windows 隔離試験バイナリの Common Controls v6 の動作は実機検証に残る。[TaskDialogIndirect](https://learn.microsoft.com/en-us/windows/win32/api/commctrl/nf-commctrl-taskdialogindirect) ・ [Windows マニフェスト](../../../crates/mederium-desktop/windows-app.manifest)

## #280 統合後のビルド・境界検査

- Windows 通常版は `cargo build --offline --locked -p mederium-desktop --features app-shell,custom-protocol --bin mederium` が成功。生成した Windows x64 PE が Common Controls v6 マニフェストと `TaskDialogIndirect` を含むことを確認した。検証した Debug exe の SHA-256 は `26df34a0e1d72fec9536c1c3fbfe01901b79fe4ab75e03aebf8a8b0294f7e205`。
- `cargo check --offline --locked -p mederium-desktop --features diagnostic-dev,custom-protocol --bin mederium-diagnostic-dev` と `python scripts/test_tauri_startup.py` の4件が成功。通常版と診断版の権限テスト3件が成功した。テストでファイル操作とコンパクト表示の通常版限定権限を明示し、診断版設定は基点と同一。通常版の権限と Rust の登録には、#275 の履歴検索・前後表示、#279 の既定モデル、#280 の表示切替を保持し、#290 の再表示コマンド1件を追加した。#283 が廃止した評価 IPC の拒否も既存の登録試験で確認した。
- UI 単体75件、通常 UI ビルド、UI 書式検査が成功。ヘッドレス Edge をポート `62679` で実行し、#290 の設定、通常・コンパクト観察、履歴、観察仲間、サンプルと既定モデルを含む Playwright 63件が成功した。合成サービスを使い、運用データは開いていない。

ビルドとブラウザのログは専用 worktree の `.workflow-state/issue-290-windows-build.log`、`issue-290-diagnostic-check.log`、`issue-290-startup.log`、`issue-290-playwright-integrated.log`。当時の軽量検証で残った診断権限比較の差は、通常版限定コマンドを試験の期待値に明示して解消した。
