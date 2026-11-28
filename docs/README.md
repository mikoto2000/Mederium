# 設計資料索引

現在の作業: [Phase 1〜4依頼](development/ALPHA_TASK.md)による製品実装。[実装計画](development/IMPLEMENTATION_PLAN.md)のPlayable/Memory Alphaへ段階的に進める。[Phase 1テストリスト](verification/phase-1/TEST_LIST.md)、[Phase 2実行記録](verification/phase-2/RUN_RESULTS.md)、[Windows手動試験](verification/phase-2/MANUAL_WINDOWS.md)、[第3回指摘追跡](quality/reviews/2026-11-28-third-review.md)。以下の設計/Phase 0時点の「今回未開始」は履歴であり、現依頼の実装許可とは区別する。実API許可と安全ゲート達成は別。

状態: 基本設計ベースライン v0.5 / Phase0部分実測（2026-11-28）。[結果索引](verification/phase-0/README.md)・[総合報告](verification/phase-0/SUMMARY.md)・[第2回レビュー](quality/reviews/2026-11-28-basic-design-re-review.md)・[ADR0012](adr/0012-phase-zero-evidence-and-gates.md)。Phase1はCONDITIONAL GO、今回は未開始。「確定」は合意方針、「提案/候補」は検証状態を区別。未決は product/OPEN_ISSUES.md。

| 分類 | 正本 |
|---|---|
| 企画・原則 | [PROPOSAL](product/PROPOSAL.md)、[PRODUCT_PRINCIPLES](product/PRODUCT_PRINCIPLES.md)、[GLOSSARY](product/GLOSSARY.md) |
| 要件 | [REQUIREMENTS](product/REQUIREMENTS.md) |
| 世界法則 | [SIMULATION_RULES](simulation/SIMULATION_RULES.md)、[CONFIGURATION](simulation/CONFIGURATION.md)、[INFORMATION_BOUNDARIES](simulation/INFORMATION_BOUNDARIES.md) |
| 詳細ルール | [STATE_TRANSITIONS](simulation/STATE_TRANSITIONS.md)、[BUDGET_ACCOUNTING](simulation/BUDGET_ACCOUNTING.md)、[MEMORY_MANAGEMENT](simulation/MEMORY_MANAGEMENT.md)、[EVENT_CATALOG](simulation/EVENT_CATALOG.md) |
| UI | [SCREEN_LIST](ui/SCREEN_LIST.md)、[SCREEN_TRANSITIONS](ui/SCREEN_TRANSITIONS.md)、[UI_SPECIFICATION](ui/UI_SPECIFICATION.md)、[UX_GUIDELINES](ui/UX_GUIDELINES.md)、[HTML](ui/wireframes/index.html) |
| 安全性 | [SECURITY](design/SECURITY.md) |
| 品質 | [ACCEPTANCE_CRITERIA](quality/ACCEPTANCE_CRITERIA.md)、[SIMULATION_EVALUATION](quality/SIMULATION_EVALUATION.md) |
| 開発 | [DESIGN_TASK](development/DESIGN_TASK.md)、[RELEASE_PLAN](development/RELEASE_PLAN.md)、[ADR](adr/README.md) |

要件の意味は担当する仕様書を正本とし、企画書・ADR・画面例はその規則を上書きしない。矛盾は未決事項に追加し、解消するまで該当実装を確定しない。ワイヤーフレームの数値・人物・文章は例示である。

## 基本設計レビュー成果物（2026-11-28）

状態: 全てレビュー用提案。確定した企画方針と提案の区別は維持し、Tauriひな形・本実装は未着手。

- [アーキテクチャ](design/ARCHITECTURE.md)、[データモデル・会計原子性](design/DATA_MODEL.md)
- [LLM連携](design/LLM_INTEGRATION.md)、[プロンプト契約](design/PROMPT_SPECIFICATION.md)
- [エラー・復旧](design/ERROR_HANDLING.md)、[ZIP・復元会計](design/EXPORT_FORMAT.md)、[安全性](design/SECURITY.md)
- [状態遷移](simulation/STATE_TRANSITIONS.md)、[イベント型](simulation/EVENT_CATALOG.md)、[全画面操作仕様](ui/UI_SPECIFICATION.md)
- [テスト計画](quality/TEST_PLAN.md)、[要件対応表](quality/REQUIREMENTS_TRACEABILITY.md)
- [フェーズ別実装計画](development/IMPLEMENTATION_PLAN.md)、[依存方針](development/DEPENDENCY_POLICY.md)、[配布計画](development/RELEASE_PLAN.md)
- [未決事項・推奨理由](product/OPEN_ISSUES.md)、[今回の検証記録](quality/DESIGN_REVIEW.md)

## 改訂の正本と読み順

1. [企画v0.4](product/PROPOSAL.md)がTauri MVP/将来Web・任意同期/開始容易性の提供範囲を定める。
2. [ADR0009](adr/0009-platform-independence.md)が実行環境分離の採用判断、[要件](product/REQUIREMENTS.md)のNFR01/NFR02が検証対象を定める。Web/同期の技術候補は実装確定ではない。
3. [アーキテクチャ](design/ARCHITECTURE.md)は依存境界、[予算](simulation/BUDGET_ACCOUNTING.md)/[記憶](simulation/MEMORY_MANAGEMENT.md)は業務規則、[データ](design/DATA_MODEL.md)はSQLite保存、[ZIP](design/EXPORT_FORMAT.md)はportable形式の正本。
4. [UI仕様](ui/UI_SPECIFICATION.md)/[UX](ui/UX_GUIDELINES.md)は通常/高度設定、[HTML/PNGの版差](ui/wireframes/README.md)は参考資料の扱いを定める。キャッチコピーは「壁になって推しを愛でる。」。PNGは利用者指示で旧版のまま保持。
5. [Phase 0計画](verification/PHASE_0_PLAN.md)はMVP検証と将来調査の切分け、[実装計画](development/IMPLEMENTATION_PLAN.md)は依存/成果物/安全/移行ゲート、[追跡表](quality/REQUIREMENTS_TRACEABILITY.md)はR/NFR/ACと試験の対応。

今回もTauriひな形/アプリ本実装は追加しない。設計方針の採用と、技術検証成功/実装許可を区別する。

## 外部レビュー修正の参照

- [全14指摘の判定・対応・再レビュー](quality/reviews/2026-11-28-basic-design-review.md)
- [ADR0010: 部分精算・基本容量・承認新実行](adr/0010-budget-settlement-and-recovery.md)
- [ADR0011: 独立Markdownと可搬archive](adr/0011-portable-markdown-archive.md)

予算/記憶/接続/ZIPの正本を更新し、従来の分母加算・loopback限定・Unknown full拒否・JSON本文一体の提案は置換済み。旧作業記録/PNGは履歴として扱う。後続依頼のP0部分実測は冒頭の結果索引へ記録。
