# #355 世界・場ツリーの開閉保持

対象は [Issue #355](https://github.com/mikoto2000/Mederium/issues/355) と [IMP-113](../../product/IMPROVEMENT_BACKLOG.md#imp-113)。[R46](../../product/REQUIREMENTS.md#r46) と [AC137](../../quality/ACCEPTANCE_CRITERIA.md#ac137-140) のうち、複数の世界・場の切替に関わる表示を検証した。

- 基点は `origin/main` の `8285987b4d64eadf9199a228ca339728356e9e54`。候補ブランチは `codex/issue-355-world-tree-expansion`。製品差分は `5e3be45767e476e5be43e888a35d2cab7ce28498`、準備導線のテスト調整を含む最終検証候補は `aeb280682fb470af374101bba99861176ecc5e44`。
- Windows、Node.js 24.22.1、Playwright 1.66.1、Edge 159.0.4402.78、Chrome 159.0.8154.113。既存のロックファイルと一致するローカル依存を使用。
- 専用 worktree は `.worktrees/issue-355`。基点の比較は同 worktree 内に展開した変更前のスナップショットで実行した。Playwright は各版で別のループバックポートを使い、ワーカー各 1 で実行した。
- 通常版 `ResourceApp` の入口を `resource-ui.html?scene=multi-scope&tree&compact` から起動し、既存のアプリケーションサービスを Fake IPC に接続した。 [操作テスト](../../../ui/tests/e2e/observation-world-tree.spec.mjs) · [合成 fixture](../../../ui/tests/fixtures/resource-ui.html)

## 受け入れ条件別の結果

| 条件 | 確認した操作と結果 |
|---|---|
| AC1 | 同一世界の別の場、別世界の場、元の世界の順に切り替えた。複数の開いた枝が残り、元の世界を閉じてからその世界を選んでも自動で開かない。枝を手動で開くと現在の場が強調され、会話欄は選択先の合成ログに切り替わった。明示した切替だけが `select_observation_scope` を各1回呼び、世界 ID・場 ID・両方の版が合致した。 |
| AC2 | 同名の世界を別々に開閉し、改名・並べ替えと在席者更新、読取り失敗と復帰を行った。箱庭が単一世界の表示に切り替わる一覧欠落を挟んでも、両タブの状態が残った。追加世界は閉じて現れ、完全な一覧から消えた世界の ID を再び出すと両タブで閉じていた。320・390・500・1182 CSS px、680 px をまたぐリサイズ、全体開閉、コンパクト往復、キーボード操作で保持と表示の収まりを確認した。開閉とタブ往復による書込み・開始停止・送信は0件。 |
| AC3 | 箱庭で両世界の枝を開閉し、既存の上段選択で世界・場を切り替えて再マウントを起こした。枝と全体開閉が残り、右ペインの詳細と選択強調、閉じている間の世界追加、入力へのフォーカス移動と取消後の復帰を確認した。UI仕様と IMP-113 の一覧・詳細・履歴を更新した。#354 の世界名・場名による独立した管理対象切替は合同回帰に残る。 |

## Red → Green

製品変更前に追加した7件と強化したコンパクト往復1件を実行した。8件失敗、終了コード1。下表のテスト名は `observation-world-tree.spec.mjs` 内のタイトル。製品変更後の同ファイルと `garden-additions.spec.mjs` は28件成功、終了コード0。

| テスト | 基点で止まった箇所 |
|---|---|
| `expansion survives same-world and cross-world selections` | 同一世界の場切替後に、手動で開いた別世界が閉じた。 |
| `world IDs preserve expansion through updates and discard deleted branches` | 読取り失敗からの復帰と一覧更新後に、改名された枝が閉じていた。 |
| `each tab keeps its own expansion and keyboard controls at {320,390,500,1182}px` | 箱庭一覧の全体開閉ボタンが各幅で見つからなかった。 |
| `garden branches and collapsed list survive a scope remount` | 場の切替後に、手動で閉じた箱庭の枝が開いた。 |
| `compact round trip keeps the selected scope and returns focus to the normal control` | 通常表示に戻ると、閉じていた観察のツリーが開いた。 |

## 基点との比較

Playwright は `node node_modules/playwright/cli.js test -c <ローカル設定> observation-world-tree garden-additions garden-actions preparation-entry resident-cards usage-history resource-app --workers=1 --reporter=line,json`。ログと設定は `.workflow-state/issue-355/` に保存した。ローカル設定は基点が `base/source/.issue-355-playwright.local.mjs`、候補が `playwright.local.mjs`。両版で `MEDERIUM_PLAYWRIGHT_CHANNEL=msedge` を指定し、`MEDERIUM_355_PORT` は基点が42858、候補が42857。リポジトリの標準 Playwright 設定への変更は0件。

候補の初回比較は74成功・19失敗。追加の1件 `preparation entry follows the selected world and place` は、開いたままの世界の枝を試験手順がクリックして閉じたため、場を選べなかった。枝が開いたままであることを確認して場を選ぶ手順に更新した。世界・場に応じた準備入口と開始可否、4回の明示切替の検査を実行し、単独再実行は1成功、終了コード0。

| 検査 | 基点 | 候補 |
|---|---|---|
| Playwright 7ファイル | 68成功、18失敗、終了コード1 | 75成功、同じ18テストが同じ検査で失敗、終了コード1 |
| `npm run test:resources-ui` | 最初の390 px `navigation` が mount でタイムアウト。1失敗、残り19場面に未到達、終了コード1 | 同じ結果、終了コード1 |
| `npm run test:resources-ui -- --scene multi-scope --width 1182` と `--width 500` | 各1成功、各終了コード0 | 各1成功、各終了コード0 |
| `python -B -m unittest discover -s scripts -p test_resource_retirement.py -v` | 35成功、1失敗、終了コード1 | 同じ結果、終了コード1 |
| `npm test` | 85成功、終了コード0 | 85成功、終了コード0 |
| `npm run build`、`npm run build:memory-dev`、`npm run format:check` | — | 各終了コード0 |
| `python -B scripts/check_docs.py`、`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` | — | Markdown 461ファイルを検査、台帳検査器12件成功。各終了コード0 |

Chrome の `multi-scope` は両幅・両版で履歴読取り1回、明示的な場切替3回、住人複製1回の Fake IPC を記録し、接続に関する検査エラーは0件だった。ブラウザーのループバック外要求は各回10件を検証用プロキシで拒否した。旧UI分離検査で失敗したのは両版とも `test_compiled_ui_has_no_detached_legacy_modules`。検出ファイルは `WorldUsageHistory.tsx`。

### 既存 Playwright の失敗箇所

| ファイル | テスト名と失敗箇所 |
|---|---|
| `garden-actions` | `companion and companion usage have no shared action row during a turn`。「観察仲間の利用量」リンクを30秒待ってタイムアウト。 |
| `preparation-entry` | `preparation entry stays available during budget waiting and inconclusive reads`。準備領域で「開始すると予算待ちになります」を検出できない。 |
| `usage-history` | `recorded usage and existing budget entry at {1182,500,320}px` の3件で「世界のトークン」見出し、`filters stay local and late results cannot replace the selected world` で「予算期間と過去の調整を見る」リンクを検出できない。 |
| `resource-app` | `{navigation,manage,models,recovery} at {500,1182}px` の8件で fixture のエラー配列が空にならない。`navigation` と `recovery` は mount でタイムアウト、`manage` は mount で未定義のボタンをクリック、`models` は準備理由の表示確認。 |
| `resource-app` | `preparation reuses an existing model and offers either world creation path` で「世界の上限設定」ボタンが見つからない。 `preparation keeps identically named models and resident assessment distinct` で確認ダイアログの「承認すると」が見つからない。 |
| `resource-app` | `usage recovery identifies both owning worlds before confirming either kind of record` のコマンド記録比較、`resident files copy only after explicit registration and keep the source card` の「暗号化されません」の文言で失敗。 |

#360 の6件は `garden-actions` 1件、`preparation-entry` 1件、`usage-history` 4件。 `resident-cards` の失敗は0件。 `resource-app` の12件は #350 で別途記録されたケース。最終候補で追加した7件は全て成功し、新たに失敗したテストは0件だった。 [#360](https://github.com/mikoto2000/Mederium/issues/360) · [#350 の比較](../issue-350/RUN_RESULTS.md#ac5-回帰結果)

## 情報境界と残作業

開閉状態は `ResourceApp` の React state に世界 ID の集合とタブごとの開閉で保持する。IPC、観察の対象選択、在席者の取得、停止・送信条件、SQLite、資格情報への製品差分は0件。依存関係・ライセンス差分も0件。試験は合成データと Fake IPC で行い、利用者 DB・実アカウント・実 LLM・外部送信の利用は0件。

#354 と合流した後、箱庭で最初に開く枝を管理対象の初期世界 ID に接続する。観察先と異なる箱庭の管理対象を世界名と場名から選び、開閉の保持と対象に対応する右ペインを確認する。箱庭の選択だけを行ったときの観察先と選択 IPC を照合する。Windows WebView2 実機、独立レビュー、push・PR・CI、main 統合後回帰が残る。

実行ログ、Playwright JSON、失敗時の DOM 状態、終了コードは専用 worktree の `.workflow-state/issue-355/{base,red,green,candidate}/` に保存した。最終比較の Playwright JSON は `base/playwright.json` と `candidate/playwright-final.json`、差分集計は `comparison.json`。
