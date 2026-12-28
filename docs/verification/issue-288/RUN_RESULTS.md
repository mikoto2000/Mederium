# 観察仲間の世界・場ツリーの空状態

2026-12-28 JST。対象は R49／AC150／IMP-097 のうち、観察仲間の表示対象を取得して選ぶ経路。[#288](https://github.com/mikoto2000/Mederium/issues/288) · [受け入れ条件](../../quality/ACCEPTANCE_CRITERIA.md#ac149-157) · [改善台帳](../../product/IMPROVEMENT_BACKLOG.md#imp-097)

着手基点は `origin/main` の `eaeccbc26b333a17b0cc6ee5e0cb2a405bed4cc8`。実装・合成試験を確認したコミットは `0c7acc9a03a191c71314b70886b597ce8421107b`、ブランチは `codex/issue-288-experience`。

## 実装

- 左ツリーに初回取得中、正常取得で世界が0件、取得失敗の文言を表示する。0件の案内は既存の「箱庭」画面へ誘導する。右ペインで対象が必要な内容は世界を取得できたときに表示する。
- 3秒ごとの更新中は直前の表示を保つ。更新失敗時は左ツリーにエラーを出し、取得済みの世界・場と選択を保持する。成功でエラーを解除する。箱庭から戻る際に取得済みの世界が0件であれば、再取得中の表示に切り替える。
- 既存の `tree()` と通常の画面入口を使う。合成 fixture ではツリー応答を制御し、観察仲間の場面は Playwright が操作する。

## 受け入れ結果

| #288 の条件 | 合成検証の結果 |
| --- | --- |
| 世界未登録で左ツリー内に案内が出る | 410px・1182px の両方で `tree()` が `[]` を返した後に案内が出る。選択ボタンと対象名は表示されず、ページの横はみ出しは許容範囲内。 |
| 世界・場の登録後に通常ツリーで選べる | 箱庭から戻る際の即時取得で場が0件の世界を表示し、次の定期取得で場を追加。入れ子の場のキーボード選択、世界全体への切り替え、未確認件数と対象名、選択状態を確認した。取得・選択中の観察仲間 IPC はプロフィール・ツリー・履歴の読み取りのみ。 |
| 取得中と失敗を区別し、既存の操作とレイアウトを維持する | 初回応答保留、取得失敗、0件への復旧、0件取得後の更新失敗、選択中の更新失敗と復旧を確認した。既存の日誌・出典・検索・利用実績の操作を410px・1182pxで確認し、利用実績訂正の精度テストも通過した。 |

## 検証原本

| 検証 | 結果 |
| --- | --- |
| Playwright Red | 画面実装前に新規3件が左ツリー内の文言不足で失敗。既存3件は成功。 |
| Playwright Green | 新規3件と既存3件がすべて成功。Windows、ヘッドレス Chrome、動的 localhost ポート 63014、合成 IPC を使用。 |
| `npm test` | 67件成功。 |
| `npm run build`、`npm run format:check` | 成功。 |
| `python scripts/check_docs.py`、`python scripts/check_product.py` | 文書425件と製品の構造検査が成功。 |

[新規 spec](../../../ui/tests/e2e/companion-tree-state.spec.mjs) · [既存回帰 spec](../../../ui/tests/e2e/observation-companion.spec.mjs) · [合成 fixture](../../../ui/tests/fixtures/resource-ui.html)。実行ログと動的ポート用のランナー・設定は専用 worktree の `.workflow-state/issue-288/` に保存した。ログは `red-playwright.log`、`green-playwright.log`、`ui-unit.log`、`ui-build.log`、`ui-format.log`、`check-docs.log`、`check-product.log`。

## セキュリティ確認と残作業

差分を自己レビューした。取得例外は固定文言で案内し、例外の内容を表示しない。通常の取得・選択で送信確認や承認は0件。新規依存、IPC、資格情報の取り扱いの変更は0件。

新規DBや世界・場登録後の実データは合成 IPC の応答で代替した。実DB、Tauri実GUI、実LLM、Rust回帰、全Playwrightスイート、独立レビュー、CI、統合後回帰は未実施。今回の作業はローカルコミットまで。#289 の統合後に空状態と登録済みの両方でタブ配置を再確認する。
