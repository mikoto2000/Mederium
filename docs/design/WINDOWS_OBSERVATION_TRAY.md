# Windows のタスクトレイ常駐と観察状態（IMP-096）

2026-12-24。調査基点はリモート `main` と照合した `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5`。[Issue #220](https://github.com/mikoto2000/Mederium/issues/220) の本文とコメント全件（0件）を確認した。要求と検証条件は [R45](../product/REQUIREMENTS.md#r45)・[AC132〜136](../quality/ACCEPTANCE_CRITERIA.md#ac132-136) に記す。本書は設計時の記録を保持する。実装と現在の検証状況は [検証記録](../verification/observation-tray/RUN_RESULTS.md) を参照。

## 格納確認の省略（IMP-100）

Windows 通常版の同じ所有ウィンドウに `TaskDialogIndirect` で格納確認を表示する。チェックの初期値は未選択。OK で格納に成功した後、選択されていた場合に省略を保存する。キャンセル、×、Esc、Alt+F4 は同じ取消結果として扱う。ダイアログ生成失敗時は既存の OK・キャンセル確認に切り替える。

Native の `app_data_dir` 内の `tray-confirmation` に版と真偽値を保存する。省略を示す既知の版と値だけを認識する。フィールドやファイルが欠ける場合、形式違い、読取失敗時は確認を表示する。同じディレクトリ内の一時ファイルから置換してからメモリ上の値を更新する。省略の保存に失敗したら同じ窓を再表示して案内する。通常版 `main` には snapshot で真偽値を投影し、設定画面から引数のない専用 IPC で確認の再表示を保存する。世界や場をまたいで使うアプリ設定で、同じ窓を使う通常表示とコンパクト表示で共有する。[Issue #290](https://github.com/mikoto2000/Mederium/issues/290) ・ [Issue #280](https://github.com/mikoto2000/Mederium/issues/280) ・ [検証記録](../verification/issue-290/RUN_RESULTS.md)

## 現行の入口と変更範囲

| 場所 | 現行の契約 | 実装時の変更範囲 |
| --- | --- | --- |
| [通常・診断シェル](../../crates/mederium-desktop/src/application.rs) | `main` の `CloseRequested` が終了を抑止し、評価の停止と `request_shutdown`、Native Stop、idle 待ち、終了を実行する。同じ setup で WebView 安全設定、HWND の電源イベント、単一スケジューラを登録する。 | 終了シーケンスを一つの関数に寄せ、Windows 通常版の `CloseRequested` とトレイの配線を分ける。診断版は従来の閉じる動作を維持。 |
| [Native Driver](../../crates/mederium-desktop/src/resource_driver.rs)・[スケジューラ](../../crates/mederium-desktop/src/resource_driver/scheduler.rs) | `WorldRun`、`status()` の `lifecycle/run_intent/turn_timing/last_error`、停止事象の確定、表示とは独立したスケジューラ。 | トレイ専用の狭い読み取り投影と、古くなったトレイ Pause の拒否を追加。ターンの規則と dispatch を共有する。 |
| [公開投影](../../crates/mederium-desktop/src/resource_player.rs)・[ターン保存](../../crates/mederium-desktop/src/generation2/turns.rs) | 観察 UI の履歴は公開イベントの最新1000件。ターン番号は予約・参加者確定と同じ取引で `simulation_turns.number` に採番される。沈黙、処理中、失敗したターンにも番号が入り得る。 | トレイは有効な世界の行、最大採番済み番号、観察に影響する既存の復旧ガードだけを同じ短い読み取り取引から投影する。 |
| [通知アダプター](../../crates/mederium-desktop/src/application/stop_notification.rs)・[Tauri アダプター](../../ui/src/platform/resourceTauri.ts)・[通常 UI](../../ui/src/ResourceApp.tsx) | IMP-094 のクリックで既存窓の表示・復元・フォーカス後、`main` へペイロードなしのイベントを送り「観察」を開く。画面の snapshot ポーリングは非表示中に止まる。 | トレイと通知で「観察を開く」を共有。通知発火条件、IMP-091 の理由・復旧表示、WebView の権限境界を継承する。 |

Tauri は lock 済みの v2.12.7。Windows の通常シェルが Rust の `TrayIconBuilder` を使い、左シングルクリックでメニューを開かず、左ダブルクリックだけで復帰する。通常の Windows 向け app-shell で `tauri/tray-icon` を有効にする案を優先する。既存 lock に `tray-icon` 0.25.1 と `muda` 0.20.0 が載る。実装時に対象 feature で実際にリンクされる依存と MIT / Apache-2.0 等のライセンスを `cargo metadata` と配布向け依存一覧で照合する。Cargo の feature 和集合を前提に、通常シェルと共用する診断ビルドはコンパイル時にトレイアダプター・アイコンを除外する。メモリ検査版・実験 worker は各自の入口を維持する。[Tauri v2 のトレイ API](https://v2.tauri.app/learn/system-tray/)

## ウィンドウと終了

- トレイは一つの固定 ID を用いて起動時に一度作り、アイコン、メニュー、コールバックをアプリの寿命に結び付ける。最小化は OS の通常動作。トレイが使用可能なときの「閉じる」（Alt+F4 を含む）は、`prevent_close` の後に同じ窓を隠す。WebView・HWND・電源購読、既存の運転意図、時刻、予約、推論、設定とストレージ所有権を維持する。
- 格納前に「観察は続きます。終了するにはタスクトレイから『終了』を選んでください」と案内し、格納の取消を可能にする。確認の省略は IMP-100 の操作契約に従う。
- トレイの左ダブルクリック・「観察画面を開く」・IMP-094 の通知クリックは一つの復帰関数に集約する。OS メインスレッドで既存 `main` を表示・最小化解除・フォーカスし、対象指定イベントで観察ルートと snapshot 更新を要求する。世界なしは既存ルーターの箱庭への案内に従う。イベント名の一般化は送信・購読・テストを一緒に更新する。初期購読前のクリックを取りこぼさないよう、通常版シェルのメモリに最新の復帰要求の番号を保持し、既存 `snapshot` にその番号だけを載せる。イベントは snapshot を早く読み直すきっかけとし、画面は新しい番号に対して一度だけ遷移する。読取り競合時は次の snapshot で反映する。IPC のコマンドや権限は追加しない。画面移動で生じる未保存入力の扱いは既存の画面遷移と同じ。
- トレイの登録・初期メニュー・必須アクションの構築に失敗したら、部分的に作成したトレイを片付け、可視窓を維持する。この状態の「閉じる」は従来の安全終了を呼ぶ。格納失敗は窓を表示したまま案内する。格納中にトレイ経路の喪失を検知した場合も窓を復帰し、閉じるから終了できるようにする。Explorer 再起動後の復元は Windows の実証対象とする。成功を示す OS 登録の結果と、実際に使える復帰導線の両方を確認する。OS のフォーカス制限時は可視窓へのタスクバー導線を確保する。隠れた窓の再生成や再起動は導線に含めない。
- 「一時停止」は `ResourceControl::Pause` の既存の受付順序と graceful な処理を使う。進行中のターンを完了・精算でき、次の admission を閉じる。休眠中でも `run_intent` があれば操作可能とし、後の予算条件変更で動き出さないようにできる。可否は表示上の助けとし、Native で対象世界、観察の状態・世代、終了未開始を短い既存順序境界で再確認してから受付する。古いクリックは無効として表示を取り直す。同じ世界の停止と再開始を跨ぐクリックも試験する。既存 IPC の無条件 Pause/Stop の契約は継承する。
- 「終了」は実際に終了を要求する唯一の通常トレイ項目。閉じる代替導線と共用する終了シーケンスは `request_shutdown` の一回限りのフェンスで、元の評価停止・selected 評価停止、Native Stop、両者の idle 待ち、Tauri 終了を使う。Stop 受付から idle 待ちまでの順序と既存の5秒の idle 待ち上限を保持する。終了中は再操作・再入を抑止し、OS スレッドを通信待ちで塞がない。
- 保存エラーや idle 待ちの上限到達は精算成功を意味しない。手動終了のフェンスによる通知抑止と、確定済みの非手動停止事象の扱いを保つ。使用量不明は保留を残し、分かっている原始 usage と各口座の状態、未公開結果、元記憶を既存の起動時復旧へ引き継ぐ。同じ execution ID の再送や承認なしの新規予約を発生させない。OS のセッション終了・強制終了・電源断は既存の経路を維持する。

## 状態と表示

| Native の観測 | トレイの固定文言 | 一時停止 |
| --- | --- | --- |
| 世界行なし／世界あり・未採番 | 世界が未登録／現在の停止・準備状態。ターンは省略 | 不可（運転意図なし） |
| `Running`、次ターン待機 | 観察中・待機中。正常沈黙後もこの区分で、最新の採番済み番号を表示 | 可（運転意図あり） |
| `Running`、観察ターンの `Processing` | 観察中・処理中。ターン採番前は直近の番号を表示。採番前の予測はしない | 可（運転意図あり） |
| `Pausing` / `Stopping` | 一時停止の準備中／停止の準備中 | 不可 |
| `Paused` / `Stopped`、異常・復旧根拠なし | 一時停止中／停止中。起動復旧の `Paused` から手動操作を推定しない | 不可 |
| `Dormant` | 世界は休眠中。予算・利用実績は観察画面で確認 | 運転意図ありの場合に可 |
| 停止状態、型付き異常停止事象または `Error` | 観察が停止しました。原因が取得できる場合は IMP-091 と同じ区分を参照。原因不詳でも確定済みの非手動停止と手動操作を区別 | 不可 |
| 停止状態、既存の時計・精算・Unknown・記憶復旧ガード | 復旧の確認が必要。該当する詳細・操作は観察画面に委ねる | 不可 |
| 終了フェンス成立／一時的な取得失敗 | 終了中／観察状態を確認できません。取得失敗時に古い世界名・番号は表示しない | 不可 |

Native の停止事象は現在の停止と対応する場合に使う。IMP-094 の重複抑止用 `observation_stop` には過去の事象が残り得るため、現在の手動操作や世界切替と矛盾する表示を出さない。必要なら既存の停止確定区間でトレイ用の現在原因だけを更新する。権限・カード・研究用評価の `busy` は観察ターンの実行中を表さない。

トレイ投影は登録済み世界名、型付きの状態、取得できたターン番号と Pause 可否に絞る。復旧ガードは既存の観察向け判定から真偽だけ利用し、取得過程に承認・復旧・LLM を含めない。世界名と番号の組は同じ取引で取得する。現行の単一世界では R41 の削除時に `simulation_turns` も消去される。空の世界と次の世界を旧世界の履歴から推定しない。Native の短い状態読取と SQLite の間で世界や状態が変わる場合は、世界と実行世代の整合を表示直前に確認し、不一致の投影を破棄する。保留中の OS 更新は最新の1件へ集約する。

隠れた WebView と独立して、起動直後および Native 変更後に投影を更新する。初版は単一のシェルタスクによる最短2秒の小さな読み取りを推奨する。変更のあった OS 表示だけ反映し、前回読取完了後に次を待ち、遅延がスケジューラに波及しないようにする。時計の使用量観測、抽選、フル snapshot、資格情報の参照を伴わない。状態ロックと会計取引に OS 処理や新しい DB 待ちを持ち込まない。

ツールチップは世界表示名・固定の状態文言・採番済みターン（例「ターン 12」）。Windows の長さ制約を実機で確認し、状態・番号を優先して世界名を短縮する。制御文字・方向制御文字を除き、日本語と絵文字を途中で壊さない。アイコンは観察中の再生印、一時停止／停止の休止印、休眠の月、異常／復旧の警告輪郭など形の異なる小さな印を使う。Windows の明暗テーマと高 DPI で文字と形の両方を確認する。公開名以外の任意テキスト、資格情報、プロンプト、応答本文、非公開記憶、実行ID、精算額はトレイ・通知・イベントへ渡さない。

## 小サイズ専用アイコン（IMP-101）

Windows 通常版では、ウィンドウ左上に深緑の角丸地・アイボリーのガラスドームと双葉を設定する。ターゲットサイズは 16・20・24・32 px。起動時と `ScaleFactorChanged` で、同じ `main` ウィンドウに倍率に応じた資産を設定する。既存 WebView が載る Tauri Window の `set_icon` は、Tauri v2.12.7 と固定依存の tauri-runtime-wry 2.12.5 と Tao 0.37.3 を通じて `ICON_SMALL` に届く。非入力デスクトップの HWND で4寸法の `ICON_SMALL` と非表示・再表示後の保持を確認した。Explorer の実行中ボタンは隔離実機で確認し、必要なら同じ HWND の `ICON_BIG` を検討する。[WM_SETICON](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-seticon)

トレイの初回登録と状態変更は、共通のドームに再生・一時停止・三日月・警告を描いた32 px の資産を使う。復旧必要・異常停止・一時取得失敗の画像は警告形状を共有し、ツールチップの状態文言で区別する。倍率に応じた Explorer の縮小結果を確認する。投影、格納・復帰・終了、一時停止、通知の各操作は R45 と R43 の既存契約に従う。

`icons/icon.ico` と `icons/icon.png` は EXE・配布・ショートカット向けの既存イラスト資産として保持する。固定済みボタンはショートカットや AppUserModelID に紐づく起動用アイコンを使う場合がある。旧ピン、新規ピン、未固定を隔離プロファイルで比較し、分離できない条件では既存ピンのイラストを残す案を評価する。[Windows の固定ボタンのアイコン選択](https://learn.microsoft.com/en-us/windows/win32/properties/props-system-appusermodel-relaunchiconresource)

[原本と再生成手順](../../crates/mederium-desktop/icons/small/README.md)・[検証記録](../verification/windows-small-icons/RUN_RESULTS.md)

### 実行中ボタンの判定と `ICON_BIG` の候補

- Microsoft の公開契約では `WM_SETICON` の `ICON_SMALL` はタイトルバー用、`ICON_BIG` はウィンドウの大アイコン用で Alt+Tab にも使われる。`WM_GETICON` は各スロットの設定確認に使える。明示アイコンがない場合のクラスアイコン参照も記載されている。これらの資料から、未固定の実行中ボタンで現行 Explorer が選ぶ画像の順序は決まらない。Tao 0.37.3 には `ICON_BIG` を設定する `set_taskbar_icon` があるが、ロック済みの Tauri の `Window::set_icon` は Tao の `set_window_icon` に接続する。[WM_SETICON](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-seticon)・[WM_GETICON](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-geticon)
- 固定ピンは別に採点する。明示 AppUserModelID を条件とする `RelaunchIconResource` は、起動中かどうかに関わらず固定済みグループに使われる。ショートカットとの紐付けと EXE へのフォールバックも関係する。既存イラストを保つ方針に沿い、この候補では AppUserModelID、再起動用アイコン属性、ICO、PNG、ショートカットを保全する。[AppUserModelID](https://learn.microsoft.com/en-us/windows/win32/shell/appids)・[RelaunchIconResource](https://learn.microsoft.com/en-us/windows/win32/properties/props-system-appusermodel-relaunchiconresource)

未固定のボタンが小サイズ専用アイコンを表示すれば、現行の設定を採用する。既存イラストを表示したときは、同一の HWND を使い `ICON_BIG` だけを追加した比較候補を作る。実行中ボタンと Alt+Tab の表示を記録し、Alt+Tab にもドームが出る場合は適用範囲として判断する。大アイコン候補は既存の 32 px 図形で比較を始め、高 DPI での縮尺は別に評価する。Windows の大アイコンの基準は 100% が32 px、150% が48 px、200% が64 px。[About Icons](https://learn.microsoft.com/en-us/windows/win32/menurc/about-icons)

追加する場合は通常版 Windows の所有 UI スレッドで、既存の `main` HWND へ `WM_SETICON(ICON_BIG)` を送る小さなアダプターを候補にする。先に所有コンテキストの破棄経路を登録し、新しい `HICON` を作成してから設定する。設定中はハンドルを保持し、置換後は追跡中の旧所有ハンドルだけを解放する。`WM_SETICON` が返す値は以前のハンドルで、0 はスロットが空だったことも表す。共有・借用のハンドルを解放対象から除く。終了時は `WM_NCDESTROY` で自分の設定を解除し、元の処理へメッセージを転送するまで所有ハンドルを保持してから解放する。既存の電源通知サブクラスと共存する固有 ID を使う。[WM_SETICON](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-seticon)・[DestroyIcon](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-destroyicon)・[SetWindowSubclass](https://learn.microsoft.com/en-us/windows/win32/api/commctrl/nf-commctrl-setwindowsubclass)

非入力デスクトップの所有 HWND で、`WM_GETICON` の両スロット、寸法、同じ HWND での非表示・再表示、置換失敗時の既存アイコン保持、置換と終了時の所有ハンドルの解放回数を確認する。置換・終了の繰り返しでハンドルの取り残しを確認し、共有ハンドルを解放していないことも検査する。合成ケースの結果は HWND と寿命の証拠として記録し、Explorer で選ばれた画像は隔離ゲスト上の目視と撮影で判定する。

## Windows 隔離 Fake の証拠計画

専用デスクトップ試験の入口から、通常版と同じ Tauri トレイ・イベント・終了経路と本物の ResourceDriver / SQLite を組み立てる。既存の `run_background_using` / Fake バックエンドと [IMP-094 の Windows スモーク](../verification/observation-stop-notification/RUN_RESULTS.md) を再利用する。通信を模したゲート付き Fake、単調時刻と乱数、架空の世界で操作順を固定する。通知は送信結果を制御できる Fake と、専用 AppUserModelID の実機テストで確認する。

一時の空ディレクトリを作り、DB・lock・WebView データ・ログをそこに束ねる。トレイの実 OS UI は固有試験 ID、アプリタイトル、テストプロセスを指定して操作する。実配送は到達不能なテスト境界またはカウンター付き拒否トランスポートに制限し、OS キーストア操作を持たせない。通常 Release の既定保存先を開く形で試験しない。試験終了後に自身のプロセス、通知登録、試験用一時データを確認して片付ける。並行する観察、他 worktree、利用者の DB・キーには接触しない。Explorer の再起動注入は専用 Windows セッションに限定する。

| 条件 | 手順と判定 |
| --- | --- |
| AC132 | Windows の最小化、×、初回取消と案内、左ダブルクリックと右クリックの復帰、一時停止、終了を実操作する。同じ HWND・WebView・トレイ・PID を確認する。可視・最小化・格納の Fake run で同じ時計を進め、同じ開始／完了列、沈黙・発話と既存間隔、追加生成なしを比較する。 |
| AC133 | 表の全行を決定的な Fake で検査する。採番前の処理、沈黙、失敗または未完了の採番、起動復旧、評価だけが busy、休眠中の意図取消、同名の世界作り直し、読取中の切替を含める。画面の state/理由と照合し、旧世界の名前や番号が戻らないことを確認する。Windows で明暗・DPI・日本語・長い名前を目視する。 |
| AC134 | Fake の通信を送信前、送信済み・usage 不明、usage 既知・精算待ちの各ゲートで止める。格納／復帰／Pause／終了を重ね、次回 admission、execution ID・予約・原始 usage・口座別精算・公開／記憶を対照と比較する。idle 上限と保存失敗を注入して隔離DBを再度開き、保留と停止・明示復旧を確認する。トレイ初期化の各段階・格納失敗・観察移動前のイベント・反復・復帰経路喪失を試し、正常終了できる窓を確保する。 |
| AC135 | Native 停止と手動受付の両順、格納中の予算休眠と確定済み異常、通知抑止・拒否・クリック失敗、遅延クリックと世界切替を検査する。既存の IMP-094 の該当事象1件だけを確認する。送信内容とイベントに秘密の検査用マーカーや本文が出ず、クリックと再起動後の実行数が増えないことを確認する。Windows のバナー実クリックと通知センター制約は別に記録する。 |
| AC136 | Rust の workspace、Native IPC と scheduler/notification/recovery、通常 UI 単体と Chromium/E2E、通常フロントエンドおよび Windows 通常 Debug/Release ビルドを確認する。診断・記憶検査・実験版の境界、依存・ライセンス・CSP／権限、`python scripts/check_product.py`・`python scripts/test_tauri_startup.py`・`python scripts/check_docs.py`・バックログ検査を確認する。明示的に対象の隔離試験だけを実行し、実API用の ignored テストは含めない。 |

実装の順序は、狭い Native 投影と決定的な Fake、シェルの閉じる／終了／復帰、通知・Windows 隔離実機、独立レビュー。各段階で失敗するテスト、修正、小さいコミットを残す。対象 SHA ごとの結果と実機／Fake の区別、未確認事項を検証記録へ記す。

## 依存と判断事項

- IMP-091 と IMP-094 は main で利用できる。Windows 通知センターに移った通知のクリックは既存プラグインから伝わらない場合があり、正式配布 ID・バナー実クリックの既知確認分は [#195](https://github.com/mikoto2000/Mederium/issues/195) を参照する。今回の推奨は OS が伝えたクリックとトレイ代替導線を保証する範囲。通知センターからの直接復帰も要件となる場合は、IMP-094 の Windows 通知方式の拡張として別判断を要する。[未決事項](../product/OPEN_ISSUES.md#imp-096-windows-toast)
- ターンの定義は最新の採番済みターン番号を推奨する。正常完了数の表示は文言や集計の別契約になるため、完了数を求める場合に判断する。案内頻度、アイコン形状、2秒更新は実装時に Windows で検証する初版の提案。
- Windows のトレイ登録・復帰、Explorer 再初期化、通知連係、保存のフォールバック、上限到達後の復旧はこの設計作業では実行していない。対象固定 SHA の検証または独立レビューで既存契約の穴が見つかった場合は、その事例と必要な範囲を記録して実装判断へ戻す。配布と実LLMは別承認。

## 設計時の確認

`check_docs.py`、バックログ検査の回帰12件と `check_product.py` が成功した。静的な自己レビューでは、OS 効果を Native のロック・会計取引の外に置くこと、トレイへの投影を公開名と固定項目に絞ること、観察は既存の安全終了・復旧経路を通すことを確認した。製品コードの独立レビューと AC132〜136 の動作確認は未実施。
