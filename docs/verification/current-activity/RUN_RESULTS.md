# 現在の公開行動: 検証記録

2026-12-01 / IMP-032 / R27 / AC59〜63 / Windows x64 / 基点main 864e8c2。

[依頼](../../development/CURRENT_ACTIVITY_TASK.md)、[詳細設計・影響分析](../../design/CURRENT_ACTIVITY.md)。専用worktree `.worktrees/agent-current-activity`、branch `codex/agent-current-activity`。実API/ローカルLLM推論は未実施。依存追加なし、既存MIT/Apache等のlock依存を再利用する。

## TDDとテストリスト

- engine: current_activity/activity_updates未定義のRedを確認→Green。判断途中非公開、false/沈黙/落選/継続/同一snapshot、本人有効行動・他者秘密非混入。
- storage: 未実装の公開値/保存境界を追加→複数人同時更新・公開経験・沈黙・receipt再処理Green。追加の失敗注入でrollback/再開/再起動を確認する。
- contract: 必須nullable/空白/長さ/台詞括弧/型/未知key/欠落。接続確認の旧契約は独立維持。
- UI: resident-activity未表示のRed→固定領域の行動表示とHTML escape Green。実SimulationPanelによる3画面サイズのlayout回帰・画像を確認する。
- 回帰: cargo workspace / UI / fmt / Clippy /通常・DEV build/registry / docs/backlog / 安全性 / 既存local CI。

現在: 検証作業中。最終結果・PR・CI対象SHAは後続追記する。実モデルの意味的外面性/継続性/発話整合、token・長時間消費、人間のながら体験、全OSは未検証。

## 安全性・自己レビュー

通常DTOはcurrentActivityのみ追加しreason/意思/他者MEMORYを返さない。全在席判断は同じ保存値。行動を命令として解釈せず、他者・世界に強制副作用なし。既存予算予約/精算/Unknown/会計ガード/同execution自動再送禁止は維持。行動専用呼出し0、回数計上の追加0。自然言語の意味的秘密漏洩はprompt遵守に依存する残存リスクとして記録する。追加LLMによる診断/分類や無許可推論なし。

## 個別検証結果

- engine 10件、公開行動storage 6件、UI 70件成功。保存失敗triggerで公開値/履歴rollback、receipt再実行、同一値/null継続、pause/reopenを確認。旧DB migration回帰も37版へ対応。
- 最初のworkspace試験はsandbox内のローカルsocket拒否と旧fixture/移行固定値で失敗。通常権限でmock HTTPが成功し、残った新テストのWindows SQLite削除時の接続残存は既存store.closeをawaitして修正。失敗ログは作業記録へ保全。
- 実SimulationPanelを架空データでheadless Chrome検証。3通常サイズに加え12人/64文字/未設定の2サイズstressを含む5ケース成功。会話scroll/新着追従/操作領域/横溢れ/行動枠の上限を確認。指定390pxのWindows Chrome実viewportは500pxであり390 CSS px実機保証ではない。Computer Use/人間操作/全OSは未実施。

![通常観察](observation-1182.png)

[800px指定](observation-800.png)、[小ウィンドウ](observation-small.png)、[12人](observation-many.png)、[小ウィンドウ12人](observation-small-many.png)。提供原本/旧AOD画像は変更しない。

実モデルの外面性・言い換えによる変化過多・他者の反応・睡眠と発話・人格/設備整合、ながら観察の満足度、実token量は未検証。IMP-032は採用/検証中を維持し、Mock成功で完了へ変更しない。

固定2住人入力（WORLD=Garden、PLACE=Lounge、SOUL=Kind、経験なし）のUTF-8量: 旧decision-v2 1100 byte → decision-v3 2282 byte（+1182）。新入力はRust request実生成でも2,282 byteを確認。token換算ではなく文字列量であり、token課金はモデル別の実usageで扱う。100ターンMockシナリオで行動変更が要約入力に入ること、退席/人格編集/記憶保全/復旧/再起動の既存テスト2件も成功。

