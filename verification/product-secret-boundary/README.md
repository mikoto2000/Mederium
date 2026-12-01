# 製品の秘密入力境界を実Wryで検証する

Windows x64の開発者用検証binary。RootのCargo.lock、製品のコマンド登録・CSP・navigation guard・raw decoder・OS資格情報serviceを使う。新規の専用SQLite/WebView profileと、この試験が作るUUIDのダミーOS credentialだけで検証する。実LLMの実行flagはfalseのまま、推論実行は0件。

## 実行

リポジトリ直下のPowerShellで実行する。通常の製品と同じMSVC/WebView2環境が必要。渡す出力ディレクトリは新しい絶対パスにする。

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location).Path '.workflow-state/product-target'
$env:CARGO_INCREMENTAL = '0'
npm ci --ignore-scripts
npm run build
$proofDirectory = Join-Path (Get-Location).Path ('.workflow-state/g1-proof-' + [guid]::NewGuid().ToString())
cargo run -p mederium-desktop --bin mederium-secret-proof --features desktop-shell,custom-protocol,secret-boundary-proof --release --locked -- --dummy-only $proofDirectory
Get-Content (Join-Path $proofDirectory 'proof.json')
```

ウィンドウを観察する場合は末尾へ`--hold-window`を追加する。通常は判定後に終了する。保持したウィンドウにも180秒のwatchdogがある。

## 確認内容と証跡

- 一般autofillとpassword新規保存をfalseへ設定してreadbackできたこと。
- 不正な型・未知項目・不正なsecret・JSON形式で固定エラーになり、dummy secretを返さないこと。
- 正しいraw入力でOS保管でき、snapshotがmetadataだけを返すこと。
- 同じcommand IDへ別dummy値を渡しても既存receiptだけを返し、OS書換えを繰り返さないこと。
- 秘密取得commandの拒否と、ダミーの削除/cleanup完了。

`proof.json`へ合否・release/Wry・cleanup結果と所有connection IDを記録する。`owned-connection.json`はこの試験の所有対象を示す。APIキー本文・そのhash・生のエラーは証跡へ保存しない。`generation-2/mederium.db`をreadonlyで検査すると、credential操作2件、Empty/revision2、推論0件を確認できる。旧世代の[実行記録](../../docs/verification/phase-3/g1-release-wry.json)にはbinaryのSHA256と確認結果を記録している。

set/delete後と終了時に、この試験が作ったUUIDのOS entryをcleanupする。DB/profileはignored領域へ残す。既存の利用DB・browser profile・保存passwordを開く処理はない。Microsoftのpassword新規保存設定がfalseでも、以前から保存されていたpasswordの候補表示が残る場合はある。この試験は新規profileを使用する。

## 製品との境界

`secret-boundary-proof`は明示指定する検証feature。通常の起動経路は製品の安全ゲートを使う。追加のIPC/report/evaluator commandは登録せず、信頼されたfixture scriptの実行はこの検証binary内に閉じ込める。`scripts/check_product.py`による製品crateのeval/shell bridge禁止を維持している。Phase 0 probeの実行許可や、期限切れの実LLM campaignを再利用しない。
