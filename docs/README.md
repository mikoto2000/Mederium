# 設計資料索引

A/B/C0〜C5の許可された製品実装・機械検証・全PR通常merge/main回帰/専用worktree cleanupが完了しました。[全Phaseの統合報告](verification/PERFORMANCE_ENERGY_REPORT.md)、[C5全65CIと500正常Native Fake](verification/resource-diagnostics/RUN_RESULTS.md)、[性能実測と条件差](verification/resource-diagnostics/PERFORMANCE.md)、[現在のDEV入口/出力](design/DEVELOPER_TOOLS.md)。実LLM品質・全OSは未検証で、[有限Alpha計画](verification/resource-diagnostics/ALPHA_PLAN.md)は別承認と有限予算を要します。

2026-11-30の[改善管理体系改訂・全33件棚卸し](quality/IMPROVEMENT_BACKLOG_AUDIT_2026-11-30.md)。採否と対応状況の現在値は[改善バックログ](product/IMPROVEMENT_BACKLOG.md)、過去本文は[履歴専用](product/IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)。以下の設計時点main=P2/P3作業中等は履歴であり、後続PRと最新mainの証拠を優先する。

2026-11-29の追加提供：[最新UIリファレンスと適用範囲](ui/references/LATEST_REFERENCE.md)。過去の仕様と食い違う場合は依頼者の最新パッケージを優先し、提案/未決/例示と実装実績を区別する。Phase 3再開依頼により同フェーズの製品実装は継続する。実API試験の追加許可は別途必要。

方針は[2026-11-29設計改訂](development/POST_ALPHA_DESIGN_TASK.md)の**内部は豊かに。技術設定は簡単に。観察画面は推しの会話だけ。** を維持する。その設計のみの依頼後、Phase 3実装再開と限定実API試験が別途許可された。最新状況は[Phase 3実行記録](verification/phase-3/RUN_RESULTS.md)を参照。

