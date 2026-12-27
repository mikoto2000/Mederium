# #268 独立レビューの修正と再確認

2026-12-27 JST、Windows x64。独立レビューの固定対象は HEAD `f4e9969ee7e1a50088decb41973678027a8ef8ab`、tree `6754e9c0fdab623021996e8379819066a66c191f`。受入条件1〜3は独立レビューで GO、統合前の必須指摘2件を専用ブランチで修正した。試験対象の修正先端は `5a00fafcc1bf430f1cc0164333ea954dbd7ad938`、tree `c89c8f73f3d54d01f62581a8ebb786df3443ee37`。[初回の実装・検証記録](RUN_RESULTS.md)

## 修正と確認

- 比較本文の全選択貼付を、本文欄ごとの編集履歴から Undo・Redo できるようにした。履歴は原文の差分とカーソル・選択範囲を保持する。最大100操作かつ差分合計4 Mi UTF-16コード単位を目安とし、最新の1操作は保持する。確認画面を開く操作で履歴は消えず、操作による本文変更は以前の開始確認を取り消す。通常の文字入力の Undo、CRLF・CR・末尾空白を含む全選択貼付の Undo、Ctrl+Shift+Z と Ctrl+Y の Redo を Chrome で確認した。Undo 後の確認には置換前の原文、Redo 後の確認と開始には37,142 UTF-8 バイトの合成 SOUL が届いた。修正前テストでは通常入力の Undo を通過後、貼付の Undo で失敗した。
- Windows の通常ワークスペース試験と Tauri Mock Runtime 試験だけに `RUST_MIN_STACK=33554432` を設定し、`--test-threads=1` をテストハーネスへ渡した。Windows 既定スタックで比較再開試験が `STATUS_STACK_OVERFLOW` となることを再現した。8 MiB では比較再開が通過したが、24 論理プロセッサでの並列実行は両スイートが `0xc0000409` で終了し、直列でも既存の `normal_observation_accounts_for_failed_utterances_before_retry` がスタックを超過した。直列化をコマンド引数に限定し、既存の起動テストが spawn する子プロセスのハーネス出力形式を引き継いだ。製品プロセスのスタック設定、定義・保存・送信の上限、評価の実行処理は従来の製品設定で検証した。

## Native writer と独立 reader の再確認

独立レビューの採取スクリプトのローカルコピーで、検査プロセスのスタックだけを 8 MiB に設定して同じ合成比較を再実行した。7 本文の UTF-8 合計は 135,188 バイト、親開始ファイルは 138,064 バイト。原文 SOUL の SHA-256 は `c3d00aee9d420b4042f54845127859fb89088a76473ced712ebbec263e6f1ed5`。A と B の各2正常ターンを親第3世代まで照合し、体験 CLI は `completed`、`comparisonEligible=true`。独立 CLI と体験 CLI の読取前後で、新規出力の公開ファイル18点の SHA-256 が一致した。

## ローカル回帰

- Chrome 全86件、UI 単体69件、独立 Python reader・体験 CLI 36件に成功。UI 整形と本番ビルド、Windows Tauri 通常ビルド、Rust 整形、製品境界と文書検査にも成功した。
- Windows の通常ワークスペース全体は終了コード0。デスクトップ lib は482成功・32既定除外。Tauri Mock Runtime を含む lib は503成功・34既定除外、終了コード0。両方の比較再開と、8 MiB で異常終了した既存の通常観察テストも成功した。

通常 CI の該当コマンドは以下の環境・引数でローカル確認した。各ハーネスは直列で、2コマンドは別プロセスで実行した。ローカルではキャッシュ済み依存を利用するため `--offline` を追加した。

```powershell
$env:RUST_MIN_STACK = '33554432'
cargo +1.99.1 test --workspace --offline --locked -- --test-threads=1
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test -- --test-threads=1
```

再レビュー、GitHub 通常 CI、main 統合と統合後の回帰は未実施。WebView2 実機の最大 IPC 往復も未確認。試験には合成データと一時 SQLite、Fake、または既存のループバック試験を使用した。実利用 DB、実 LLM、#243 の比較試行は今回の対象外。

後続の独立再レビューで見つかった日本語 IME の指摘は、[追加修正と検証記録](IME_REVIEW_FIX.md)を参照。
