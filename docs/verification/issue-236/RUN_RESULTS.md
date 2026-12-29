# #236 Windows 停止通知の調査記録

2026-12-27 JST。Windows の観察停止通知に関する公開用の中間報告。調査基点は main `d6f25175aa2bc5dd73439a868dd577d55c0851ee`。対象は R43・AC124〜127 と IMP-094／IMP-091。[隔離 Windows の実行結果](#windows-replay)と[Native の対照結果](#host-trial-result)を参照。[報告 #236](https://github.com/mikoto2000/Mederium/issues/236) · [調査設計](../../design/WINDOWS_STOP_NOTIFICATION_INVESTIGATION.md)

## 実機実行前の静的確認

| #236 の完了条件 | この工程の証跡 | 残作業 |
| --- | --- | --- |
| 1. 適用版・起動形態・停止経路・通知対象の照合 | 利用者報告の4項目を確認。通常版の開発起動設定が `app-shell` を有効にし、通常 Native 入口が通知プラグインと sink を設定することを確認。#194 の統合 SHA `2e22bbe` は main の祖先。 | 報告時の exe、配置、同一プロセス・観察世代、停止前後の操作や電源イベントは未確認。 |
| 2. 発行・配信と「不明」の説明 | Native の `GateClosed` と `MemoryOrganizationFailed` は、通知分類が異なる一方で双方とも公開 snapshot の `GateClosed` となる。通常版のトースト処理はキュー投入、プラグイン準備、WinRT 送信の失敗箇所を外部へ返さない。 | 報告時の直接原因と発行の有無は未確認。実効送信元と失敗箇所を再現で照合する。 |
| 3. 隔離 Windows 再現 | 既存スモークの Fake、専用 ID、テスト exe、観測範囲を確認。今回の履歴、バナー、送信元一覧はすべて未観測。 | 隔離 Windows で通常開発入口とスモークを確認する。 |
| 4. 原因・対応・影響・回帰・残課題 | 失敗段階ごとの修正候補と回帰試験、合成データ用の SQLite 投影、実機観測手順を準備した。 | 実機の証跡で候補を絞り、製品修正の着手を判断する。 |

## 静的照合で絞れた点

- `GateClosed` の汎用停止と `MemoryOrganizationFailed` は、現行 UI では「詳しい停止理由は不明です。」となる。保存成功時は場別の SQLite に型付き理由が残るため、同じ観察世代を特定できれば区別できる。接続監視の失効で `last_error=None` の停止は、通知に「詳細不明」を使うが現行 UI の理由欄は表示しない。オーナー条件喪失は停止通知の判定を通るが、新しい理由をセットしない。通常アプリではこの条件が Windows x64 判定と WebView2 のブラウザ保存無効化確認から成り、確認した配線上では起動後にこの値を下げる経路は見つからなかった。オーナー条件喪失は Fake 対照に残す。[UI](../../../ui/src/ResourceObserver.tsx) · [公開分類と通常入口](../../../crates/mederium-desktop/src/application.rs) · [停止通知の分類](../../../crates/mederium-desktop/src/resource_driver/stop_notification.rs) · [ブラウザ保存の確認](../../../crates/mederium-desktop/src/webview_security.rs)
- 現行の通知アダプターは `spawn_blocking` への引き渡し後に成功を返し、プラグインの `show()` の結果を保持しない。固定版 `tauri-plugin-notification 2.8.1` の通常経路はクリック監視用の通知スレッドを起動する。プラグインの成功が示すのはそのスレッド起動までで、そこで起きた `notify_rust::Notification::show` の失敗は保持しない。WinRT の通知先作成と `Show` の呼び出しを分けて記録する必要がある。[アダプター](../../../crates/mederium-desktop/src/application/stop_notification.rs) · [通知プラグインの固定版ソース](https://docs.rs/tauri-plugin-notification/2.8.1/src/tauri_plugin_notification/desktop.rs.html) · [WinRT 連携の固定版ソース](https://docs.rs/tauri-winrt-notification/0.8.1/src/tauri_winrt_notification/lib.rs.html)
- 送信元の切替条件は **exe の親ディレクトリ名の末尾**。通常開発の `…\target\debug\mederium.exe` は PowerShell の AppUserModelID へのフォールバック候補。Cargo のテスト exe が `…\target\debug\deps\…exe` ならテスト設定の `dev.mederium.imp094.smoke` が候補。通常シェルを別の親ディレクトリから実行する場合も、固定版実装では設定の ID を選ぶ。Cargo のカスタム出力先やターゲットトリプルを使うと判定が変わり得る。親シェルの名前や worktree 別データルートから送信元は判定できない。実際の設定一覧への登録・配信は各回観測する。[既存スモーク](../../../crates/mederium-desktop/src/resource_driver/tests/stop_notification.rs) · [固定版の ID 選択](https://docs.rs/tauri-plugin-notification/2.8.1/src/tauri_plugin_notification/desktop.rs.html) · [PowerShell のフォールバック](https://docs.rs/notify-rust/4.19.0/src/notify_rust/windows.rs.html)
- スモークの `toast-request` は通知 sink の呼び出し直前に出る。この行で確認できるのは sink 呼び出し地点までで、アダプターのキュー投入・プラグイン準備・WinRT 送信はそれぞれ別の証跡を要する。テスト本体の戻り値は Tauri の終了コードで、Windows 履歴・バナー・設定一覧は自動検査の対象外。将来の試行は `toast-request` と、別に観測した停止状態・送信結果・Windows 側の結果を記録する。#194 の実機証拠は当時の手動観測であり、今回の起動方式と停止分岐に対する結果は未取得。[#194 の検証記録](../observation-stop-notification/RUN_RESULTS.md)

## 合成データでの照合用 SQL

隔離 DB の既知の場と事前に確定した連番範囲をバインドする。世代は同一試行内の照合に使う。最初の投影で `GateClosed` と `MemoryOrganizationFailed` を比較し、次の投影で現在の値と復旧参照の有無を確認する。0063 適用前に作成されたライフサイクル行は、0063 適用後に追加列を読むと運転世代が `0`、停止理由が `NULL` となる。イベントはライフサイクルまたは実行意図が変わった場合だけ追加され、時刻・通知事象・OS 結果を持たない。起動復旧でも同じ表に遷移が入り得る。[0060](../../../crates/mederium-desktop/schema/resources_0060.sql) · [0063](../../../crates/mederium-desktop/schema/resources_0063.sql) · [起動復旧](../../../crates/mederium-desktop/src/generation2/recovery.rs)

```sql
SELECT sequence, prior_lifecycle, lifecycle, run_intent, run_generation, stop_reason
FROM observation_lifecycle_events
WHERE place_id = :fixture_place AND sequence > :before AND sequence <= :after
ORDER BY sequence;

SELECT run_generation, stop_reason, recovery_turn_id IS NOT NULL AS has_recovery_reference
FROM observation_runtime_details
WHERE place_id = :fixture_place;
```

精算の比較が必要なケースでは、試験がひも付けた execution だけを対象とし、通信ステータス・結果ステータス・有効 usage のステータスと、各必須口座の該当 usage revision に精算行があるかを記録する。関連 execution がない場合は件数0を残す。実運用 DB の入手や読み取りは今回の試行に含めていない。[通信・結果・usage・口座](../../../crates/mederium-desktop/schema/resources_0006.sql) · [有効 usage と口座別精算](../../../crates/mederium-desktop/schema/resources_0008.sql)

## 隔離再現の実行順

1. 並行試験の終了後に、隔離 Windows、合成初期状態、固有のビルド先・データ・WebView プロファイル、実送信先と資格情報に接続しないことを確認する。標準開発起動との比較には `npm run tauri dev` の構成を使い、Cargo 出力先を既定の末尾に揃える。開発版の worktree 別データと Windows の通知 ID は別々に確認する。[起動手順](../../../DEVELOPMENT.md#起動とビルド) · [開発データの分離](../DEVELOPMENT_STORAGE.md)
2. Native の Fake sink 対照には `cargo test -p mederium-desktop --lib --locked resource_driver::tests::stop_notification` を使う。タイムアウト、汎用停止、記憶整理、未発行の手動先行・起動復旧を照合し、別の場に切り替えて元に戻した場合も元の停止理由と世代を確認する。現行テストの通知本文で Native の分類を確認できる。通常入口との照合では公開 snapshot と上記の SQLite 投影を個別に採点する。
3. 既存スモーク `cargo test -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test --locked windows_toast_smoke -- --ignored --nocapture` を陽性対照に使う。最小化と、`MEDERIUM_IMP094_VISIBLE=1` で別アプリを前面にした状態を比較する。試験 ID と実効 ID の違いは exe 配置と Windows 上の観測で確認する。実効 ID を確認できない回は候補だけを記録する。
4. 同じ合成停止を報告に近い開発入口で確認する。既存のスモークは通常版の通知アダプターを使うが、`application::run` の Driver 組み立てを通らない。既存の `playable-proof` の UI 起動用 builder にも通知プラグインがない。通常入口で停止まで確認するには製品非同梱の隔離計測で Fake を接続し、実利用との差を記録する。Fake を安全に接続できない場合は通常入口の起動構成とスモークの停止を別試行とする。WinRT 単体の対照は別試行にする。
5. 試行ごとに合成名で区別し、下の列を記録する。表示待ちの後に、両候補のうち確認できた送信元を調べる。バナー観測とバナー実クリックは別試行にして履歴採点への影響を避ける。未観測、観測して0件、該当なしを区別する。設定変更を要する対照は専用隔離環境でのみ検討する。

| 試行 | 停止分類・確定回数 | sink・タスク・準備 | WinRT 通知先作成・Show | exe の配置・実効 ID | 履歴差分 | バナー | 送信元一覧の事前／事後 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| スモーク最小化・タイムアウト | 未実施 | 未観測 | 未観測 | 未観測 | 未観測 | 未観測 | 未観測 |
| スモーク別アプリ前面・タイムアウト | 未実施 | 未観測 | 未観測 | 未観測 | 未観測 | 未観測 | 未観測 |
| 報告に近い通常入口・タイムアウト陽性対照 | 未実施 | 未観測 | 未観測 | 未観測 | 未観測 | 未観測 | 未観測 |
| 報告に近い通常入口・汎用停止と記憶整理を各1回 | 未実施 | 未観測 | 未観測 | 未観測 | 未観測 | 未観測 | 未観測 |

## 実機実行前の検証とレビュー

- 文書・製品境界検査、CLI 起動構成・アイコンの静的テスト2件を実行した。合成 SQLite で 0060／0063 の実トリガーと上記の両 SELECT を確認した。旧イベント、両停止分類、別の場、連番範囲、復旧参照の有無を照合した。
- 通知の準備失敗だけが確認された場合はアダプターで取得可能な固定エラー分類、WinRT 失敗なら実効 ID・登録・WinRT 結果、受理後に履歴やバナーが欠ける場合は Windows 側の配信観測を基に対応を判断する。画面の理由だけが問題なら既に判明した型付き理由の公開写像を検討し、精算・復旧と記憶の保護を回帰で確認する。
- セキュリティ静的レビューでは Native の段階と固定分類の計測に限定した。記録対象に資格情報、接続先、記憶、本文、生 ID を含めない。実利用 DB・プロセス・OS 設定の変更、実 LLM 通信、新規依存および製品コードの変更は行っていない。
- この時点では軽量確認で保留。Rust ビルド、通常版の起動、隔離実機は後段の記録を参照。実利用時の版と経路の照合は未実施。#195 の正式配布条件は同 Issue で追跡する。PR・CI・統合・専用 worktree の削除は調査完了後の工程。[#195](https://github.com/mikoto2000/Mederium/issues/195)

<a id="windows-replay"></a>

## 隔離 Windows での実行結果（2026-12-27 JST）

ネットワークを無効化した Windows Sandbox では、通常版が起動時セットアップで終了した。ゲストでの Fake 停止と OS 通知は未実施。過去の実利用で報告された観察停止との関係は未確認。

### 実行条件と実際の操作

- Windows Sandbox で合成データ用の専用環境を使った。試験入力は読み取り専用の共有とし、出力先を分離した。試験条件として競合がないことと必要な空き容量を確認した。[Sandbox の設定](https://learn.microsoft.com/en-us/windows/security/threat-protection/windows-sandbox/windows-sandbox-configure-using-wsb-file)
- 通常版は `app-shell,custom-protocol` の埋め込み UI を持つ未改変の Debug exe を、ゲスト内の `target\debug` 相当から起動した。通常版の Native 入口と共通設定を使った。`npm run tauri dev` は CLI の設定と `app-shell` 選択を静的に照合した範囲で、Vite を含む起動経路は未実行。既存スモークは Tauri テスト exe、メモリ DB と Fake、試験用 ID を使う。既存試験の計測用コピーでは、ソースを追跡対象外に複製し、合成世界名、3種類の Fake 停止、Native／プラグイン／WinRT の固定分類ログを加えた。通常版のビルドや製品ソースにこの計測は含まれていない。[通常版の起動手順](../../../DEVELOPMENT.md#起動とビルド) · [既存スモーク](../../../crates/mederium-desktop/src/resource_driver/tests/stop_notification.rs)

| 項目 | 観測結果 |
| --- | --- |
| 事前確認 | 専用ゲストに WebView Runtime のディレクトリが存在した。この照会の範囲はディレクトリの存在まで。 |
| 通常版・初回 | ウィンドウハンドルと専用 Debug データのルート1件を一時確認。アプリは終了し、SQLite ファイル0件。製品ウィンドウの表示と起動完了は未確認。その後の Native テスト完了や通知の証跡は得られなかった。 |
| 通常版・新しいゲストで再試行 | exe の起動後に終了を観測した。製品ウィンドウのタイトル・専用 SQLite DB とも確認できなかった。固定分類は Tauri 2.12.7 の `app.rs:1444` のセットアップエラーによる panic と、ゲスト内 stderr の WebView 文字列一致まで。HRESULT・プロセス終了コード・生 stderr は取得できなかった。具体的な失敗段階は未確認。 |
| 停止理由・通知段階 | 通常入口の起動確認を条件として停止したため、Fake 停止、Native 要求、アダプター、WinRT の送信先生成・`Show` はいずれも未確認。計測用 exe の配置2種類が同一内容であることはハッシュで確認した。 |
| Windows 履歴 | 未観測。 |
| Windows バナー | 未観測。ゲストの起動画面確認はバナー試験より前で、通知結果の証拠には含めていない。 |
| Windows 通知設定の送信元一覧 | 未観測。スタート項目の照会結果は送信元一覧の判定に使っていない。 |
| 終了 | 試験用ゲストを終了した。利用者のアプリ・DB・Windows 通知設定は操作していない。 |

Tauri 2.12.7 の `app.rs:1444` は、`RuntimeRunEvent::Ready` で呼ぶ `setup` のエラーをまとめる。内部には設定済みウィンドウの生成、アセットのセットアップ、製品の setup hook が含まれる。WebView の文字列一致から、ウィンドウ生成と製品 hook のどちらで失敗したかは判定できない。事前確認は Runtime ディレクトリの存在までで、使用可能な Runtime のバージョンとセットアップ失敗の原因は未確認。Sandbox 固有の障害か、報告された停止に関係するかも未確認。[Tauri のエラー処理](https://docs.rs/tauri/2.12.7/src/tauri/app.rs.html#1442-1446) · [Tauri の setup 本体](https://docs.rs/tauri/2.12.7/src/tauri/app.rs.html#2688-2702) · [製品の setup hook](../../../crates/mederium-desktop/src/application.rs)

### 完了条件の判定

| #236 の条件 | 今回の判定 |
| --- | --- |
| 1. 実利用と版・起動形態・停止経路・通知対象を照合 | 部分確認。固定 main と検証用 Debug exe の構成は照合済み。実利用時のバイナリと停止経路は未確認。 |
| 2. 「不明」の原因と発行・配信経路を説明 | 部分確認。公開表示に集約される複数の Native 理由と現行の観測欠落は静的に確認。報告の直接原因と通知発行の有無は未確認。 |
| 3. 隔離 Windows で再現し履歴・バナー・設定一覧を個別記録 | 未達。通常版の起動前提が満たせず、3項目すべて未観測。 |
| 4. 原因、対応案、影響、回帰、残課題を報告 | 部分確認。対応と回帰の候補、制約と残課題は記録済み。報告事象の原因判定は未達。 |

AC124 と AC125 は基点の現行コードと既存試験を静的に照合した。AC126 は Fake sink の既存試験と、OS 失敗が通常フローに伝播しない構造まで静的に照合した。要件に記載されたペイロードは世界の表示名と固定の案内。現行コードは該当する場の表示名も本文に追加する。後続変更と AC126 の整合、OS に配信される実ペイロードは未確認として残す。ゲスト試行での AC124〜126 の実機再判定は未実施。Native の合成対照で確認した範囲は後段を参照。AC127 の実機判定は未達。#194 の従来証跡と #195 の正式配布条件はそれぞれの記録で追跡する。[AC124〜127](../../quality/ACCEPTANCE_CRITERIA.md) · [現行の通知本文](../../../crates/mederium-desktop/src/resource_driver/stop_notification.rs) · [#195](https://github.com/mikoto2000/Mederium/issues/195)

### 対応と回帰試験の候補

1. 次の隔離環境では、通常版で WebView の製品ウィンドウと新規 DB までを先に確認する。起動が失敗する場合は、Tauri の固定エラー分類と、アプリのデータストア・ウィンドウ・電源通知のどこまで進んだかだけを記録する。製品の通知修正を判断する材料として、観察停止以降の証跡が必要。
2. 通常起動の前提が揃ったら、既存スモークのタイムアウトを陽性対照とし、同じ配置・実効送信元で汎用停止と記憶整理失敗を各1回比較する。Native 分類・公開 UI・要求数・アダプター準備・WinRT の戻り値・履歴・バナー・設定一覧を個別に採点する。既定配置とテスト exe の配置の対照では送信元登録の有無も確認する。
3. 再現で障害が確認された境界に修正を絞る。Native で対象停止の事象漏れが判明した場合は既存の停止確定境界に接続する。プラグイン準備失敗なら既存の戻り値を固定分類で記録する候補を評価し、WinRT の送信失敗なら実効 ID と登録を先に照合する。通知が失敗する対照では停止・SQLite 状態・口座別精算・Unknown・復旧が保たれ、同一事象の再送が0件であることを確認する。新たな停止と手動先行、再起動、クリック時の再開なしも回帰対象に含める。

### ビルド・記録の安全性

通常版フロントエンド、通常版 Rust Debug exe、既存スモークを含む Rust テスト exe、計測用の Rust テスト exe のビルドは成功。テスト exe のビルドは `--no-run`。実 LLM や資格情報にはアクセスせず、利用者のデータをゲストに共有しなかった。計測は製品と同じ依存バージョンを使い、試験用コピーだけで2件のソースを差し替えた。固定版2件はいずれも MIT と Apache-2.0 のデュアルライセンス。公開用資料には合成試験の条件と匿名化した判定だけを載せる。ゲスト外が映った画像、生 stderr、ビルドログ原本は公開対象外。製品変更、push、PR、#195 の更新は行っていない。

<a id="review-restart-conditions"></a>

## 独立レビュー指摘への反映と再開条件

独立レビューで求められた証拠範囲の明記と匿名化を反映した。#236 の AC1・AC2・AC4 は部分確認、AC3 は未達。調査全体は未完了。

### 保存先の分離と試験範囲

- 通常 Debug ビルドと計測用スモークの成果物を専用領域に保全した。実利用データは開いていない。
- 通常 Debug 版はビルド元の正規化パスから得た ID を埋め込み、Tauri の `appDirectoriesOverride` に `$DATA/dev.mederium.development/worktrees/<ID>` を設定する。Windows の通常配置は `%APPDATA%\dev.mederium.development\worktrees\<ID>\generation-2\mederium.db`。同じ ID で DB・ロック・Tauri のデータと既定 WebView 保存先を分け、資格情報にもビルド別の名前空間がある。既にある exe のコピー、実行時の作業ディレクトリ、Cargo の出力先を変えても ID は同じ。通常 Debug exe で任意の DB ルートを実行時に指定する既存の製品オプションは見つからなかった。Release は通常配置に従う。検証用 exe の保存先指定を通常版の実行時切り替えには使えない。[開発データの現行仕様](../../../DEVELOPMENT.md#開発データと資格情報) · [Tauri Context の設定](../../../crates/mederium-desktop/src/application.rs) · [ビルド時 ID](../../../crates/mederium-desktop/src/worktree_identity.rs) · [資格情報の名前空間](../../../crates/mederium-desktop/src/credentials.rs)
- 実利用環境から OS 通知まで分離した形で、通常版の起動と停止を続けて確認できる環境は未確認。

| 現環境での候補 | 判断 |
| --- | --- |
| 同一ユーザーのホストで専用 worktree の通常 Debug exe を使う | DB・WebView・資格情報の名前空間は分けられる。Windows の通知履歴・バナー・送信元設定は同じセッションに属し、実効 AppUserModelID が PowerShell または通常版の設定 ID と重なり得る。同一ユーザーでの追加試験を行う場合は、合成通知だけを識別し、外向き通信を遮断できる条件が必要。 |
| Native の Fake sink や既存のトレイ用 `windows_owned_tray_smoke` を使う | Fake sink なら停止分類と発行件数の確認候補。トレイ用スモークは空の専用一時フォルダー下に DB・WebView・アプリデータを置けるが、実通知プラグイン／sink を組み立てず、通常版の `application::run` も経由しない。補足のウィンドウ・停止試験に限られる。今回の追加実行はなし。 |
| 既存の Windows Sandbox や専用 Windows セッションを使う | 確認できた Sandbox ゲストは終了済み。通常版が起動でき、DB・WebView・通知のセッションを利用者環境から分離できる既存環境が利用可能になった時点で再開判定する。現時点で全経路を代替できる環境は未確認。 |

[既存のトレイ用試験](../../../crates/mederium-desktop/src/application/tray/windows_test.rs) · [通知 sink 用試験](../../../crates/mederium-desktop/src/resource_driver/tests/stop_notification.rs) · [固定版の実効 ID 選択](https://docs.rs/tauri-plugin-notification/2.8.1/src/tauri_plugin_notification/desktop.rs.html)

### 環境が確認できた後の試験計画

1. レビューの専用 Windows VM・専用ローカルユーザー案は隔離条件の例。現条件での代案は、既に利用可能な同等の専用 VM または既存専用ユーザーセッションを確認すること。固有の保存先と WebView プロファイル、外部 LLM へ送信しない Fake、利用者と分離した通知履歴を確認する。いずれかが確認できなければ実機試験を開始しない。
2. WebView2 のインストール先の存在確認と、`GetAvailableCoreWebView2BrowserVersionString` が返すバージョンと検出の成否を別欄に記録する。段階診断は、Tauri Ready、設定ウィンドウ／WebView 生成、製品 hook 到達、専用 SQLite 初期化、WebView 設定の確認、電源通知の登録を分ける。必要な計測は試験専用コピーで検討し、段階名と固定分類、取得できた場合の HRESULT と終了コードのみを残す。通常版の製品ウィンドウと新規 DB を確認できた後に停止試験へ進む。埋め込み UI の Debug exe と Vite を使う `npm run tauri dev` は実行入口を分けて記録する。[WebView2 の版検出 API](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/webview2-idl#getavailablecorewebview2browserversionstring)
3. Fake timeout を陽性対照とし、同じ配置・実効 ID で `GateClosed` と `MemoryOrganizationFailed` を比較する。Native の理由、公開 snapshot、sink 呼び出し、アダプター準備、WinRT の送信先生成と `Show` を別欄にする。その後、通知本文の合成世界名で対象を識別し、履歴件数の差、所定の観測枠でのバナー、送信元一覧の事前／事後を個別に記録する。未観測と観測した0件を区別する。AC126 の本文確認には合成世界名と合成場名を使い、各フィールドの有無と要件との差を記録する。実データ名・生本文・画像は公開用の表に含めない。

<a id="host-trial-preparation"></a>

## ホスト Windows での合成通知試験の準備

合成通知1件を対照とする計画を作成した。通常 Debug 版と計測用スモークのビルド成果物を照合し、試験用の DB と既定 WebView データの保存先が未作成であることを確認した。計測用スモークはメモリ DB、専用の一時 WebView プロファイル、合成世界名と Fake timeout を使う。試験用成果物の識別情報と元の記録はローカルに保全した。

通常版の起動とスモークの停止は別々に判定する。通知を試す場合は、合成世界名・試験時刻・実効 AppUserModelID で対象の1件を識別し、履歴・バナー・送信元設定一覧を個別に観測する。対象を切り分けられない項目は未観測とする。既存の通知履歴や OS 設定の変更、新規の送信元登録は試験条件に含めない。[通知の観測範囲](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener)

<a id="host-trial-result"></a>

## ホスト Windows での実行前判定と Native の対照（2026-12-27 JST）

**既存の試験条件で外向き通信の遮断を確認できず、通常版の起動と合成通知の発行を保留した。** 過去の実利用で観察が停止した直接原因、通知要求の有無、OS での配信結果は未確定。[WebView2 のデータとプライバシー](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy)

| 確認項目 | 観測・判定 |
| --- | --- |
| 合成条件 | 既存の Native テスト exe を照合し、メモリ DB と Fake sink を使用した。Fake sink は要求を記録して失敗を返す。実キーや実 LLM、実利用データは使用していない。 |
| 試験名 | `committed_stops_use_fixed_reasons_and_emit_once_per_running_edge` が1件合格。[Native の既存テスト](../../../crates/mederium-desktop/src/resource_driver/tests/stop_notification.rs) |
| 7分類 | 通信失敗、タイムアウト、応答形式不適合、記憶整理失敗、精算確認が必要な停止、原因不明の停止、予算休眠。 |
| 停止保存・通知要求・再送 | 各ケースで停止後の状態が SQLite のチェックポイントと一致した。固定分類とともに確定遷移ごとに Fake sink を1回呼び出した。同じ停止の状態読み取りや再評価による再送は0件。 |
| 通常版と計測用スモーク | 起動前に保留。通常版の画面と SQLite の実機確認、通知アダプターのキュー投入、プラグイン準備、WinRT の通知先生成と `Show` は未観測。OS 通知の発行操作は0件。 |
| Windows の履歴 | 対象通知は未観測。 |
| バナー | 対象通知は未観測。 |
| 送信元設定一覧 | 対象通知は未観測。 |

外向き通信を遮断できる試験条件が揃った場合は、通常版起動と合成スモークを分けて検証する。#236 の AC1・AC2・AC4 は部分確認、AC3 は未達。製品の AC124〜126 は静的照合と Native の合成テストで一部確認、AC127 は実機未達。AC126 の実際の通知本文・OS 失敗時の結果・実クリックは未確認。

公開用の資料は合成条件と匿名化した判定に限定する。原本、生ログ、画像、バイナリはローカル保全の対象で、公開用資料に含めない。製品コードと #195 は変更していない。
