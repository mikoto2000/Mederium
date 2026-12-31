# Issue #320 未参照の評価 UI モジュール撤去

2026-12-31 に GitHub の `main` を照合した。基準は PR #319 のマージコミット `79128103da81c6cb0ce20eff0f0a9447d1a7578d`。実装コミットは `f64373b367e4da1f9325304a49d121bc878c3848`。専用ブランチは `codex/issue-320-retire-unused-evaluation-ui`。 [Issue #320](https://github.com/mikoto2000/Mederium/issues/320)

## 原因と対応

`8c0d7a2` の CLI 分離で旧比較画面と旧単一評価画面が削除され、旧比較画面専用の本文エディター `ComparisonDefinitionBody.tsx` と、両画面専用のサイズエラー表示 `evaluationDefinitionSize.ts` が参照されなくなった。両ファイルは分離コミットと基準で同じ内容だった。Vite の通常版と記憶検査版には各入口からの参照がなく、TypeScript の `ui/src` 一括コンパイルには含まれていた。

現行の UI、テスト、fixture に参照元がないことを照合し、2ファイル計285行を削除した。構造テストは従来と同じものを使った。CLI の v4 成果物、UTF-8 原文とその照合、本文各 1 MiB と計画 8 MiB の制限は現行の Rust CLI と Python reader が担う。関連回帰は R42、AC123、[IMP-059](../../product/IMPROVEMENT_BACKLOG.md#imp-059)。 [評価 CLI の契約](../../experiment-evaluation/CLI_EVALUATION.md)

## 受け入れ結果

| 条件 | 実測 |
| --- | --- |
| 最新 main で再現し、構造テスト全件成功 | Product Foundation と同じ `python -B -m unittest discover -s scripts -p test_resource_retirement.py` を実行。基準は35件成功・1件失敗。`test_compiled_ui_has_no_detached_legacy_modules` が対象2ファイルを指摘。削除後は36件すべて成功。 |
| 型・ビルド・通常 UI | `npm test` の型検査と76件、`npm run build`、`npm run build:memory-dev`、`npm run format:check` が成功。生成先 `.test-build`、`dist`、`dist-memory-dev` に対象モジュールの参照なし。基準 SHA から再ビルドした `dist` と `dist-memory-dev` は、候補の各3ファイルとファイル名・SHA-256 が一致。 |
| 画面操作 | 合成サービスを使う Chrome Playwright `npm run test:resources-e2e -- --workers=1` の112件すべて成功。箱庭、設定、準備、観察の開始・停止と画面切替を確認。 |
| 評価 CLI | `local-evaluation-cli` と `local-evaluation-fixture` を `--offline --locked` でビルド。両バイナリで `python -B -m scripts.evaluation.check_local_cli` が成功。固定合成、単一 Fresh の結果公開と復旧、A/B の停止と承認付き再開、A1・B1・A2・B2 の順序、v4 の8ターン、公開済み結果の保全、精算済みでの DB 解放と採点を確認。分離した合成ワークスペースで、設定の原子性と合成専用 CLI の通信制約も確認。 |
| 評価成果物の読取 | `scripts.tests.test_selected_evaluation_result`、`scripts.tests.test_comparison_evaluation_result`、`scripts.tests.test_experience_evaluation` の計36件成功。v4 の原文保全、原文・計画のサイズ境界、改変検出、採点を既存の合成 fixture で確認。 |
| Rust のサイズ境界 | `cargo test -p mederium-desktop --offline --locked --no-default-features --features local-evaluation-fixture --lib definition_limits` の1件成功。計画本文の物理上限と旧形式の上限を確認。 |
| 製品境界と文書 | `python -B scripts/check_product.py`、`python -B scripts/check_docs.py`、`git diff --check` が成功。IPC 権限、CSP、UI のサービス境界を確認。 |

## セキュリティと残作業

製品コードの差分は参照のない UI モジュール2ファイルの削除。現行の入力検証、送信承認、予算、資格情報、保存スキーマ、通信と公開成果物の境界に差分はない。依存関係とライセンスの追加・変更は0件。検証では製品の実データベース、実 LLM、資格情報を使用していない。

独立レビュー、push、PR、GitHub Actions の CI、main への統合、その後の回帰と worktree の削除は後続工程。通常版 WebView2 実機と他 OS は未確認。
