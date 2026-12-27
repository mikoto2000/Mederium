# #236 Windows 開発実行時の観察停止通知調査

2026-12-27 JST。調査対象は GitHub の `refs/heads/main` とローカルで一致した `d6f25175aa2bc5dd73439a868dd577d55c0851ee`。実利用時のバイナリ・停止原因・通知要求は未確認。製品要件は R43、AC124〜127、IMP-094。本文は静的調査と検証案。公開用の中間報告に、隔離ゲストの起動結果、合成 Native テスト、OS 通知の未観測範囲を記録した。[実行準備と検証記録](../verification/issue-236/RUN_RESULTS.md#review-restart-conditions)[#236](https://github.com/mikoto2000/Mederium/issues/236) · [未決事項](../product/OPEN_ISSUES.md#issue-236-windows-stop-notification)

## 確認できたこと

- #236 の報告は、クリーンスタート用の通常版開発ビルドで放置観察後に停止を発見し、画面の理由が「不明」、確認した Windows 履歴に Mederium・PowerShell 名義が見当たらず、設定の送信元一覧に Mederium がなかった、というもの。Issue コメントは0件。発生時刻、表示の正確な文言、前後のライフサイクル、明示操作・電源イベント、同一プロセスの継続、バイナリのビルド情報、当時の OS 設定は未照合。
- [#193](https://github.com/mikoto2000/Mederium/issues/193) の設計は、観察中の非手動の継続不能停止を原因不明でも対象とする。[PR #194](https://github.com/mikoto2000/Mederium/pull/194) は `2e22bbe80900a0a4cb04fb5006ca453f8bccbd3e` で統合済みで、調査対象 main の祖先。AC124〜126 は当時の回帰で合格し、AC127 は隔離 Windows で履歴登録を確認した範囲。最終修正後の実機では、デバッグ配置で最小化時に履歴 0→1、試験専用 AppUserModelID で別アプリ前面時に 2→3。初期試験のクリック受信と、最終修正後の OS 実クリック未検証を区別する。[検証記録](../verification/observation-stop-notification/RUN_RESULTS.md)
- 現行 main には起動時復旧、トレイ、場別の停止理由と通知クリック先、生成再試行の更新が入っている。既存スモークは Tauri テスト実行ファイルとメモリ DB を使う。実利用の通常版と同じアダプターを通る一方、通常版の起動、実行ファイル配置、識別子、停止分岐のすべてを揃えた比較にはならない。[起動仕様](STARTUP_LIFECYCLE.md) · [トレイ仕様](WINDOWS_OBSERVATION_TRAY.md) · [場別状態](RESIDENT_TRANSFER_IMPLEMENTATION.md) · [再試行設計](OBSERVATION_GENERATION_RETRY_DESIGN.md)
- 報告時の端末・バイナリ・親プロセス・起動コマンド・当時の OS 設定は未確認。クリーンスタートという報告はデータの開始条件を示す。実効通知送信元の特定にはビルドと実行配置の照合が必要。

## 停止から Windows 表示までの境界

| 境界 | 最新 main と固定依存で読める挙動 | 隔離試験で残す証跡 |
| --- | --- | --- |
| A. Native の停止確定 | 通常 Windows 版の `application::run` は通知プラグインを追加し、`native_sink` を注入。診断 DEV はプラグインと sink を構成せず、メモリ DEV も別入口。通常版の `transition_observation` は変更前に `may_dispatch()`・有効な admission・epoch 一致を確認し、変更後が `Dormant / Stopped / Paused / Error` のとき分類する。同一原因の連続は抑止。明示操作と同じ同期境界で順序付けする。 | バイナリ種別、起動時のプラグインと sink の有無、遷移の呼出元、前後状態と実行意図、admission／epoch の一致、原因分類、重複・除外の判定。 |
| B. 通知事象とアダプター | `DeferredStop::drop` で確定済み事象を状態ロック・lease の解放後に渡す。保存失敗でもライブ停止が確定した経路では通知し得る。通常版の sink は `spawn_blocking` に渡した時点で `Ok(())` を返し、`NotificationBuilder::show()` の戻り値を破棄する。 | 事象生成、sink 入口、キュー投入、タスク実行、プラグイン準備成功／失敗を個別に記録。`toast-request` が示すのは既存スモークの sink 呼び出し地点まで。 |
| C. プラグインと WinRT | 固定版は `tauri-plugin-notification 2.8.1 → notify-rust 4.19.0 → tauri-winrt-notification 0.8.1`。Rust の `on_action` がある通常経路は `show_tracked` を使い、`show()` の成功は準備・スレッド起動まで。通知スレッド内の `notify_rust::Notification::show` の失敗はプラグイン内で破棄される。WinRT の送信先生成と `ToastNotifier.Show` の結果は現行のアプリ側から直接観測できない。デスクトップの `permission_state` は `Granted` を返す。 | 計測可能な隔離ビルドでプラグイン内の送信試行と結果を取得。直接 WinRT probe は独立の対照とし、通常アダプターが送った証拠には数えない。 |
| D. Windows の配信 | 依存実装は実行ファイル親ディレクトリの末尾が `target\debug` または `target\release` なら通知用の ID をセットせず、`notify-rust` が PowerShell の AppUserModelID にフォールバックする。それ以外では設定の identifier を使う。通常版の設定は `dev.mederium.desktop`、`bundle.active=false`。Debug の worktree 別のデータルートは別の仕組み。パス条件による ID の選択と Windows への登録は別。 | 実効 ID と登録の有無、全体・送信元別の通知許可、バナー／履歴設定、集中モードと画面状態。WinRT の要求結果、履歴、バナー、設定一覧、クリック受信を個別に採点。 |

コード参照。[通常入口と snapshot](../../crates/mederium-desktop/src/application.rs) · [停止事象](../../crates/mederium-desktop/src/resource_driver/stop_notification.rs) · [デスクトップ通知アダプター](../../crates/mederium-desktop/src/application/stop_notification.rs) · [通常版の構成](../../crates/mederium-desktop/tauri.conf.json) · [開発版データルート](../../crates/mederium-desktop/src/development_storage.rs) · [固定版依存](../../Cargo.lock)

固定依存の4バージョンは #194 の統合時と一致する。プラットフォーム参照。[Tauri の対応条件](https://v2.tauri.app/plugin/notification/#supported-platforms) · [tauri-plugin-notification 2.8.1 の実装](https://docs.rs/tauri-plugin-notification/2.8.1/src/tauri_plugin_notification/desktop.rs.html) · [notify-rust 4.19.0 の Windows 実装](https://docs.rs/notify-rust/4.19.0/src/notify_rust/windows.rs.html) · [tauri-winrt-notification 0.8.1 の実装](https://docs.rs/tauri-winrt-notification/0.8.1/src/tauri_winrt_notification/lib.rs.html) · [Win32 デスクトップ通知と AppUserModelID](https://learn.microsoft.com/en-us/windows/win32/shell/enable-desktop-toast-with-appusermodelid) · [Windows の通知と集中モード](https://support.microsoft.com/en-gb/windows/experience/notifications-and-do-not-disturb-in-windows)

## 「不明」の読み方と切り分け順

1. **同じ停止を見ているか。** 報告時刻の幅、観察していた場の連続性、再起動・スリープ・終了・操作の有無をまず照合する。現在の版の UI は、実行意図なし・処理中でない・`Paused / Stopped / Error`・`lastError` ありで理由欄を表示する。「詳しい停止理由は不明です。」の固定文言なら snapshot の公開値 `GateClosed` が手がかりになる。ネイティブの `GateClosed` に加え `MemoryOrganizationFailed` も IPC で `GateClosed` になる。後者は通知では記憶整理の固定理由を選ぶ。UI の文言だけでは区別できない。
2. **実際に終端の停止が確定したか。** Native の `GateClosed` は、失敗レシートにより詳細な型付き失敗がない場合のフォールバック、観察中のスコープ不一致など複数経路にある。別のケースとして、ターン開始前に接続監視の flight が失効する経路は `sleep()` と `last_error=None` を確定し、条件を満たせば通知本文を「詳細不明」にする。現行 UI では `None` だけで前記の理由欄は表示されない。この引き金を、報告の表示文言が「不明」だったことだけで採用しない。起動復旧・明示操作／電源フェンス先行・同一休眠の反復・最初から休眠は対照とする。強制終了・電源断での送信や起動後の再生は R43 の範囲外。
3. **発行条件を満たしても通知経路を通らない分岐があるか。** 版・feature を確定し、A の判定と B の実行回数を突き合わせる。現行スケジューラの `!enabled() && run_intent` は `stop_or_pause(Pause, true)` を呼ぶ。`owner_gate_lost=true` の分岐は手動 Pause と区別して `transition_observation` を通るため、稼働中で条件を満たせば通知対象となる。ここでは新しい `last_error` を設定しない。既存の `background_gate_loss_removes_intent_and_regaining_it_cannot_restart` は無通知 sink の Driver で実行意図と再開禁止を確かめる試験なので、通知件数と UI の理由は Fake sink を接続した別ケースで確認する。実利用でゲートが変化した証拠はない。
4. **どの送信元で、どこまで届いたか。** B が1件なら C で準備／実送信失敗を分ける。C で WinRT 要求を受け付けても OS 表示は別判定。既定のデバッグ配置なら PowerShell、コピー配置や非定型ビルド先ならアプリの ID が選ばれ得る。後者に対応する登録がなければ送信失敗・配信抑制を疑う。履歴あり・バナーなしは集中モードやバナー設定との比較へ進む。履歴もバナーもない場合は WinRT 側の結果、実効 ID、送信元の許可、対照試験を比較して絞る。設定一覧の不在や履歴の事後観察だけでは、未発行・未登録・送信失敗・配信抑制を特定できない。

[画面表示](../../ui/src/ResourceObserver.tsx) · [Native と reason の分類](../../crates/mederium-desktop/src/resource_driver.rs) · [スケジューラ](../../crates/mederium-desktop/src/resource_driver/scheduler.rs) · [既存の停止試験](../../crates/mederium-desktop/src/resource_driver/tests/stop_notification.rs)

## 報告との照合に使う最小証跡

1. バイナリが残っていれば読み取りでファイルバージョン・製品名・SHA-256 を採り、対応するビルド記録がある場合だけソース SHA・feature をひも付ける。同一のバージョン文字列だけでは特定しない。公開記録は起動方法の分類（例 `npm run tauri dev`、埋込 UI を持つ直接起動、コピー配置、登録済み）と、exe 親ディレクトリの条件該当の有無まで。コマンドライン全体、絶対パス、ユーザー名は採取対象外。
2. 実利用側は利用者が既に確認した時刻範囲、停止理由ラベル、起動し直したか、最小化・スリープ・操作の有無、Mederium／PowerShell の該当有無を優先する。残存する端末メタデータや既存の公開 UI で判明する項目だけを追加する。対象バイナリまたはプロセスを特定できなければ版照合は未確認とする。現端末の状態を過去の配信状態として扱わない。
3. DB を必要とする突合は、まず隔離 DB の SQLite 正本で実施する。`observation_lifecycle_events` の順序・前後状態・実行意図・運転世代・停止分類と、`observation_runtime_details` の停止分類・復旧参照の有無を比較する。起動復旧や保存失敗、場切替がある場合は最後のスナップショットだけで判断しない。会計照合は狭い対象の通信・結果・usage の **状態コード**、口座別精算の有無、実行件数に限定する。停止時に関連実行がなければ dispatch 前の経路も残す。Unknown は保持する。利用者 DB を開く必要が残る場合は別途対象と方法を絞り、許可された整合済みの読み取り専用スナップショットで列を列挙した投影だけを使う。稼働中の DB／WAL をコピー・変更・更新しない。既存の通常版の性能記録や会計記録を、通知の発行証跡として扱わない。
4. 隔離計測は試験内連番、単調時刻または相対時刻、段階、エラーの固定分類を使う。WinRT の HRESULT は必要時だけ数値で残し、エラー文字列や OS 全体のイベント／通知一覧は取り込まない。公開の試験結果には合成名のみを使い、世界・場・ターン・execution の生 ID、実データの名称、接続先、会話、非公開記憶、本文、資格情報を含めない。現行トーストは登録済み世界・場名を本文に含む。AC126 の要件文の「世界の表示名と固定の案内」と、場名を含む現行コードとの整合および OS での実ペイロードは未確認。世界・場 ID と世代は Native のクリック用 `extra` と再表示時の snapshot に使い、Windows のトースト本文やクリック通知イベントには載せない。診断には名称も ID も出力しない。

[場別保存と固定理由の復元](../../crates/mederium-desktop/src/resource_driver/observation_runtime.rs) · [場別ライフサイクル記録](../../crates/mederium-desktop/schema/resources_0063.sql) · [起動時復旧](../../crates/mederium-desktop/src/generation2/recovery.rs)

## 隔離 Windows 検証案

開始は並行計測の終了後。専用 Windows VM または別の隔離 Windows ユーザーセッションで実施し、固有のビルド先・DB・WebView プロファイルを確認する。合成カタログ、Fake 時計・乱数・Backend を使い、実 LLM 宛ての送信と資格情報へのアクセスを遮断する。登録や通知設定の変更は別途許可された隔離試験の候補。ホスト Windows での追加の合成対照では Native テストが合格した。既存の試験条件で外向き通信の遮断を確認できず、通常版起動と合成通知の発行は保留した。[隔離条件の確認](../verification/issue-236/RUN_RESULTS.md#review-restart-conditions) · [ホスト試験の実行前判定](../verification/issue-236/RUN_RESULTS.md#host-trial-result)

| 順序 | 試験 | 期待結果と判断 |
| --- | --- | --- |
| 1. Native の対照 | 既存の `committed_stops_use_fixed_reasons_and_emit_once_per_running_edge`、`network_invalidation_notifies_but_reopening_does_not_replay_the_stop` と競合・保存失敗のテストを対象 SHA で実行。Fake timeout、`GateClosed`、`MemoryOrganizationFailed`、接続監視の失効、オーナーゲート喪失、予算休眠を分け、UI の理由欄も照合。 | 対象の停止は確定・発行各1件。起動復旧、手動 Stop/Pause/Quit、正常沈黙・待機、同原因の休眠反復は0件。正常再開後の新規停止は1件。Native 停止理由、UI 公開値、通知固定分類を別々に記録。 |
| 2. 既存 Windows スモーク | 承認済みの既存ハーネス `cargo test -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test --locked windows_toast_smoke -- --ignored --nocapture`。既定の最小化と `MEDERIUM_IMP094_VISIBLE=1` で別アプリ前面を各1回。実際のテスト exe の配置と実効 ID を毎回記録。 | Fake timeout を `Paused` に確定し、1回だけ要求。試験設定の identifier、通常版 ID、PowerShell フォールバックのどれが実効かを示す。専用 ID を設定したことだけで WinRT 送信元を判定しない。 |
| 3. 報告形態に揃えた通常入口 | `npm run tauri dev` または確認できた報告時の入口と同じ方法で、通常シェル・設定・アダプターを通す。決定的な停止注入が必要なら、別途合意した製品非同梱の計測用ハーネスで Fake を境界注入し、起動バイナリとの違いを明記。Fake timeout を陽性対照とし、同じ起動で `GateClosed` の停止を再現。 | A〜C の段階を対応付け、各停止につき要求1件。未確認の報告時バイナリと、対象 main の再現は別結果として記録。Fake が通常入口に接続できない場合はスモークと起動構成の結果を合算しない。 |
| 4. 配置と OS 配信の対照 | 同じ合成停止で、既定 `target\debug` と、それ以外のコピー／カスタム出力を比較。後者では同じ試験 ID の未登録・登録済みを比較。既定配置では PowerShell 名義を確認する。通知許可・集中モード OFF を陽性対照とし、集中モード ON または送信元 OFF を一要因ずつ変更。必要なら同じセッション・同じ ID で WinRT 単体 probe を実行。 | 既定配置・登録済み対照で最小化と別アプリ前面を確認。バナーなし・履歴あり、送信失敗・履歴なし、送信元抑制を区別する。送信元一覧の有無は各回の観測値として記録する。 |
| 5. 失敗・クリック回帰 | sink エラーと OS 抑制の両方で SQLite の停止・精算・復旧を検査。バナーが出た場合は表示中の実クリックを別試行で行い、最小化・トレイからのフォーカス、現在の場／世代を確認。場が異なる場合は箱庭に戻る既存挙動を確認。 | 通知による開始・復旧コマンド、追加送信・追加予約は0件。トレイ代替導線を維持。バナー実クリック、履歴からのクリック、WebView イベント注入の結果を分ける。 |

各試行で、対象 SHA とビルド種別、試験 ID と実効送信元、試験時刻、ウィンドウ状態、通知設定、確定回数、sink 回数、プラグイン準備、WinRT の結果を記録する。Windows 側は、対象タイトルの**履歴件数の差**、観測時間内の**バナー目視の有無**、設定の**送信元一覧の有無（事前／事後）**を別欄にする。観測できなかった欄には「未観測」と記す。正式配布 ID での一連の検証は [#195](https://github.com/mikoto2000/Mederium/issues/195) の完了条件として独立に扱う。

## #236 の完了条件と現在地

| Issue の完了条件 | 今回得た証拠 | 完了に必要な後続証拠 |
| --- | --- | --- |
| 1. 報告・適用版・起動形態・停止経路・対象条件を照合 | 報告、最新 main の SHA、統合 SHA、通常版の発火／除外条件、前回隔離試験の形態を照合。実利用版と停止時の時系列は未確認。 | 可能な範囲で版と起動形態を特定し、報告時の停止が同一プロセス・同一世代の観察中に起きたか、確認不能な項目を明記。 |
| 2. 発行・配信のどの段階かと「不明」の原因を説明 | UI の `GateClosed` への集約と Native の型付き分類・無理由停止を確認。アプリの `show()` とプラグイン内送信の観測欠落を特定。 | 採取可能な既存証拠と、同じ候補分岐を使った隔離 A〜D の結果で原因を絞る。証拠が残らない場合は再現結果と報告時に遡及できない境界を明記。 |
| 3. 隔離 Windows で再現し履歴・バナー・一覧を別記録 | #194 の履歴証拠と制約を確認。隔離ゲストで通常版の起動完了を確認できなかった。合成 Native テストは合格し、Windows での通知再現は未実施。 | 通常開発入口と隔離対照の試行表。履歴、バナー、送信元一覧は別欄。ID が異なる試験結果からの推定は明示。 |
| 4. 原因・対応・影響・回帰・残課題を報告 | 条件別の修正候補と回帰を提示。追加実装と採否は未決。 | 再現・証拠で採用候補を絞り、R43／AC124〜127 と IMP-091 の表示への影響を記録。修正の着手と公開・統合は別途判断。 |

## 証拠に応じた最小修正候補

| 証拠で判明した境界 | 候補 | 回帰と影響 |
| --- | --- | --- |
| A で生きていた観察の非手動終端だけ事象が抜ける | 再現できた分岐だけ既存の `transition_observation` と同じフェンス／lease／固定分類に接続。オーナー喪失はすでにこの境界を通るため、再現で欠落する条件が判明したときに修正を検討。 | 直接原因と通知1件、手動先行0件／自動先行1件、起動復旧0件、同一休眠抑止、旧世代の再適用なし。 |
| 同じコードが UI で「不明」に集約され、既に安全な直接原因がある | 原因が確定した停止だけ公開理由への写像を検討。既存の記憶・モデル・精算の復旧導線を確認する。 | 既知理由と証拠不足のフォールバックの表示、トレイと UI の理由、状態・送信・会計の同一性。 |
| B／C の失敗が見えず再現を判定できない | 隔離ハーネスに短い段階記録を加える。通常版の最小候補はアダプターが既に受け取れる準備エラーの固定分類。WinRT の結果が必要なら隔離した依存計測で先に確認し、永続ログや依存変更は証拠に応じて判断する。 | 失敗でも停止・精算・復旧を維持。payload、個人値、送信先の露出なし、重複や再送なし。 |
| 実効 ID・登録の差だけで失敗 | 開発入口の対応範囲を明記。開発版に安定した製品名義が必要と決まった場合に限り、開発／テスト用の明示的な登録手順や別 ID を評価。 | 既定配置、コピー配置、登録・解除、既存のクリックとトレイ、データ分離を再確認。配布用の正式 ID は #195 で評価。 |
| Windows の配信設定で説明できる | 該当の発行条件・送信元と設定確認を案内。画面の停止理由とトレイの導線を利用できることを確かめる。 | 集中モード・OS 抑制時も UI・復旧・会計は同じ。設定を強制・回避しない。 |

軽量検証は `python scripts/check_docs.py`（Markdown 410件）、`python scripts/check_product.py`、`python scripts/test_tauri_startup.py` の CLI 起動構成・アイコンの2件に合格。起動構成テストは標準の `npm run tauri dev` が使う feature 設定を静的に確認した。この静的工程では製品起動・Rust ビルド・隔離 Windows の実行は未実施。後続で行った隔離ゲストの起動試行と独立レビュー指摘の反映は実行記録を参照。

今回のセキュリティレビューは調査計画の静的確認。計測は Native の観測に限定し、WebView の通知送信権限、資格情報、承認、Unknown、精算、記憶保全に追加アクセスを設けない。新規依存は追加していない。既存通知プラグインは MIT／Apache-2.0 のまま。利用者 DB、実運用プロセス、OS 設定は変更せず、実 LLM 通信と重いビルド・再現起動は実施していない。過去の実利用時の停止原因、通知要求、OS 配信は未確定。#195 と IMP-094 の採否・検証状態は既存記録を参照する。