設計調査基点main `253739c`はPhase 2だった。Phase 3は[PR #7](https://github.com/mikoto2000/Mederium/pull/7)で実装・自己管理LLMと公式計数/生成の実機検証を行い、最終CI/マージ状態も同PRで追跡する。Phase 4は[PR #12](https://github.com/mikoto2000/Mederium/pull/12)と[実行記録](verification/phase-4/RUN_RESULTS.md)で記憶・復旧・DEV最小検査を追跡する。[実装根拠と影響](development/POST_ALPHA_IMPACT.md)、[設計時点の結果](quality/POST_ALPHA_DESIGN_REVIEW.md)、[改善台帳](product/IMPROVEMENT_BACKLOG.md)。基本設計/Phase 0時点の未開始記述は履歴であり、実API許可とG1〜G6は別に判定する。

設計ベースラインv0.6。「確定」は依頼の採用方針、「提案/候補」は未承認方式、実装/実測は別。未決はproduct/OPEN_ISSUES.md。過去の[Phase 0結果](verification/phase-0/SUMMARY.md)を製品合格へ流用しない。

| 分類 | 正本 |
|---|---|
| 企画・原則 | [PROPOSAL](product/PROPOSAL.md)、[PRODUCT_PRINCIPLES](product/PRODUCT_PRINCIPLES.md)、[GLOSSARY](product/GLOSSARY.md) |
| 要件 | [REQUIREMENTS](product/REQUIREMENTS.md) |
| 世界法則 | [SIMULATION_RULES](simulation/SIMULATION_RULES.md)、[CONFIGURATION](simulation/CONFIGURATION.md)、[INFORMATION_BOUNDARIES](simulation/INFORMATION_BOUNDARIES.md) |
| 詳細ルール | [STATE_TRANSITIONS](simulation/STATE_TRANSITIONS.md)、[BUDGET_ACCOUNTING](simulation/BUDGET_ACCOUNTING.md)、[MEMORY_MANAGEMENT](simulation/MEMORY_MANAGEMENT.md)、[EVENT_CATALOG](simulation/EVENT_CATALOG.md) |
| UI | [SCREEN_LIST](ui/SCREEN_LIST.md)、[SCREEN_TRANSITIONS](ui/SCREEN_TRANSITIONS.md)、[UI_SPECIFICATION](ui/UI_SPECIFICATION.md)、[UX_GUIDELINES](ui/UX_GUIDELINES.md)、[HTML](ui/wireframes/index.html) |
| 安全性 | [SECURITY](design/SECURITY.md) |
| 品質 | [ACCEPTANCE_CRITERIA](quality/ACCEPTANCE_CRITERIA.md)、[SIMULATION_EVALUATION](quality/SIMULATION_EVALUATION.md) |
| 開発 | [開発者向けガイド](../DEVELOPMENT.md)、[DESIGN_TASK](development/DESIGN_TASK.md)、[RELEASE_PLAN](development/RELEASE_PLAN.md)、[ADR](adr/README.md) |

要件の意味は担当する仕様書を正本とし、企画書・ADR・画面例はその規則を上書きしない。矛盾は未決事項に追加し、解消するまで該当実装を確定しない。ワイヤーフレームの数値・人物・文章は例示である。

## 自由入力と記憶整理のセキュリティ

[暫定レビューと既存指摘の突合](verification/prompt-injection/SECURITY_REVIEW.md)、[Phase 3e と初回配布に向けた対応計画](verification/prompt-injection/PLAN.md)、[IMP-076](product/IMPROVEMENT_BACKLOG.md#imp-076)。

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

## 現在の設計改訂 v0.6（2026-11-29）

冒頭の基本設計/Phase 0時点の記述は履歴。今回は[POST_ALPHA_DESIGN_TASK](development/POST_ALPHA_DESIGN_TASK.md)による設計・計画・画面モック更新であり製品追加実装をしない。main=P2、P3 draft/P4未開始の[影響分析](development/POST_ALPHA_IMPACT.md)を正とし、完了後という依頼名から完了を推測しない。

- [改善バックログ](product/IMPROVEMENT_BACKLOG.md)、[採否/未決](product/OPEN_ISSUES.md)、[Phase 4.5/5計画](development/IMPLEMENTATION_PLAN.md)
- [DEV設計](design/DEVELOPER_TOOLS.md)、[trace形式](design/DIAGNOSTIC_TRACE_FORMAT.md)、[通常情報境界](simulation/INFORMATION_BOUNDARIES.md)
- [LLM/方式判定](design/LLM_INTEGRATION.md)、[default候補](simulation/CONFIGURATION.md)、[初期記憶/STATE候補](simulation/MEMORY_MANAGEMENT.md)
- [視覚方針](ui/VISUAL_DESIGN_GUIDELINES.md)、[モック/版別画像索引](ui/wireframes/README.md)、[今回レビュー/検証](quality/POST_ALPHA_DESIGN_REVIEW.md)
- [ADR0013 Accepted](adr/0013-observer-and-developer-builds.md)、[ADR0014 Proposed](adr/0014-defaults-and-capability-evidence.md)

旧O03/O04通常記憶閲覧を述べる歴史資料はADR0013で置換。現在の担当仕様とR14〜20/AC39〜44を優先する。

## Phase 4 実装の現在位置

上記のmain=P2/P3 draft/P4未開始は設計調査当時の記録。後続の明示依頼によりP3はmain `f3c28b3`へマージ済み、P4は[PR #12](https://github.com/mikoto2000/Mederium/pull/12)へ実装した。[実行記録](verification/phase-4/RUN_RESULTS.md)、[安全性レビュー](verification/phase-4/SECURITY_REVIEW.md)、[制限](verification/phase-4/LIMITATIONS.md)、[DEV手順](verification/phase-4/DEVELOPER_INSPECTOR.md)を現在の根拠とする。最終マージ/clean HEADのCIとマージ後回帰の状態は同PRと作業記録で確認する。

## Windows 通常版の説明文棚卸し

[#326 の棚卸し・文言案・回帰計画](verification/issue-326/COPY_AUDIT.md)と[全85項目の文言台帳](verification/issue-326/INVENTORY.md)。[#346 の実装候補と85項目の採否](verification/issue-346/INVENTORY.md)・[実施した検証](verification/issue-346/RUN_RESULTS.md)。

## Windows 通常版の確認・承認

[#339 の現行36件の棚卸し](verification/issue-339/INVENTORY.md)と[説明・判断導線の提案](verification/issue-339/HANDOFF.md)。観察仲間の事前承認、モデルの応答確認、観察開始など、各操作で利用者が判断する範囲を示す。

## 観察画面の公開履歴

#341 は手動検索・しおりの廃止と旧参照の互換保全を扱う。時系列の過去ページと観察仲間の出典・日誌の回帰を含む。[実装と検証](verification/issue-341/RUN_RESULTS.md)

## 通常版UIの再評価

後続依頼の[全47画面レビューと採用判断](ui/PLAYER_UI_REVIEW.md)、[R21/AC45〜47](quality/ACCEPTANCE_CRITERIA.md)、[検証記録](verification/playable-ui/RUN_RESULTS.md)、[IMP-027](product/IMPROVEMENT_BACKLOG.md)。通常版の記憶整理運用カードを撤去し、内部制御はシステムへ、診断は独立DEVへ集約する。元気は最新の明示指示により通常表示へ採用。原本と旧証跡は保全し、全47画面や次フェーズを完了扱いにしない。


## 活動・金銭分離の改訂

[依頼正本](development/BUDGET_SEPARATION_TASK.md)、[ADR0015](adr/0015-activity-and-money-separation.md)、[影響・実装テスト](development/BUDGET_SEPARATION_IMPACT.md)。R22/AC48–54/IMP-028。旧金額活動・金額上限必須の部分を置換し、履歴資料は保持する。ZIP/defaults/tutorial/trace全体の未実装は計画と区別する。


## R23の改訂

[記憶整理とモデル情報の決定事項](development/MEMORY_GUIDANCE_TASK.md)、[ADR0016](adr/0016-summary-targets-and-generation-limits.md)、[検証](verification/memory-guidance/RUN_RESULTS.md)。IMP-036は今回実装、IMP-037のPlaywrightは後続採用・未着手。


2026-12-01：[テーマ即時表示・日常の発話判断・住人アイコンの検証記録](verification/observer-polish/RUN_RESULTS.md)。R24〜R26/AC56〜AC58/IMP-038〜040。実LLM発話率/実機は未検証。


## 2026-12-01 AOD: 会話していなくても楽しめる箱庭の設計

[依頼正本](development/AMBIENT_OBSERVATION_TASK.md)、[現状調査/設計案](design/AMBIENT_OBSERVATION_DESIGN.md)、[比較・消費量評価](quality/AMBIENT_OBSERVATION_EVALUATION.md)、[実装順/候補テスト](development/AMBIENT_OBSERVATION_PLAN.md)、[静的モック](ui/wireframes/ambient-observation.html)、[設計レビュー](quality/AMBIENT_OBSERVATION_REVIEW.md)。沈黙入力除外は保留。参加政策/公開行動/情景は未採用で製品コードを変更しない。PR25の既承認decision-v2/テーマ/画像の実績を新候補の合格へ転用しない。


## 2026-12-01 IMP-032 公開行動の製品実装

[依頼](development/CURRENT_ACTIVITY_TASK.md)、[詳細設計・影響](design/CURRENT_ACTIVITY.md)、[検証](verification/current-activity/RUN_RESULTS.md)。R27/AC59〜63。AODの公開行動について今回採用・実装許可、Keep/Set候補は必須nullable currentActivityへ置換。参加政策/情景/内面/コンパクト等は未採用のまま。実LLMは呼ばない。


## 2026-12-01 モデルの確認時刻・変更項目・修正案内

[依頼](development/MODEL_CONFIRMATION_TASK.md)、[ADR0017](adr/0017-fact-scoped-model-confirmation.md)、[検証](verification/model-confirmation/RUN_RESULTS.md)。R28/AC64〜66/IMP-042。料金・能力の確認は自動時刻/変更factsに改訂し、旧来の資料期限による日数失効は撤去する。短い送信・復旧承認/予算時計保護は別で維持する。


2026-12-01: [性能・不変定義・元気/世界予算の依頼](development/PERFORMANCE_ENERGY_TASK.md)。A→B→C0〜C5の順で独立PRと検証を行う。[Phase Aログ仕様](design/PERFORMANCE_PROFILE.md)、[検証記録](verification/performance-profile/RUN_RESULTS.md)、[ADR0018](adr/0018-local-performance-profile.md)。後続の元気再設計はPhase Aの成果から完了と扱わない。


2026-12-01 Phase B: [登録済み定義](design/IMMUTABLE_DEFINITIONS.md)、[ADR0019](adr/0019-immutable-registered-definitions.md)、[実行記録](verification/immutable-definitions/RUN_RESULTS.md)。R01/AC73〜76/IMP-044。C0以後の元気・予算実装は別工程。


2026-12-01 C0: [元気・世界token契約](design/ENERGY_WORLD_TOKENS.md)、[影響分類](development/ENERGY_WORLD_TOKENS_IMPACT.md)、[C0〜C5計画](development/ENERGY_WORLD_TOKENS_PLAN.md)、[試験表](quality/ENERGY_WORLD_TOKENS_TEST_PLAN.md)、[ADR0020](adr/0020-energy-and-world-token-cap.md)。設計と未切替製品を区別する。

2026-12-02 C3a: [個別判断・原子turnとG2内部基盤](verification/resource-turn-integration/RUN_RESULTS.md)・[52項目CI manifest](verification/resource-turn-integration/CI_RESULTS.json)。PR41を通常mergeし、main回帰まで確認。製品入口のG2切替はC3b、通常UI/旧撤去はC4、診断/長時間/比較はC5の残作業。

2026-12-02 C3b-1: [Native有限Memory復旧と単一Driverの検証記録](verification/resource-product-cutover/RUN_RESULTS.md)・[52項目CI manifest](verification/resource-product-cutover/CI_RESULTS.json)。PR43を通常merge2a74927。最新headの全52項目と同tree main回帰（Rust688/UI80）が成功。製品入口切替はC3b-2へ継続しC4/C5も未完了。

2026-12-02 C3b-2進行中: [登録確認・公開DTO・G2製品切替の局所記録](verification/resource-app-cutover/RUN_RESULTS.md)。PR45 draft。登録時一回評価と停止中設定/確認、usage補完後の新隔離を検証中。製品入口の原子的切替はまだ未完了。

## 2026-12-11 会話の体験評価 ver.2

[ターン319までの最終評価](verification/CONVERSATION_EXPERIENCE_V2.md)を確定し、共通システムプロンプトの改善を正式採用した。[IMP-067](product/IMPROVEMENT_BACKLOG.md#imp-067)で採用と残存課題を追跡する。現行の仕組みでターン500まで継続観察し、長期評価に基づいて次の改善を判断する。

## 2026-12-11 自動評価ハーネス Phase 0

[現行実装の調査と基本設計](experiment-harness-phase0/README.md)。Mederium の開発者向け機能の再利用、600ターン実験の操作・観測・隔離・上限、採用済み判断とレビュー R1〜R5、後続の実装計画を記録。

[Phase 1 の実装と検証](experiment-harness-phase1/README.md)に worker の起動、厳密停止、切替、観測、復元と Phase 2 への引き継ぎを記録。

[Phase 3a-R 統合回帰](experiment-harness-phase3a-regression/README.md)に、現行の実験用製品定義、固定旧版との互換性、合成600ターンの検証を記録。

## Phase 3e-1 容量ベースの記憶モデル（設計確定）

[基本設計と評価](design/memory-capacity/README.md)。短期・長期の容量、移行、後続の実装と検証の計画。

## #198 評価基盤の限定分離

[通常版の評価・結果読取・体験採点](experiment-evaluation/README.md) · [管理下 Windows worker・正規 fork・固定合成採点の利用と保守](experiment-evaluation/MANAGED_EVALUATION.md)。固定研究資料と移行前の実験記録は既存索引から参照できます。

[案Cの設計レビュー資料](experiment-harness-phase4-option-c-design/README.md)。正規 checkpoint からの比較、現行の制約、短い Fake 試験の受入案。実装は未承認です。

## 世界の累積確定トークン消費量

現行の累積図は[通常版「利用量を振り返る」](ui/UI_SPECIFICATION.md#利用量を振り返るissue-340-先行範囲)を参照。精算 UTC と予算比率を使った旧版の [設計](design/WORLD_TOKEN_USAGE_CHART.md)、[R47](product/REQUIREMENTS.md#r47)、[AC141〜145](quality/ACCEPTANCE_CRITERIA.md#ac141-145)、[検証記録](verification/issue-242/RUN_RESULTS.md)を保全する。

[ワールドセットの設計](design/WORLD_PACKAGE_TRANSFER.md)と[第1段階の利用手順・検証](verification/issue-258/RUN_RESULTS.md)。

## 観察仲間 V1（Issue #227）

[設計](design/OBSERVATION_COMPANION.md)、[R49](product/REQUIREMENTS.md#r49)、[AC149〜157](quality/ACCEPTANCE_CRITERIA.md#ac149-157)、[検証計画と記録](verification/issue-227/RUN_RESULTS.md)。#227 の記録は、採用時の専用予算と操作承認の設計、当時の合成検証を扱う。専用予算の運用を終了した後の記録照会は [#340 の現行要件](product/REQUIREMENTS.md#issue-340-現行の利用量記録)を参照。

#315 の設定・利用量への移設と、操作ごとの承認を維持するチャット／日誌の配置変更は[検証記録](verification/issue-315/RUN_RESULTS.md)を参照。
