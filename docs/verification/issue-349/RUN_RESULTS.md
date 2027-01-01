# #349 箱庭の初期設定の余白

2027-01-01 に公開 main `b5d658d73441c385b26133cafca0a0ac8ffd11b7` とローカル候補 `c7764eb` を比較した。関連は IMP-107、R08/R16/NFR02、AC46 の準備導線、および [#349](https://github.com/mikoto2000/Mederium/issues/349) の受け入れ条件1〜4。既存の要件 ID と試験基準を継承する。

| 幅 × 高さ | 未登録の案内・箱庭・準備・登録見出しの左座標（基点 → 候補） | 登録済みツリー / 詳細の幅（両方の版） |
|---|---:|---:|
| 1182 × 832 | 0 → 73 px | 342.77 / 839.23 px |
| 860 × 620 | 0 → 20 px | 249.39 / 610.61 px |
| 500 × 620 | 0 → 16 px | 170 / 330 px |
| 320 × 620 | 0 → 16 px | 110 / 210 px |
| 1182 × 832 に復帰 | 0 → 73 px | 342.77 / 839.23 px |

- 条件1・2。未登録の案内、見出し、準備項目とボタンに左右の余白を確認した。候補のページと `main` の横方向の超過は全幅で 0px。320 × 400 で縦スクロールすると手動登録ボタンが表示された。無効な観察タブの案内参照も確認した。
- 条件3。登録済みのペインは左右端まで広がり、測定した全矩形が基点と一致した。ツリーの開閉、世界・場の選択、独立スクロール、準備入口から箱庭への復帰と、観察・住人・観察仲間・利用量・設定への遷移を確認した。世界設定を閉じると起点ボタンに、未登録のサンプル確認から戻ると準備見出しにフォーカスした。
- 条件4・安全性レビュー。変更は表示分岐のクラスと CSS に限る。既存の `TauriResourceAdapter` を Fake IPC に接続し、比較テストでは loopback の fixture 以外へのブラウザ要求が 0 件であることを検査した。Fake IPC の記録はサンプル案と利用量グラフの読み取りのみ。初期読取のスナップショットは fixture で別処理される。保存・実行・送信・承認・停止・予算操作は比較テストで 0 件。実 LLM、利用者 DB とネイティブ IPC を使う経路は対象外。依存関係の追加は 0 件。

## 実行記録

Windows、Node.js 24.22.1、Microsoft Edge 159.0.4402.78（ヘッドレス）。`resource-ui.html?scene=onboarding` と `?scene=garden-actions` を使用。下記の Playwright コマンドには `MEDERIUM_PLAYWRIGHT_CHANNEL=msedge` と `--workers=1 --reporter=list,json` を指定した。

| 検証 | コマンド | 終了コード・結果 |
|---|---|---|
| 基点 | `npm run test:resources-e2e -- garden-actions.spec.mjs --grep "initial garden aligns\|registered garden keeps full-width\|garden tree and detail keep"` | 1。2件成功、未登録の余白1件のみ失敗 |
| 候補 | `npm run test:resources-e2e -- garden-actions.spec.mjs preparation-entry.spec.mjs --grep "initial garden aligns\|registered garden keeps full-width\|garden tree and detail keep\|an unregistered garden offers\|entry remains available while the first world"` | 0。5件成功 |
| UI ビルド | `npm run build` | 0。型検査・Vite ビルド成功 |
| 変更4ファイルの整形 | `npx prettier --check ui/src/ResourceApp.tsx ui/src/ResourceManagement.tsx ui/src/style.css ui/tests/e2e/garden-actions.spec.mjs` | 0。4ファイル成功 |
| UI 全体の整形 | `npm run format:check` | 1。基点と同じ `ui/tests/resource-management.test.mjs` の整形指摘1件 |
| 台帳検査器の回帰 | `python -m unittest discover -s scripts -p test_backlog_contract.py -v` | 0。12件成功 |
| 文書リンク検査 | `python scripts/check_docs.py` | 基点側・候補側ともに 1。既存のリンク切れ9件で出力は一致 |
| 差分の空白検査 | `git diff --check` | 0 |

作業ツリーの `.workflow-state/issue-349/red.json` と `green.json` に Playwright の結果、添付の座標、失敗時の診断を保存した。同じディレクトリの `red.log` と `green.log` に標準出力を保存した。

独立レビュー、公開 CI、統合後の回帰、WebView2 ホストでの表示、報告元スクリーンショットとの比較が残る。
