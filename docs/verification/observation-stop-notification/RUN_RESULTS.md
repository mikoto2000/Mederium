# IMP-094 検証記録

基点は `origin/main` の `b132587bf77d034607ad75d4c9be9d9ca3a84c53`。対象は R43・AC124〜127。[ドラフトPR #194](https://github.com/mikoto2000/Mederium/pull/194)。[通知設計](../../design/OBSERVATION_STOP_NOTIFICATION.md)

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
