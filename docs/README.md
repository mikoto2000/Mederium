# 設計資料索引

状態: 初期基本設計用ベースライン v0.3（2026-11-28）。「確定」は会議で合意した方針、「提案」はレビュー対象。具体的な未決事項は product/OPEN_ISSUES.md を参照。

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
