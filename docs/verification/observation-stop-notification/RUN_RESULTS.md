# IMP-094 検証記録

基点は `origin/main` の `b132587bf77d034607ad75d4c9be9d9ca3a84c53`。対象は R43・AC124〜127。[実装 PR #194](https://github.com/mikoto2000/Mederium/pull/194)。[通知設計](../../design/OBSERVATION_STOP_NOTIFICATION.md)

## 停止の再現

| 条件 | 証拠 |
| --- | --- |
| T01〜T06・T10・T11 | `committed_stops_use_fixed_reasons_and_emit_once_per_running_edge`。隔離DB、Fake 通知先で通信・タイムアウト・応答不適合・記憶・精算・不明・予算休眠を確認。状態の SQLite 確定、重複抑止、再開後の再発行を確認。 |
| T07〜T09・T16 | `initial_waiting_silence_and_manual_controls_do_not_notify` と `explicit_pause_stop_and_close_win_against_in_flight_completion`。初期状態、正常沈黙、次回待機、処理中、停止・一時停止・正常終了の競合を確認。継続可能な限定補正と正常な記憶整理は既存のワークスペース試験で回帰。 |
| T12 | ネットワーク監視無効化による原因不明の停止と同じストアからの Driver 復旧を確認。画面・世界切替・準備変更に通知処理を置いていないことを差分レビュー。 |
| T13・T14 | エラーを返す Fake 通知先からも停止状態が SQLite に残り、再送しない。ペイロード生成の入力は登録済み世界の表示名と既存のエラー種別に限定。 |
| T15 | 500px・1182px の回帰で通知クリックに相当するイベントから設定画面→観察・停止理由表示へ遷移し、`simulation_control` が増えないことを確認。 |
| T17 | Windows x64 の隔離スモーク。通常版の Rust 通知アダプターを使い、タイムアウトの Fake とメモリDBで WinRT に送信した。最小化かつ非前面、通常のウィンドウ状態かつ別アプリ（電卓）が前面の両方で発火を確認。専用 AppUserModelID の Windows 通知履歴に日本語のタイトル・本文を確認し、通知のクリックから Native の画面移動イベントを1回受信した。バナーの描画自体の目視と配布用インストーラーの通常版IDは未検証。 |

TDD の最初の Red は、通知先を注入して停止を検証するテストで通知型・注入入口が未実装のコンパイルエラー。Green は隔離試験の成功。追加の Red でチェックポイントの保存が失敗すると通知が0件になることを再現し、ライブ状態の停止が確定していれば固定文言で一度通知するよう修正した。通知機構と OS 接続はコミットを分けた。

Windows のスモークは `cargo test -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test --locked windows_toast_smoke -- --ignored --nocapture`。専用 ID `dev.mederium.imp094.smoke` を一時登録して Windows の WinRT 履歴を確認し、試験後に登録を解除した。既定で最小化し、`MEDERIUM_IMP094_VISIBLE=1` で可視のまま別アプリを前面にする試験を行う。

## ローカル回帰

| 検査 | 結果 |
| --- | --- |
| Rust ワークスペース | 538 成功、25 既定の ignored。Windows で `RUST_MIN_STACK=8388608`。既定スタックの既存互換 Responses テストが `STATUS_STACK_OVERFLOW` で中断することを差分なしの基点でも再現。 |
| 通常版・メモリDEV版 Tauri IPC | 通常版4、メモリDEV版1が成功。既存のレジストリ、停止・復旧前提、情報境界、開発用ストレージ分離を検査。 |
| TypeScript/UI | UI 単体55、Chrome の画面操作18、レイアウト18成功。通常版とメモリDEV版のフロントエンドビルド成功。 |
| 製品境界・文書 | 文書検査、バックログ検査12、明示 IPC/CSP、メモリDEV分離、診断版設定2、Tauri 起動分離3、診断版・通常版の実行ファイル検査、実験 worker の他バイナリからの分離が成功。 |
| Windows Rust ビルド | 通常・メモリDEV・診断DEVのデバッグおよびリリースビルド、実験DEV worker のデバッグビルドが成功。 |
| macOS/Linux | Tauri通知プラグインは対応。製品 Native の既存 Windows 限定により、製品バイナリのビルド・実機検証とも未実施。 |

ローカルの書式検査（rustfmt・Prettier）および Rust Clippy（通常シェル・全ターゲット、警告をエラー扱い）は成功。GitHub Actions の Product Foundation と Documentation は無効化済みで、PR のリモートチェックは未実行。

## セキュリティと残作業

固定文言、公開世界名の投影、購読・解除のみの WebView 権限、クリック経路に観察開始・復旧操作がないこと、通知が Native 状態の確定とチェックポイント保存試行後に行われることを差分レビューした。追加のLLM接続、資格情報の参照、ターン・抽選・記憶・予算・精算・Unknown・承認のための新規呼び出しはない。隔離スモークはメモリDBと一時のWindows通知試験用識別子を使った。利用者DB・実LLM・有料APIを利用していない。

Windows のバナー目視と通常配布形態での再検証、独立レビュー、別途承認後の main 統合・統合後回帰が残る。[Issue #193](https://github.com/mikoto2000/Mederium/issues/193)

## 独立レビュー指摘への対応（2026-12-19）

[PR #194](https://github.com/mikoto2000/Mederium/pull/194) の `375b4f5944cabe409a9a7bfe33d2ffca4eeb7f5c` に対する独立レビューは **NO GO**。P1 4件・P2 2件を修正した。R1〜R6 は指摘番号であり、製品要求 R43 と区別する。以前の検証は最初の実装の記録として保持した。

| 指摘 | 反例と修正後に確認した内容 |
| --- | --- |
| R1 | 次ターンの `Running` チェックポイント保存が失敗すると、Backend が未起動なのに進行中フラグが残った。保存成功まで `WorldRun` の開始候補を公開せず、元の lease 内でストレージ停止に確定する。`Paused` と通知1件、ターンと実行台帳の未増加、保存障害中は再開不可、解除後は明示再開可能を確認。 |
| R2 | 期間更新が待機中の時計逆行を先に見つけると理由・通知が消えた。スケジューラと予算操作が共通の時計ガードを通り、`AccountingReviewRequired` を確定する。理由表示の契約と通知1件を確認。 |
| R3 | 事前の観察中判定が一時停止の受付後も使われた。明示要求の admission 閉鎖と停止・通知事象の確定を同じ短い同期区間で順序づける。Fake 時計をゲートにして手動先行時は通知0件、非手動停止確定後に Pause した場合は通知1件を確認。両経路で時計の復旧必要性を保持。 |
| R4 | 場の編集後に一時的な `Running` を経て同じ予算休眠が通知された。同じ型付き停止原因は再試行で再通知せず、明示 Start の確定または正常ターン完了で再発行可能にする。休眠再試行が予算不足のままなら同じ事象、タイムアウト等の異なる終端原因なら独立した事象とした。 |
| R5 | 旧 Backend エラーの通知後に新しい Start を差し込むと、スケジューラの後処理が再開を停止し通知を再発行した。エラー処理を元の lease 内で終える。Fake 通知を同期ゲートで保持したまま再開しても、旧エラーが新しい状態・原因に反映されないことを確認。 |
| R6 | 通知本文のための追加 SQL が状態ロックと lease を延長していた。既存カタログ読取りの表示名を確定時に固定し、状態ロックと lease の解放後、通常版が OS アダプターに非同期に渡す。保留中の通知が別の世界名へ書き換わらず、通知先が待機中でも Start が完了することを確認。 |

Red の `3462ad6` では R1〜R4 の4失敗と、R5/R6 の交差で `Paused / TurnCommunicationFailed / 通知2件` を再現。Green の `9218cb2` 後、独立再レビューの追加反例として異なる終端原因が抑止されることを `0c8b228` で確認した。原因の識別を確定する `415b50f` で通知試験12件が成功した。

独立した再レビューコンテキストで製品コード `415b50f44dd1b51426c6e48ce7a96e4aa6a04473` を固定して確認し、R1〜R6 を解消と判定した。製品コードの再レビューは **GO**。Windows の正式配布ID、バナー目視、OS上の実クリックの検証範囲は、製品コードの判定と区別する。


### 最終修正での Windows 実機確認

通常版と同じ通知アダプターを使う Windows の隔離スモークを再実行。メモリDBと Fake タイムアウトで停止させた。デバッグ配置の最小化・非前面（通知履歴 0 → 1）と、試験専用 AppUserModelID で電卓を前面にした状態（2 → 3）で、それぞれ Windows 通知履歴にタイトルと安全な本文が1件増えた。試験専用の登録を解除した。バナーの目視、配布用インストーラーの正式ID、今回の実クリックは未検証。過去の独立レビューで実施した OS 抑制・WebView へのイベント注入は履歴として区別する。Chrome の画面試験では今回もクリック相当のイベントが再開コマンドを送らないことを確認した。[Tauriの対応範囲](https://v2.tauri.app/plugin/notification/#supported-platforms)

### 修正後の回帰

- 製品コード HEAD `415b50f` で Rust ワークスペース **545成功、25 ignored**。停止通知試験12件、IMP-091 の停止表示、予算・予約・精算・Unknown と記憶の既存回帰を実行した。既定スタックの `STATUS_STACK_OVERFLOW` は、旧独立レビューで当時の main `b132587` を別ビルド先で再現した基点由来の問題。今回もローカルの Rust 回帰は `RUST_MIN_STACK=8388608` で実施。
- UI単体55、Chrome の画面操作18・レイアウト18。通常版とメモリDEVのフロントエンドビルド、Windows の通常版・メモリDEV・診断DEV・実験DEV worker のデバッグビルド、および通常版のリリースビルドが成功。
- Tauri IPC は通常版4、記憶DEV1、診断DEV5。実験DEV worker の回帰15、製品境界（通常・診断バイナリ、実験worker分離）、書式、Clippy（警告をエラー扱い）、文書・バックログ検査が通過。両順序と旧エラーの競合3ケースを各5回実行し、すべて成功。
- 最新 main `b132587bf77d034607ad75d4c9be9d9ca3a84c53` はブランチの祖先。GitHub Actions の Product Foundation と Documentation は無効化され、リモートは **NOT RUN**。

R43・AC124〜126 は修正範囲で合格。AC127 は Windows の隔離実機での通知履歴を確認済み。配布時の正式ID・バナー目視と今回の OS 上の実クリックは未確認で、Windows 通知センターへ移動した後のクリックはプラグインの既知制約。macOS・Linux の製品対応拡張は今回の対象外。実LLM・有料API・利用者DBは使用していない。

## main 統合と完了範囲（2026-12-19）

PR #194 を標準のマージコミット [`2e22bbe`](https://github.com/mikoto2000/Mederium/commit/2e22bbe80900a0a4cb04fb5006ca453f8bccbd3e) として統合した。第一親は最新 main `b132587bf77d034607ad75d4c9be9d9ca3a84c53`、第二親は承認 HEAD `e8f89ece286c10e09cd2bdf1a70e6788c837173b`。マージ済みツリーは承認 HEAD の `b3d1c0ffd0232cef25f9df066166b41316f1bb2f` と完全一致。独立再レビュー対象の `415b50f` 以後は文書4ファイルのみ、R1〜R6 は解消済み。

| マージ済みコミットでの再検証 | 結果 |
| --- | --- |
| Rust ワークスペース | 545成功、失敗0、ignored 25。通知試験12を再実行し、対象・対象外・競合・重複防止を確認。 |
| Tauri IPC と実験 worker | 通常版4、メモリDEV1、診断DEV5、実験DEV worker 15が成功。 |
| UI | 単体55、Chrome 画面操作18・レイアウト18が成功。500px と1182pxの停止理由・復旧導線で IMP-091 の回帰を確認。通常版・メモリDEVのフロントエンドビルド成功。 |
| Windows バイナリ | 通常版のデバッグ・リリース、メモリDEV・診断DEV・実験DEV worker のデバッグビルド成功。通常版・診断版の選択、実験 worker の他バイナリからの分離を確認。 |
| 静的検査 | Rustfmt、Prettier、Clippy（通常シェル全ターゲット、警告をエラー扱い）、製品境界、文書・バックログ検査が成功。 |
| GitHub Actions | **NOT RUN**。Product Foundation と Documentation は無効化、マージ SHA の実行は0件。 |

Rust 回帰は `RUST_MIN_STACK=8388608` を指定した。既定スタック不足は基点 main で再現済みで、今回の新規回帰は見つからなかった。隔離DB、Fake とローカル検証を使用し、実LLM通信・有料API・利用者DB変更は行っていない。

採用／完了の範囲は現在の Windows 向け製品機能。R43・AC124〜126 は合格。AC127 は部分確認であり、承認ツリーで行った Windows 隔離実機の最小化・別アプリ前面時の通知履歴確認を根拠とする。バナー目視、正式配布IDでの通知、最終修正後の OS 上での実クリックを [#195](https://github.com/mikoto2000/Mederium/issues/195) に残す。macOS・Linux の製品実機は未検証のまま G6 の範囲。公開リリースは対象外。
