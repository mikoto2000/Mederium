# Windows 観察トレイの実装検証

2026-12-24。R44・AC128〜132・IMP-096。[Issue #220](https://github.com/mikoto2000/Mederium/issues/220) と [設計](../../design/WINDOWS_OBSERVATION_TRAY.md)。起点のリモート main は `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5`。設計原本 `061ea6da5e4e7d9ed9f4f703a7f1dc42daeadf8b` を `2fabba2c79df2692769ce13293c99bc5119ff035` として取り込んだ。

## 実装と境界

- Windows 通常版は初回格納時に所有窓の確認ダイアログを出す。閉じる操作を安全終了の入口より前で分岐させ、同じ窓を保持する。明示終了とトレイが使えない場合の閉じる操作は、一回限りの Native 終了フェンス、評価停止、Native Stop、既存の idle 待ちを使う。
- トレイと停止通知の復帰は同じ既存窓に対し、既存のペイロードなしイベントを発行する。通常 snapshot にはメモリ上の復帰要求番号だけを追加し、購読開始や画面更新との競合にも対応する。
- 公開世界名と最新採番を同じ SQLite 読み取りで取得する。状態を Native の表示用投影へ絞り、表示用の Pause 権限をメニューを開いた時点の実行世代に結びつける。前回の更新完了から最短 2 秒で更新する。復旧の判断・通信・精算の操作は既存画面と Native 経路に残す。
- Tauri のトレイハンドル生成後に Windows 側の登録を検査する。登録喪失を検知すると同じ窓を表示し、閉じる操作から安全に終了できる。ツールチップは 127 UTF-16 単位を上限とし、状態と採番を優先する。動作中・休止・休眠・警告を図形で区別する。

## 結果

| 条件 | 検証と現在の結果 |
| --- | --- |
| AC128 | 同じ HWND とトレイ、初回取消、格納中の Fake ターン、復帰・一時停止・終了を Windows 専用スモークで検証する。Windows 実行結果を確認中。 |
| AC129 | SQLite の採番、停止・休眠・処理中・復旧、同名の世界切替、Unicode の固定長ツールチップを対象にした。Native 結果を確認中。明暗・高 DPI の目視は未実施。 |
| AC130 | 古い Pause の拒否、処理中の graceful Pause、終了フェンスを回帰対象にした。トレイ喪失時の可視窓への復帰は Windows 専用スモークの第2ケースで確認する。 |
| AC131 | 既存のペイロードなし通知クリックを共用。画面復帰要求をイベントなしでも取得し、重複処理しないケースは Chromium の広幅・狭幅と Playwright で成功した。OS バナーの実クリックと通知センターは未確認。 |
| AC132 | UI 単体57件、Playwright 32件、通常／メモリ検査 UI build、Prettier、製品検査、Tauri 起動構成3件、文書374ファイルと台帳12件が成功した。通常 Rust・Windows ビルドは確認中。 |

実装前の Native テストは着手時点のソースにテストだけを追加して実行した。手続きは `cargo test --offline --locked -p mederium-desktop --lib tray_contracts`。`tray_projection` と `pause_from_tray` が未実装のため失敗した。Chromium の `recovery` ケースは復帰要求を届けるイベントがないと失敗し、更新後は広幅と狭幅で成功した。固定の仮想時間で走る旧レイアウトランナーは `reasoning` で結果が欠落し、同じコマンドで実装前にも再現した。

## Windows スモークの実行範囲

次のコマンドは通常と同じトレイ配線と既存窓を使う。固有 App ID と一時ルートに SQLite／WebView／アプリデータを束ね、専用の時計と Fake で実行する。Windows メッセージの送信先は試験プロセス自身のトレイ HWND と所有ダイアログに限定する。

```powershell
npm run build
cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tray::windows_test::windows_owned_tray_smoke -- --ignored --exact --nocapture --test-threads=1
$env:MEDERIUM_IMP096_TRAY_LOSS = "1"
cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tray::windows_test::windows_owned_tray_smoke -- --ignored --exact --nocapture --test-threads=1
Remove-Item Env:MEDERIUM_IMP096_TRAY_LOSS
```

## 情報境界の確認

通常版の IPC コマンド、CSP、権限、送信開始の手順、会計テーブルと復旧処理に追加はない。トレイの入力は公開世界名、固定の状態、採番とメニュー可否だけとした。一時停止権限は Native 内部に閉じ、Open イベントに実行 ID・本文・資格情報を含めない。独立レビューは未実施。

実 LLM／有料 API、利用者の DB・資格情報、製品インストーラーの使用実績は0件。push、PR、main 統合は未実施。