PRは[#28](https://github.com/mikoto2000/Mederium/pull/28)。差分自己レビューでrequestの同一内容のif/elseを見つけて簡素化。初回clean HEAD 98b6e7dのCIは実行途中で明示中断し、成功扱いしない。外部レビュー投稿/未解決threadは照会時0件。通常版・DEV分離、保存receipt、会計と公開の分離を確認。独立した第三者レビューは未実施。最終HEADで全ローカルCIを再実行する。

## 最終コード検証・レビュー

コードHEAD `c36debedec31127fe9d27905f9ff8ed59ee94efd`の`scripts/local_ci.ps1`全41項目が成功。集計は作業領域の`.workflow-state/current-activity-ci-final/summary.json`。workspace/通常・DEVのdebugとrelease/registry/Clippy/画像付き観察と予算・記憶のブラウザー/ローカルTLS/native mock/文書/安全性の全検査を含む。実LLM推論ではない。native turn fixture 4件も成功し、新しい判断契約で既存予約・精算・公開を確認。

GitHub ActionsのDocumentation/Product Foundationは照会時disabled_manuallyで、再有効化しない。既存のローカルCI後マージ運用に従う。保護/ルールAPIはプラン制限403で詳細を取得できず、通常merge APIの保護判定は迂回しない。PR review/threadは照会時0件。設計・コード・安全性の自己レビュー済み、独立第三者レビューは未実施。

最終追記は文書と検証画像のみ。コード・テスト・lockfileが上記CI対象から変わらないことをgit diffで照合し、文書/バックログ/候補設計契約/whitespaceを再検証する。PR最終head、マージSHA、マージ後main回帰、worktree清掃の実状態は[PR #28](https://github.com/mikoto2000/Mederium/pull/28)とローカル作業記録に残す。未実施の体験評価を完了へ置換しない。

500px実viewportと同幅の画像を小ウィンドウ証拠へ採用。指定390px時のテスト結果と500px実viewportという制限は保持し、390 CSS pxの合格とは呼ばない。

## 人間によるAlpha比較評価（未実施）

1. 推論なしの段階では、通常3人/12人・未設定・64文字・静かな時間のfixtureと新旧画面を比較し、行動の読み取り、会話への圧迫、別作業から戻ったときの把握を確認する。
2. 実モデル段階は別途明示許可と有限予算を設定してから実施。同じWORLD/PLACE/SOUL・初期記憶・モデル設定・元気/参加政策・間隔を持つ分離データを用い、PR27以前のbaselineとIMP-032採用版を比較する。実利用DBの上書き・既存Unknownの解除はしない。現行参加抽選の効果をIMP-032の効果へ混同しない。
3. 同じ長さの観察時間/有限ターンで、存在感、人格らしさ、継続の自然さ、他者の行動由来の自発的会話、ふと見た楽しさ、表示の邪魔さを記録する。発話率や行動変更数の最大化を合格条件にしない。内面の直接記載、他者の行動確定、場所と矛盾する設備、眠ったままの長文発話、無意味な言い換えを別途記録する。
4. 判断/発話/記憶整理ごとの実call数・入出力usage・既知費用とUnknown件数・停止原因を別々に比較する。行動専用callは0だが、入力増加や変更経験が既存の記憶整理を早め、間接的に要約call/計数を増やす可能性は評価する。UTF-8増加量をtoken・料金へ一律換算しない。
5. 人間の体験評価と実モデルの外面性/発話整合・長時間消費が未実施のため、機能実装の完了とIMP-032の受け入れ完了を分離し、採用/検証中を維持する。

## コミット

- aa839e3: 純粋engineの公開行動と独立確定
- 7c0fbfa: 契約・保存・経験/記憶投影
- 98b6e7d: 観察画面・要求/AC・検証画像
- c36debe: プロンプト選択の整理、不在/予算切れ在席の境界検証
- 最終文書追記commitはPR履歴を参照。

## 更新ドキュメント一覧

- [README.md](../../../README.md)
- [docs/README.md](../../README.md)
- [docs/design/ARCHITECTURE.md](../../design/ARCHITECTURE.md)
- [docs/design/CURRENT_ACTIVITY.md](../../design/CURRENT_ACTIVITY.md)
- [docs/design/DATA_MODEL.md](../../design/DATA_MODEL.md)
- [docs/design/DEVELOPER_TOOLS.md](../../design/DEVELOPER_TOOLS.md)
- [docs/design/DIAGNOSTIC_TRACE_FORMAT.md](../../design/DIAGNOSTIC_TRACE_FORMAT.md)
- [docs/design/EXPORT_FORMAT.md](../../design/EXPORT_FORMAT.md)
- [docs/design/LLM_INTEGRATION.md](../../design/LLM_INTEGRATION.md)
- [docs/design/PROMPT_SPECIFICATION.md](../../design/PROMPT_SPECIFICATION.md)
- [docs/design/decision-current-activity-v3.schema.json](../../design/decision-current-activity-v3.schema.json)
- [docs/development/CURRENT_ACTIVITY_TASK.md](../../development/CURRENT_ACTIVITY_TASK.md)
- [docs/development/IMPLEMENTATION_PLAN.md](../../development/IMPLEMENTATION_PLAN.md)
- [docs/product/GLOSSARY.md](../../product/GLOSSARY.md)
- [docs/product/IMPROVEMENT_BACKLOG.md](../../product/IMPROVEMENT_BACKLOG.md)
- [docs/product/OPEN_ISSUES.md](../../product/OPEN_ISSUES.md)
- [docs/product/PRODUCT_PRINCIPLES.md](../../product/PRODUCT_PRINCIPLES.md)
- [docs/product/REQUIREMENTS.md](../../product/REQUIREMENTS.md)
- [docs/quality/ACCEPTANCE_CRITERIA.md](../../quality/ACCEPTANCE_CRITERIA.md)
- [docs/quality/REQUIREMENTS_TRACEABILITY.md](../../quality/REQUIREMENTS_TRACEABILITY.md)
- [docs/quality/SIMULATION_EVALUATION.md](../../quality/SIMULATION_EVALUATION.md)
- [docs/quality/TEST_PLAN.md](../../quality/TEST_PLAN.md)
- [docs/simulation/EVENT_CATALOG.md](../../simulation/EVENT_CATALOG.md)
- [docs/simulation/INFORMATION_BOUNDARIES.md](../../simulation/INFORMATION_BOUNDARIES.md)
- [docs/simulation/MEMORY_MANAGEMENT.md](../../simulation/MEMORY_MANAGEMENT.md)
- [docs/simulation/SIMULATION_RULES.md](../../simulation/SIMULATION_RULES.md)
- [docs/simulation/STATE_TRANSITIONS.md](../../simulation/STATE_TRANSITIONS.md)
- [docs/ui/SCREEN_LIST.md](../../ui/SCREEN_LIST.md)
- [docs/ui/UI_SPECIFICATION.md](../../ui/UI_SPECIFICATION.md)
- [docs/ui/UX_GUIDELINES.md](../../ui/UX_GUIDELINES.md)
- [docs/ui/wireframes/README.md](../../ui/wireframes/README.md)
- [docs/ui/wireframes/current-activity.html](../../ui/wireframes/current-activity.html)
- [docs/verification/current-activity/RUN_RESULTS.md](../../verification/current-activity/RUN_RESULTS.md)
