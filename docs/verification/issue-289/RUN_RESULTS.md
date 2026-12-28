# #289 観察仲間のタブ配置

2026-12-28 JST。V1 の R49／AC150 を追跡し、AC156 の画面導線を回帰確認した。最初の Red の基点は `6e4fbcd677ced0e98c59a6d1ef98a5f5f50fc8a2`。単独候補の main 基点は `eaeccbc26b333a17b0cc6ee5e0cb2a405bed4cc8`。

| 条件 | 合成検証結果 |
| --- | --- |
| 通常幅と登録状態 | 1182 CSS px で、世界・場の登録ありと未登録（ツリーの取得結果が `[]`）の両方を確認。チャット・観察日誌が左側に並び、予算・利用実績が同じ行の右内端に揃った。未登録時は世界選択案内を表示した。 |
| 狭幅と操作 | 681、680、679、410、320 CSS px でタブの重なり・横はみ出しがなかった。320 CSS px で Tab／Shift+Tab の順、Enter／Space の選択、フォーカス表示、`aria-pressed`、各パネルの切替を確認した。 |
| 読み取りと回帰 | 新規の配置試験で登録済みのツリー・プロフィール・履歴・予算・実績の読み取りを確認。未登録時の読み取りはツリーとプロフィールのみ。選択操作による送信確認・承認・会計更新は0件。登録済みケースの外部通信は0件。既存の合成試験でトップレベルの「利用量」経由の表示、日誌と出典、明細訂正を再確認した。 |

[Playwright の試験原本](../../../ui/tests/e2e/observation-companion.spec.mjs) · [Fake IPC](../../../ui/tests/fixtures/resource-ui.html) · [AC150・AC156](../../quality/ACCEPTANCE_CRITERIA.md#ac149-157)

- **Red** — 右寄せ前、予算・利用実績の右端は右内端の期待値から約372 CSS px 手前で失敗。`playwright-right-edge-red.log`。
- **Green** — headless Chrome、Fake IPC、OS が選んだループバックポートで対象 Playwright 5件成功。UI ユニットテスト67件と UI ビルド成功。変更対象の Prettier、文書・製品構成・台帳検査、`git diff --check` を実行。ログと差分は専用 worktree の `.workflow-state/issue-289/`。
- **セキュリティ確認** — 製品差分はボタンクラスと CSS。サービス、Tauri IPC、資格情報、永続化、送信・会計処理、依存関係とライセンスの差分は0件。実アプリ、実データ、実 LLM、有料 API の利用は0件。
- **単独候補時の残作業** — #288 の後に統合し、左ツリーと右ペインを同じ画面で再確認する。実際の表示倍率、実 GUI、Rust 回帰、PR・レビュー・CI・main 統合後の確認は保留。AC156 全体の合否は既存の検証記録で管理する。

## #288 取り込み後の検証

2026-12-28 JST。[PR #292](https://github.com/mikoto2000/Mederium/pull/292) が統合された main `67def4e408acb3148738b9bc7dfd8928f6c26f3d` に追随した。未登録ケースは main の Fake IPC `setTree` を継承した。

- **統合前の期待値** — 左ツリー改修を取り込んだ直後、旧右ペインの世界選択案内を待つテストが失敗した。`integration-red.log`。
- **AC150 の該当範囲** — 左ツリーと右ペインを同時に表示し、1182 CSS px で登録済み・未登録の予算タブの右寄せを確認した。未登録では左ツリーの登録案内が続き、予算タブの選択後も予算・利用実績のパネルと旧案内は表示されない。681、680、679、410、320 CSS px のタブ配置と、320 CSS px のキーボード操作・選択状態・内容切替を回帰確認した。
- **関連回帰** — 左ツリーの取得中・取得失敗・再取得時の選択保持、日誌・出典・トップレベルの利用量経由の表示、合成の明細訂正を確認した。選択操作による送信確認・承認・会計更新は0件。登録済みレイアウト試験の外部通信は0件。AC156 は画面導線の回帰を確認した。
- **証跡** — [#289 の Playwright spec](../../../ui/tests/e2e/observation-companion.spec.mjs) と [#288 の Playwright spec](../../../ui/tests/e2e/companion-tree-state.spec.mjs) の8件が headless Chrome と動的ループバックポートで成功。`.workflow-state/issue-289/` に `integration-playwright.log`、UI・静的ログ、`integration.patch` と `integration-git.json` を保存した。
- **残作業** — #289 の PR・レビュー・CI・main 統合後回帰、実際の表示倍率と Tauri 実 GUI、Rust 回帰。実利用 DB、実アプリ、実 LLM、有料 API の利用は0件。
