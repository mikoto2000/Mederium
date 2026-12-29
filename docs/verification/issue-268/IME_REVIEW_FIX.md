# #268 比較本文の日本語 IME 履歴修正

2026-12-27 JST、Windows x64、Chrome。独立再レビュー対象は HEAD `836c058f106b4b48efd7d696532a5ef469092c0a`、tree `83963b404bef0a5e6660b8e1c191723035901ba2`。独立再レビューで受入条件1〜3と前回の指摘2件は確認済み。今回の修正対象は、新規必須指摘の IME 確定直後の Undo。実装・試験先端は `549db0ce9b3a14ccf13cda624e26c1ff3f7ecb16`、tree `e6ef1d30f608e21332928736809b68c128571434`。[前回の修正と証跡](REREVIEW_FIXES.md)

- Chrome の Chromium composition 入力で `base ` に `k` → `か` → `仮名` と変換し、確定直後に Undo。修正前は Fake IPC の比較プレビューに `base か` が渡り、回帰試験は失敗した。修正後は同じ操作で `base ` に戻り、Redo で `base 仮名` となった。
- 変換中は本文欄の表示だけを更新し、確定時に既存の原文履歴へ一件記録する。変換取消では開始時の選択範囲を復元し、既存の Redo を利用できる。後ろ向きの選択を日本語に置き換える試験で、Undo と変換取消の両方について範囲・方向・置換前の原文を確認した。確定時は元の選択範囲と確定文字列に基づいて原文を更新する。
- CRLF・CR・末尾空白を含む合成本文が、変換確定、Undo、取消後のプレビュー、Redo でバイト一致した。既存の貼付・通常文字入力の Undo、37,142 UTF-8 バイトの SOUL の転記・貼付・Undo・Redo と比較開始も通過した。連続する改行を手入力で個別削除する場合の既存挙動は、今回の IME 修正の対象外。

## ローカル検証

- Chrome 全87件、UI 単体69件、UI 整形と本番ビルド、製品境界と文書検査が成功。Chrome は専用ループバックの Vite と Fake IPC を使用した。入力のテストは Chromium の composition 経路を利用し、実 WebView2 での OS IME 操作は未確認。
- Rust、独立 Python reader、依存、Windows CI 設定の差分はなく、前回の通常ワークスペース、Tauri Mock Runtime、Native writer と独立 CLI の試験結果を引き継いだ。138,064 バイトの比較親開始ファイルと公開ファイル18点は、保全済み成果物を前回の SHA-256 に読み合わせた。体験 CLI の保存済み報告は `completed` と `comparisonEligible=true`。Native での新規試行は今回追加していない。

今回の検証は合成本文を使用した。独立再レビューの再確認、GitHub 通常 CI、PR、main 統合と統合後回帰は未実施。
