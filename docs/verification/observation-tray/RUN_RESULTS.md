# Windows 観察トレイの実装検証

2026-12-24。R45・AC132〜136・IMP-096。[Issue #220](https://github.com/mikoto2000/Mederium/issues/220) と [設計](../../design/WINDOWS_OBSERVATION_TRAY.md)。起点のリモート main は `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5`。設計原本 `061ea6da5e4e7d9ed9f4f703a7f1dc42daeadf8b` を `2fabba2c79df2692769ce13293c99bc5119ff035` として取り込んだ。Windows の検証候補は、着手後に進んだ main `6369824d93156600164c077032c711d660f8d9ea` へリベースした。通常版のアイコン更新を含むベースと合わせて検証した。

## 実装と境界

- Windows 通常版は初回格納時に所有窓の確認ダイアログを出す。閉じる操作を安全終了の入口より前で分岐させ、同じ窓を保持する。明示終了とトレイが使えない場合の閉じる操作は、一回限りの Native 終了フェンス、評価停止、Native Stop、既存の idle 待ちを使う。
- トレイと停止通知の復帰は同じ既存窓に対し、既存のペイロードなしイベントを発行する。通常 snapshot にはメモリ上の復帰要求番号だけを追加し、購読開始や画面更新との競合にも対応する。
- 公開世界名と最新採番を同じ SQLite 読み取りで取得する。状態を Native の表示用投影へ絞り、表示用の Pause 権限をメニューを開いた時点の実行世代に結びつける。前回の更新完了から最短 2 秒で更新する。復旧の判断・通信・精算の操作は既存画面と Native 経路に残す。
- Tauri のトレイハンドル生成後に Windows 側の登録を検査する。登録喪失を検知すると同じ窓を表示し、タイトルに閉じる操作で終了できることを案内する。ツールチップは 127 UTF-16 単位を上限とし、状態と採番を優先する。動作中・休止・休眠・警告を図形で区別する。

## 結果

| 条件 | 検証と現在の結果 |
| --- | --- |
| AC132 | Windows 11 Pro で成功。同じ HWND とトレイ、最小化、初回取消、格納中の Fake ターン、復帰・一時停止・終了を確認した。時計を進める前の追加ターンは0件。ウィンドウ可視・最小化・格納をまたぐ Fake 3件の結果は沈黙・発話・沈黙だった。左ダブルクリックとメニューは所有 HWND への合成メッセージで操作した。 |
| AC133 | SQLite の採番、停止・休眠・処理中・復旧、同名の世界切替、Unicode の固定長ツールチップを対象にした。Native トレイ6件と、図形・ツールチップ2件が成功した。明暗・高 DPI の目視は未実施。 |
| AC134 | 古い Pause の拒否、処理中の graceful Pause、終了フェンスが成功した。Windows では所有トレイを除去して喪失を注入し、観察を続けたまま同じ窓を表示し、タイトルの案内から閉じて SQLite の Stopped を確認した。通常操作と喪失の両方で試験ルートを削除した。登録確認の失敗を隔離試験で注入し、可視窓で観察を開始でき、閉じる操作で Stopped が保存され、試験ルートが削除されることを確認した。Explorer の再起動、登録確認以外の初期化段階と格納失敗の個別注入、送信段階をすべて組み合わせた実機検証は未実施。 |
| AC135 | 既存のペイロードなし通知クリックを共用。画面復帰要求をイベントなしでも取得し、重複処理しないケースは Chromium の広幅・狭幅と Playwright で成功した。Native 停止通知13件も成功した。OS バナーの実クリックと通知センターは未確認。 |
| AC136 | UI 単体57件、Playwright 32件、通常／メモリ検査 UI build、Prettier、製品検査、Tauri 起動構成3件、文書374ファイルと台帳12件が成功した。Windows シェルのライブラリ回帰340件が成功し、既定の29件を除外した。通常 Rust workspace は581件成功、既定の28件を除外した。最終コードの Windows Debug／Release ビルド、両 PE のアイコンリソース検査、起動構成4件が成功した。診断・メモリ検査・実験 worker のビルドチェックも成功した。 |

実装前の Native テストは着手時点のソースにテストだけを追加して実行した。手続きは `cargo test --offline --locked -p mederium-desktop --lib tray_contracts`。`tray_projection` と `pause_from_tray` が未実装のため失敗した。Chromium の `recovery` ケースは復帰要求を届けるイベントがないと失敗し、更新後は広幅と狭幅で成功した。固定の仮想時間で走る旧レイアウトランナーは `reasoning` で結果が欠落し、同じコマンドで実装前にも再現した。

通常 Rust の初回は Windows で `0xc0000409` により異常終了した。既存検証と同じ `RUST_MIN_STACK=16777216` と `--test-threads=2` で再実行した。既存の記憶通知4件で新しい SQLite 条件の引数順の問題を検出し、番号付き引数へ修正した。4件とも再実行で成功した。

Windows スモークの初回は操作と停止保存の後、WebView2 の保持ファイルを同一プロセス内で削除できなかった。子プロセス終了後の削除に変更した。喪失時の案内はモーダルを待たず、閉じる操作を継続できる窓タイトルにした。試験 exe の既定アイコン取得警告が出たため、スモーク窓には試験用アイコンを設定した。 初期登録確認の失敗は、試験用のエラー注入前に可視フォールバックの期待値で失敗し、注入後は通常と共通のエラー経路で表示、観察開始と安全終了を確認した。

## Windows スモークの実行範囲

次のコマンドは通常と同じトレイ配線と既存窓を使う。固有 App ID と一時ルートに SQLite／WebView／アプリデータを束ね、専用の時計と Fake で実行する。Windows メッセージの送信先は試験プロセス自身のトレイ HWND と所有ダイアログに限定する。

```powershell
npm run build
$env:RUST_MIN_STACK = '16777216'
cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tray::windows_test::windows_owned_tray_smoke -- --ignored --exact --nocapture --test-threads=1
$env:MEDERIUM_IMP096_TRAY_LOSS = "1"
cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tray::windows_test::windows_owned_tray_smoke -- --ignored --exact --nocapture --test-threads=1
Remove-Item Env:MEDERIUM_IMP096_TRAY_LOSS
$env:MEDERIUM_IMP096_TRAY_STARTUP_FAILURE = "1"
cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tray::windows_test::windows_owned_tray_smoke -- --ignored --exact --nocapture --test-threads=1
Remove-Item Env:MEDERIUM_IMP096_TRAY_STARTUP_FAILURE
```

## 実行コマンドと証跡

Windows 11 Pro 10.0.26300、Rust 1.99.1、Node.js 24.22.1。製品コードの検証候補は `c250605716a19d782f6c3d4d5ead5bebed3c9a49`、tree は `d826b8cb41765fc9fc61d308e629484b8d5e744f`。

| コマンド | 結果 |
| --- | --- |
| `cargo test --offline --locked --workspace -- --test-threads=2` | 581成功、既定の ignored 28件。子プロセス出力を合計から除外。 |
| `cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test --no-run` のテスト exe を `--test-threads=2` で実行 | 340成功、既定の ignored 29件。フォールバック修正後に再実行した。 |
| `npm test`、`npm run build`、`npm run build:memory-dev`、`npm run format:check` | 成功。 |
| `cargo build --offline --locked -p mederium-desktop --features app-shell,custom-protocol --bin mederium` と同じコマンドに `--release` を追加した構成 | 成功。両 PE に Tauri のアイコン ID 32512 と 16・24・32・48・64・256 のサイズを確認した。 |
| `npm run test:resources-e2e -- --workers=1` と `MEDERIUM_PLAYWRIGHT_CHANNEL=chrome` | 32成功。 |
| `cargo check --offline --locked -p mederium-desktop --features diagnostic-dev,custom-protocol --bin mederium-diagnostic-dev` | 成功。 |
| `cargo check --offline --locked -p mederium-desktop --features memory-dev,custom-protocol --bin mederium-memory-dev` | 成功。 |
| `cargo check --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev` | 成功。 |
| `python scripts/check_product.py`、`python scripts/check_docs.py`、`python scripts/test_backlog_contract.py` | 製品境界、374ファイル、台帳12件が成功。 |
| `PYTHONUTF8=1` で `python scripts/test_tauri_startup.py` | 4件成功。Windows の既定 CP932 で発生した Cargo 出力の読み込み失敗を UTF-8 指定で解消した。 |

対象の実機ログ、テスト出力、Cargo の依存ツリー、差分パッチと SHA-256 の一覧をレビュー資料に保存した。Windows の runtime graph は通常版と診断の共有依存で tray-icon を解決し、メモリ検査版と実験 worker では解決しない。診断の専用アダプター除外は Rust の条件付きコンパイルで制御する。

## main の後続統合と #212 との結合

庭画面の変更が入った main `4fb07e77c4459e08364f6ff5933b4874c65090a1` を専用ブランチに取り込んだ。未決事項の競合では #213 と #220 の両方の記録を保全した。Rust・Cargo.lock・Windows アイコン・起動構成検査は直前の検証済みコードと同一。合流した UI は単体57件、Playwright 39件、通常ビルドと整形が成功した。

#209 と #222 を含む main `15321eaac4179e7a932059c3d2d9ff27fcc7958b` も取り込んだ。未決事項の競合では #222 と #220 の記録を保持した。UI 単体57件、Chrome Playwright 55件、通常／メモリ検査 UI ビルド、Prettier が成功した。製品境界、文書383ファイル、台帳12件、Rust 整形も成功した。

[#212](https://github.com/mikoto2000/Mederium/issues/212) との結合試験は、隔離アプリで処理中の格納、既存窓への復帰、明示的なトレイ終了を順に行う。別プロセスで同じ SQLite を開き、通常 IPC の最初の `snapshot` が `Stopped`、`runIntent=false`、`turnTiming=null`、復帰要求番号 `0` になることを確認する。

#212 未統合時の実機では、格納中の観察継続とトレイ終了後の SQLite `Stopped` まで成功した。起動時の `snapshot` は `Paused`、`runIntent=false` となり、`Stopped` の期待値だけが失敗した。この試験でも隔離ルートは削除した。PR #241 初期候補と #220 を独立ツリーに合成し、起動 IPC の試験サービスに復帰要求の初期化を施した先行試験では、トレイ明示終了とトレイ喪失後の閉じる操作の両方で最初の `snapshot` の全項目が成功した。起動ライフサイクル4件、Windows シェル全346件（既定の除外29件）も成功した。この候補はリモート main への正式統合前のもの。

### #212 の正式統合後

[PR #241](https://github.com/mikoto2000/Mederium/pull/241) のマージコミットの main `f6f553492e34faff01efeb0c326a94a1d49bfcd8` を基点にした。#209・#212・#213・#222 と #220 の未決事項を保全し、IMP-096 と IMP-098 の台帳を保持した。#212 の起動 IPC テストに通常版の `observation_open` 初期化を加えた。検証したコードは `9e6f515c4baa8ca18dcfb252079969d7f9fb06a1`、tree は `2df40cea72fe4c4655db60d45b36472291c834ee`。

| 隔離確認 | 結果 |
| --- | --- |
| 格納で観察を継続 | 可視中・最小化中・閉じて格納中に、同じ隔離時計の間隔で沈黙・発話・沈黙を1回ずつ確定した。3ターン目は格納時に処理中で、終了フェンスは立たず `runIntent=true` を維持した。既存窓／トレイを復帰し再格納した。 |
| トレイから明示終了して再起動 | 一時停止後の復帰で自動再開しないことを確認し、トレイの「終了」で終了フェンスと SQLite の `Stopped` を確認した。別プロセスの最初の通常 IPC は `Stopped`、`runIntent=false`、`turnTiming=null`、復帰要求番号 `0`。 |
| トレイ喪失と初期登録失敗 | 喪失後は同じ窓に戻って観察を継続し、閉じると停止を保存した。別プロセスで開いた最初の IPC は `Stopped`、`runIntent=false`。初期登録失敗時は窓から観察を開始でき、閉じると停止を保存した。いずれも隔離ルートを削除した。 |
| 個別回帰 | 起動ライフサイクル4件、Native トレイ6件、停止通知13件が成功した。Windows シェルの全回帰は347件成功し、既定の除外は29件。通常 Rust workspace は584件成功し、既定の除外は28件。UI 単体57件と Chrome Playwright 55件が成功した。Tauri 起動構成4件、文書385件、台帳12件、製品境界と整形も成功した。 |
| Windows Debug／Release | 両ビルドが成功。両 PE のアイコン ID 32512 と 16・24・32・48・64・256 のサイズを確認し、バイナリの SHA-256 を保存した。 |
| 開発者向け構成 | 診断・記憶検査・実験 worker の `cargo check` が成功した。依存グラフで通常版と診断の共有依存が `tray-icon` を解決し、記憶検査版と実験 worker は解決しないことを確認した。 |

## 独立レビュー後の回帰

[#218 の PR #245](https://github.com/mikoto2000/Mederium/pull/245) を含む main の完全 SHA は 0967aad73336342f6c6f68fa74c2dbb2a0bfef79。未決事項は #218 と #220 の記録を保全した。画面更新では世界 ID と場 ID の変更時に観察ログの閲覧セッションを初期化し、Native の復帰要求番号は一回だけ消費する。Chrome では、同じ場での位置保持、同じ要求の再取得、世界・場の切替と既存ページングを確認した。UI 単体58件と Chrome Playwright 64件が成功した。

設定変更のない予算待ちが要復旧になる Red を確認した。Native の復旧表示を観察画面の再開阻害条件に合わせ、予算待ち、結果なし、設定が変わった予算待ちを区別した。Native トレイ回帰7件が成功した。

2026-12-25 の隔離 Windows 試験では、製品と同じ背景ループ、Native ターン、送信受付、使用量記録、口座精算を使用した。ソケットの代わりに RawWire Fake、時計に隔離時刻を供給した。格納後はテストから tick を呼ばず、背景ループの待機で2ターン目が完了した。3ターン目の終了ボタンは試験プロセスが所有するトレイだけに送った。

| 隔離条件 | 閉じる操作と再起動の結果 |
| --- | --- |
| 送信後、応答前 | 3件目の送信を Fake で待たせてトレイから終了した。SQLite に元の実行 ID の Unknown と中断証跡が残り、起動後も精算未確定を維持した。 |
| 使用量確定後、精算書き込み失敗 | 3件目の既知使用量と未精算を保持した状態でトレイから終了した。故障が残る起動ではストレージエラーと未精算の保持を確認した。試験用の故障を除くと、同じ既知使用量で必要口座が精算された。 |

両ケースの初回 IPC は Stopped、runIntent=false、turnTiming=null、復帰要求番号0。再起動後の背景ループは次の待機周期まで試験し、Fake の送信0件、元の実行 ID と3件の送信受付記録の維持を確認した。通常操作・トレイ喪失・初期化失敗も同じスモークから個別に再試験した。

再現は「Windows スモークの実行範囲」のコマンドに MEDERIUM_IMP096_TRAY_ACCOUNTING=unknown または MEDERIUM_IMP096_TRAY_ACCOUNTING=known を設定し、ケースごとに実行する。各ケースに固有の試験データを使用し、終了後に削除した。

#218 基点で Windows Debug／Release が成功し、両 PE のアイコン ID 32512 とサイズを再確認した。Rust workspace 586件と Windows シェル348件が成功し、既定の除外はそれぞれ28件と29件。観察ログの Native 上限・公開範囲と IPC カーソル、起動 IPC 4件、停止通知13件、Tauri 起動構成4件、文書387件、台帳12件と製品境界検査が成功した。

## 情報境界の確認

通常版の IPC コマンド、CSP、権限、送信開始の手順、会計テーブルと復旧処理に追加はない。トレイの入力は公開世界名、固定の状態、採番とメニュー可否だけとした。一時停止権限は Native 内部に閉じ、Open イベントに実行 ID・本文・資格情報を含めない。独立レビューの初回判定は修正要求。修正後の独立再レビューを待つ。

実 LLM／有料 API、利用者の DB・資格情報、製品インストーラーの使用実績は0件。push、PR、main 統合は未実施。

## #216 合流後の AC133 再確認

2026-12-25。初回の使用量が既知で必要口座の精算も済み、同じターンの再試行だけが送信後に Unknown になった場合を、Native の観察ループと RawWire Fake で再現した。利用実績に Unknown が残る一方でトレイは停止中を返した。最新の失敗・中断ターンに紐づく再試行を既存の復旧照会に含め、現在の世界と World スコープ、送信受付、未送信証跡、使用量の条件を初回・旧補正と共用した。場の改訂後も同じ世界の最新ターンを参照する。

Native トレイ10件が成功した。初回送信と旧補正の Unknown、正常に完了した再試行、場の改訂、世界の置き換え、最新ターン更新を確認した。Unknown が残る世界の削除は既存の精算ガードで拒否され、投影の前後で再試行の会計状態と使用量の版が一致した。Chrome の観察ログ・復帰・場／世界の切替9件が成功した。変更箇所を読み取り専用トランザクション内の照会と照合し、トレイに渡す公開項目は既存の型を使用した。
