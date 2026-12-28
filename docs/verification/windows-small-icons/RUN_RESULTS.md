# Windows の小サイズアイコン検証（IMP-101 / Issue #284）

2026-12-28 JST。GitHub `main` とローカル `origin/main` を照合した基点は `eaeccbc26b333a17b0cc6ee5e0cb2a405bed4cc8`。初回の軽量検証対象は資産 `1b83a82` と Windows 接続 `1e6b12a`。通常版の既存 `main` ウィンドウとトレイが対象。[Issue #284](https://github.com/mikoto2000/Mederium/issues/284)・[IMP-101](../../product/IMPROVEMENT_BACKLOG.md#imp-101)

## 受け入れ条件ごとの結果

| Issue の条件 | 今回の確認 | 残り |
| --- | --- | --- |
| 1. モチーフ、実寸・拡大 | 16・20・24・32 px の原寸ピクセルと3倍拡大を比較。16 px からドームと双葉の輪郭、再生・一時停止・三日月・警告を目視で識別。警告の内側の抜き幅と台座との間隔を調整した。 | トレイの32 px 資産を Explorer が縮小したときの見え方。 |
| 2. 明暗・表示倍率・識別性 | 明色・暗色・グレースケールの合成背景で比較。全サイズでトレイの4形状が同じ前景色でも異なることを画素マスクで確認した。 | Windows の明暗テーマ、100/125/150/200%、代表的な色覚シミュレーション、混在 DPI 往復、他アプリとの並び。 |
| 3. 専用表示と既存資産 | 同一 HWND の `ICON_SMALL` を4サイズで確認。通常版 Debug／Release の PE アイコングループ `32512` は、既存 ICO の6画像とバイト単位で一致した。独立した PNG と PE 設定も基点と一致した。 | 実 Explorer のタイトルバー、タスクバー、トレイ、ショートカット、スタート、固定ピン／キャッシュ。正式インストーラーは現行 `bundle.active=false` のため配布検証で確認する。 |
| 4. 状態・操作の回帰 | 最新基点で関連 Rust 回帰35件、非入力デスクトップ2件、履歴・設定の合成4件が成功。状態表示、格納確認、終了競合、通常／コンパクトと停止通知の復帰、しおりと履歴位置を結合確認した。 | 実トレイを使った格納・復帰・終了と喪失、バナー・実クリック。 |
| 5. 原本と記録 | 図形原本、生成・照合手順、実寸比較シート、PE・Native 検証手順、設計、台帳と本記録を追加・更新した。 | 実機、独立レビュー、PR・統合後の証拠追記。 |

[原本と比較シート](../../../crates/mederium-desktop/icons/small/README.md)・[Windows の接続設計](../../design/WINDOWS_OBSERVATION_TRAY.md#小サイズ専用アイコンimp-101)

## 軽量検証

| 確認 | 結果 |
| --- | --- |
| `python -B crates/mederium-desktop/icons/small/test_generate.py` | 原本と生成物を追加する前は、存在しない資産と描画モジュールで失敗。追加後は2件成功。RGBA8 のサイズ・透明な四隅・端の余白、16/20/24/32 px の同色内側マスクを検証。 |
| `python -B crates/mederium-desktop/icons/small/generate.py --check` | RGBA 8件と比較用 PNG 1件がバイト単位で一致。CPython 3.12.10 / zlib 1.3.1。 |
| `rustfmt --check --edition 2021 --config skip_children=true` | 接続を変更した Rust 3ファイルで成功。 |
| `python -B scripts/check_product.py` | 成功。crate 境界、通常 UI のサービス経由、IPC、CSP、シェルの静的検査。 |
| `python -B scripts/test_tauri_startup.py TauriStartupTests.test_cli_configuration_enables_binary_without_user_features TauriStartupTests.test_application_icon_includes_windows_display_sizes` | コンパイルを伴わない2件が成功。 |
| `python -B scripts/check_docs.py`、`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` | 成功。Markdown 425件とリンク・要件・台帳の整合を確認し、台帳検査器の回帰12件が成功。 |

Git にある基点の内容と作業側のバイト列を SHA-256 で照合した。設定のテキストは Windows チェックアウトの改行のみ LF にそろえ、`build.rs`・`tauri.conf.json`・`Cargo.toml` の一致を確認した。

| 既存イラスト資産 | 基点・候補で一致した SHA-256 |
| --- | --- |
| `icons/icon.ico` | `45bc2d89f87b09a2b39c6d4630a942c5ba5aa2373407f8e5830ef3f2861bbfeb` |
| `icons/icon.png` | `347ba3d5c8115223a6e5cb1be79ed39df5d64ab084dcff0b7f5fc1132b34d0ad` |

差分の自己レビューでは、OS に渡す追加データを埋め込み RGBA8 に限定していること、ウィンドウ設定が通常版に限定されていること、およびトレイ投影・IPC・権限・会計／復旧の接続を既存コードが受け持つことを確認した。生成は Python 標準ライブラリを使い、Cargo／npm の依存やランタイム機能の追加は0件。図形と画像のライセンスは MIT。初回は実行環境調整を待つ区切りとして、Rust のコンパイル、Native 試験、アプリ起動、OS 操作は保留した。実 LLM、有料 API、利用者 DB・資格情報・ピン・キャッシュへのアクセスは0件。[LICENSE](../../../LICENSE)

## main `05c1fb4` 取り込み後の Windows 検証

追加試験は `cd1328d729eb2d8143b00485e0e09540ec1e7284` 以降を取り込んで実施した。最終候補の基点は GitHub と照合した `05c1fb4c06f43fece9486963d51a100e5f35d6a2`、文書追補前の試験対象は `7dccbf5`。Windows x64 ビルド 26300、Rust 1.99.1。通常版を起動せず、PE・実行ファイルへの設定経路と、非入力デスクトップ上の試験ウィンドウを使って確認した。

| 範囲 | 結果 |
| --- | --- |
| AC132・同じ所有 HWND | 非入力デスクトップの Tauri Window で `WM_GETICON(ICON_SMALL)` を読み、倍率入力 1.0/1.25/1.5/2.0 に対し実 HICON の寸法が 16/20/24/32 px になることを確認した。ウィンドウを非表示にして再表示した後も、HWND と HICON が同一だった。Windows 自身が送る混在 DPI イベントとトレイによる復帰は実機確認に残る。 |
| AC133・投影と図形 | 実寸比較と前景マスクを再照合。Native 単体で再生・一時停止・三日月・警告の4形状、状態・ターン番号とツールチップの境界を確認。Windows の通知領域・オーバーフローでの表示は未確認。 |
| AC134・停止／復旧 | Fake 回帰で古い Pause の拒否、休眠時の意図取消、終了待ち、Unknown の復旧表示を確認。別の隔離 SQLite 4件で、起動時チェックポイント、再起動時の復旧・明示開始、既知未精算の保持と execution 単位の計上を確認した。実トレイ喪失や格納中に同じ処理を重ねるスモークは保留。 |
| AC135・R43／AC124〜127 | Fake 停止通知、手動制御による抑止、遅延との競合、通知失敗と再通知抑止の既存試験が成功。通知プラグインによる OS バナーと通知クリックは実機確認として残し、既存スモークの既定の除外を維持。 |
| AC136・構成と情報境界 | 対象 Rust 回帰 29件、IPC と起動／会計復旧 9件、非入力デスクトップ 1件、UI 単体 68件が成功。通常 UI と Windows Debug／Release ビルド、起動構成・Release 保存先 3件、生成物 9件、製品・文書・台帳・Rust 書式検査も成功。 |

非入力デスクトップで WebView2 の作成を試みた初回は `0x80070057` で失敗した。試験用プロファイルは削除し、WebView2 を使わない Tauri Window で再検証した。通常版のアイコン設定は同じ Tauri Window に対して行う。試験専用 EXE では製品用 PE リソースを読み込めないため、試験は基準画像を設定してから小アイコンに切り替える。Native 測定では `ICON_BIG` の明示設定は適用前後ともなかった。Explorer の画像選択を確認した後に `ICON_BIG` の要否を判断する。[WM_GETICON](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-geticon)

`small-icon-window-proof` は明示起動する Native 検証専用 feature。既存の Tauri と windows-sys の機能だけを利用し、通常ビルドの feature と依存ロックを維持した。試験窓は専用デスクトップ内でのみ作成・表示し、入力デスクトップを切り替えない。所有シェル用の既存トレイ試験と実通知の試験は実行せず、Explorer、利用者の GUI・ピン・キャッシュを操作していない。実 LLM、利用者の DB・資格情報へのアクセスは0件。

### 通常版 Debug／Release の PE

専用 worktree の `npm run build` と通常版 `app-shell,custom-protocol` の Debug／Release ビルドを完了した。EXE はコードを実行せずに Windows のリソースとして読み取った。PE の `RT_GROUP_ICON` 32512 と対応する `RT_ICON` から 16・24・32・48・64・256 px の全画像を取得し、基点と同じ `icons/icon.ico` に収録された PNG 6件とサイズ・画像バイトを照合した。リソースコンパイラが PNG の色平面欄を 0 から 1 に正規化するため、照合器はこのメタデータ差だけを吸収する。ICO の一時コピーの画像を1バイト変更した試験では不一致を検出した。独立した512 px の `icons/icon.png` は基点とファイル自体を照合した。[LoadLibraryExW](https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-loadlibraryexw)

| 成果物 | SHA-256 | PE グループ 32512 |
| --- | --- | --- |
| `target/debug/mederium.exe` | `6bd6e1bdbb4ef500791c2ee268d019c35c16a6ee5593608f59261c9563933f29` | 6件一致 |
| `target/release/mederium.exe` | `bf05558248663a81f7e931a76d55cd8ee034de33ea7613954acf6ff20a4fbc5b` | 6件一致 |

### 再実行

```powershell
npm run build
cargo build --offline --locked -p mederium-desktop --bin mederium --features app-shell,custom-protocol
cargo build --offline --locked --release -p mederium-desktop --bin mederium --features app-shell,custom-protocol
python -B verification/issue-284/check_pe_icons.py crates/mederium-desktop/icons/icon.ico target/debug/mederium.exe target/release/mederium.exe
cargo test --offline --locked -p mederium-desktop --lib --features small-icon-window-proof,custom-protocol,tauri/test --no-run
```

最後のコマンドが出力する `mederium_desktop-*.exe` に対して `python -B verification/issue-284/run_private_desktop.py <試験EXE>` を実行する。製品 EXE を渡した場合は起動前に拒否する。ログは専用 worktree の `.workflow-state/issue-284/` に保存した。隔離ウィンドウは `native-window.log`、対象 Rust 回帰は `native-related-final.log` と `native-registry-recovery-final.log`、最終ビルドと照合は `windows-build-debug-final.log`、`windows-build-release-final.log`、`windows-pe-final.log` を参照。

## 独立レビュー対応

ランナーは `--ignored --exact --list` で対象名を1件確認してから一時プロファイルを作る。実行後も終了コードに加え、通過1件・失敗0件・除外0件の集計を必須にした。修正前は実際の試験 EXE が存在しない名前に対して `0 passed` と終了コード0を返した。修正後の Python 回帰3件は、存在しない名前の拒否、列挙後の0件拒否、指定1件の通過を確認した。ビルド済みの同じ Native 試験 EXE でも、正しい名前は1件通過し、存在しない名前はプロファイル作成前に終了コード1となった。ログは `.workflow-state/issue-284/native-window-review.log` と `native-window-missing-review.log`。

ランナーの変更は既存の `05c1fb4` ベースの成果物を再利用して検証した。調査時点の GitHub `main` は `bf9f078`（#295）。#280／#290 の統合を待って基点を更新し、通常・コンパクトの往復とトレイ／通知の復帰、確認 OK・取消・省略の永続化と再有効化を回帰する。実行中タスクバーの表示判定と `ICON_BIG` の採否も保留。[Windows API と所有権の検証案](../../design/WINDOWS_OBSERVATION_TRAY.md#実行中ボタンの判定と-icon_big-の候補)

### 手動確認用の隔離候補

着手用には、上記 SHA-256 の通常版 Release EXE を読み取り元として使える。新規ビルドは #280／#290 統合後の候補、または `ICON_BIG` 比較候補が必要になった段階で行う。Windows の使い捨て VM へ対象 EXE だけをコピーし、同じ Windows ビルドで、Explorer が動くゲストの新規ユーザーを使う。ネットワークとホストの共有プロファイル・資格情報を外した状態で、接続先や API キーを登録せず、世界を作らずに表示確認を行う。実アプリと同じ PE・Tauri ウィンドウを確認でき、ゲストの初期状態に戻せる。

1. ゲストの未固定状態で EXE を起動し、ウィンドウ左上・タスクバー実行中ボタン・トレイ・Alt+Tab を同一の倍率で個別に撮影する。ウィンドウを閉じたときは「タスクトレイに格納」の案内に従い、試験プロセスの終了はトレイから行う。OS ビルド、DPI、明暗、起動経路と EXE の SHA-256 を記録する。
2. 未固定の実行中ボタンが既存イラストを選ぶ場合は、同じゲスト設定と倍率で `ICON_BIG` 追加候補と比較する。固定済みの条件は別のゲスト状態で旧版からの固定、新規固定を用意し、起動前・実行中・終了後をそれぞれ採点する。
3. この手動検証に進むまでは、既存成果物の配置と照合結果を記録に残す。ゲスト環境と目視結果の用意が必要であり、この対応でホストの Explorer、利用者ピン、キャッシュ、データにはアクセスしていない。

## #280／#276／#290 統合後の検証

GitHub とローカルで一致した `main` の `2ad7a18f1dff95901764756b13de9c1a92a7df21` を取り込んだ。ローカルの統合コミットは `c5e200e`、検証対象の試験コードは `bf5a2a4`。トレイの import では小アイコンの画像選択と新しい格納確認・復帰の接続を保持した。台帳と要件追跡には IMP-100、IMP-101、IMP-102 をそれぞれ残した。[#280](https://github.com/mikoto2000/Mederium/pull/296)・[#276](https://github.com/mikoto2000/Mederium/pull/297)・[#290](https://github.com/mikoto2000/Mederium/pull/298)

| 対象 | 結果 |
| --- | --- |
| 小アイコンと既存資産 | 生成物9件の照合と図形・透過・状態の2件が成功。非入力デスクトップで同じ HWND の `ICON_SMALL` が16・20・24・32 pxになることと、再表示後の保持を1件で確認した。通常版 Windows x64 Debug／Release のビルドが成功し、両方の PE グループ `32512` の既存 ICO 6画像がバイト一致した。既存 ICO／PNG、Tauri の配布設定とビルドスクリプトは統合基点と一致した。 |
| #280／#290 の結合 | 既存の専用デスクトップ試験を1回使い、通常・コンパクト往復、通常／コンパクトへのトレイ復帰、停止通知の復帰ハンドラーで通常へ戻るときに、元の HWND と設定済み `ICON_SMALL` を保持した。確認中の連打・取消・終了競合、未チェック OK、保存失敗、格納成功時の保存、再表示、トレイ喪失時の終了導線を同じ試行で確認した。通知操作は同じ復帰ハンドラーを呼ぶ合成入力。 |
| Native とランナー | 状態投影、トレイ確認の保存と再読込、Fake 停止通知、通常 IPC など35件成功。実 OS 通知試験1件は既定の除外。ランナーの単体3件が成功し、統合後の EXE でも存在しない名前は0件の正常終了を合格とせず拒否した。 |
| #276 と UI | ヘッドレス Edge の対象4件が成功。しおりで開いた同じ記録と検索で開いた履歴位置がコンパクト往復で保持され、確認の再有効化と保存失敗後の再試行を確認した。UI 単体76件、通常 UI ビルド、書式、製品・文書・台帳、起動構成と Release 保存先の3件も成功。 |

`ICON_SMALL` の所有ハンドルは Tao の `WindowState` に保持され、設定メッセージが戻った後に所有状態を置き換える。#284 はその API を使い、今回の隔離試験では通常・コンパクト・復帰の間で実ハンドルを照合した。独自の `ICON_BIG` 設定や所有ハンドルは導入していない。実 Explorer が選ぶアイコンとその場合の `ICON_BIG` の要否はゲストの結果に基づいて判断する。

| 通常版成果物 | SHA-256 |
| --- | --- |
| Debug | `822711fda8facdf2bb313469075fa4328e11b56dac83928528808c241aa697f6` |
| Release | `a9136e0b6857f3e8e8a258fa29e86642b9c19536b6313b4ca09bb8d9797e8184` |

ログは専用 worktree の `.workflow-state/issue-284/after-298/` に保存した。Windows の照合は `windows-pe.log`、所有ウィンドウの結合は `native-combined.log`、各サイズは `native-window.log`、Native 回帰は `native-related.log`、合成履歴・設定は `playwright-related.log`。

### 承認待ちの Windows Sandbox 確認

ホストの `Containers-DisposableClientVM` が有効（`Win32_OptionalFeature.InstallState=1`）であることを読み取り確認した。専用 worktree の `.workflow-state/issue-284/after-298/explorer/Mederium-284-Explorer.wsb` を準備した。自動起動コマンドがなく、ネットワーク、クリップボード、音声・映像入力とプリンターを無効にしている。唯一の共有は `explorer/input` の読取専用マップで、照合済み Release EXE と SHA-256 のみを `C:\Mederium-284` に渡す。Windows Sandbox とゲストアプリは未起動。[Windows Sandbox の構成](https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-configure-using-wsb-file)

1. 進行役の承認後に上記 `.wsb` を開き、ゲストに Explorer と WebView2 Runtime が利用できることを確認する。不足時はゲストだけに導入できる公式オフライン Runtime を検討する。ゲスト側で `C:\Mederium-284\mederium.exe` のハッシュを照合し、ゲストのローカル作業フォルダーへコピーしてから、ゲストの Explorer で起動する。Release が通常使う保存先はゲストの新規プロファイルに解決される。ホストのプロファイルや DB・資格情報をマップせず、ゲストで世界や接続先を登録しない。[WebView2 オフライン配布](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution#offline-deployment)
2. **未固定・実行中**の段階で、タイトルバー、タスクバー、トレイ、Alt+Tab を同じ倍率で撮影し、タスクバーがドーム／双葉と既存イラストのどちらを採るかを先に判定する。既存イラストなら同一ゲスト条件で `ICON_BIG` 追加候補との比較へ進む。次にゲスト内でのみ固定し、トレイメニューから終了して **固定・終了後** を記録する。固定ボタンから再度起動して **固定・実行中** を記録する。ゲストの EXE やデスクトップ・スタートのショートカットで既存イラストが選ばれるかを別に記録する。旧版からの固定ピンは旧版 EXE がある別のゲスト状態で確認する。
3. ゲストの Windows ビルド、DPI、明暗、起動経路、EXE ハッシュを画像に添える。混在 DPI を再現できるゲストが必要なら別途選定する。正式インストーラーでのショートカット・配布用アイコンと正式な配布 AppUserModelID を使う OS バナー実クリックは、配布検証と [#195](https://github.com/mikoto2000/Mederium/issues/195) に残す。実ホストの Explorer、アプリ、ピン、DB、LLM は操作していない。

## 次の隔離検証

1. 隔離 Windows プロファイルで、明暗と100/125/150/200%を切り替え、混在 DPI で窓を往復移動する。所有 HWND の `WM_GETICON` を画面表示と照らし合わせ、実際に表示されたタイトルバー、タスクバー、トレイの通常域・オーバーフローは個別に撮影する。
2. 旧版で固定済み・候補を新規固定・未固定の各状態で、起動中／終了後、コールド起動／再起動、EXE／デスクトップ／スタートのショートカット経由を比較する。未固定の実行ボタンに反映されなければ同じ HWND の `ICON_BIG` 設定の必要性を評価する。固定中にショートカット由来の画像が優先された場合は、該当条件を記録し、固定ピンで既存イラストを維持する案を提示する。
3. `tray_contracts` と所有ウィンドウの `windows_owned_tray_smoke` を、既存の Fake と隔離ストアで実行する。観察中・停止・休眠・復旧必要・異常停止の画像と文言を確認し、格納中の進行、同じ窓への復帰、Pause、明示終了、トレイ喪失、Unknown／既知未精算の保持、再起動後の再送0件を照合する。所有 HWND への注入、Explorer での手動操作、通知履歴、実バナーと OS が渡すクリックを区別して記録する。[#220 の手順](../observation-tray/RUN_RESULTS.md)・[停止通知の手順](../observation-stop-notification/RUN_RESULTS.md)
4. 合成済みの通常／コンパクト、閉じる確認設定、停止通知による復帰を、実 Explorer と WebView2 を持つゲストで確認する。OS バナーからの操作と正式配布 ID の検証は [#195](https://github.com/mikoto2000/Mederium/issues/195) に残す。
