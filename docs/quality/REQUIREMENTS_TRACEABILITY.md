# 要件・受け入れ基準の追跡

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。R29/AC77〜82→C1 ledger、R30/AC83〜87→C2 energy、R31/AC88〜89→C3 engine/native、R32/AC90〜94→C3/C4/C5 UI/世代/diag/統合。IMP026/031は043へ統合。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

2026-11-30: [全33件棚卸し](IMPROVEMENT_BACKLOG_AUDIT_2026-11-30.md)で最終main `b66f593`（当初c368e5c後の並行更新を含む）、PR/merge/検証記録を再照合した。項目ごとの現在の採否/対応状況は[改善バックログ](../product/IMPROVEMENT_BACKLOG.md)を正本とする。下表はR/AC/証拠の対応であり、一部条件の検証をAC全体/phase全体の達成とはしない。

## Alpha追加追跡

| 要件 | AC | 対象 | 試験 | 実測 |
|---|---|---|---|---|
| R11 | AC32 | P2のmock観察最小UI | T02/03/06/09 | 各phaseのverificationで判定 |
| R08 | AC33 | P3のPlayable Alpha | T02〜07/09、C36 | 実装と実接続を分離 |
| R06 | AC34 | P4のMemory Alpha | T01〜06/09、C37/38 | 人間による体験評価は別 |

Phase 2のR02/R03/R04/R07/R10・AC02/03/04/07/10/27/28/32の進捗は[実行記録](../verification/phase-2/RUN_RESULTS.md)へ追記する。固定mockの実画面確認と純粋/SQLite/IPC回帰は、実OSスリープのG2・実LLMのAC33・記憶圧縮のAC34の達成とは分ける。[手動試験](../verification/phase-2/MANUAL_WINDOWS.md)と[自己セキュリティレビュー](../verification/phase-2/SECURITY_REVIEW.md)を併記する。

M-11はP5/C27、M-12はP1/3/C36、M-13/14はP4/C37/38へ割当。過去の「未実施」は設計時点の記録であり、後続の実測を上書きしない。

状態: 2026-11-28 設計対応。R01〜R13/AC01〜AC13は維持し、NFR01/NFR02とAC14/AC15を追加。全行のテスト実績は未実施。試験IDは [TEST_PLAN](TEST_PLAN.md)、Pは [IMPLEMENTATION_PLAN](../development/IMPLEMENTATION_PLAN.md)。

| 要件 | AC | 主な根拠 | 設計 | 検証 | フェーズ |
|---|---|---|---|---|---|
| R01 | AC01 | CONFIGURATION、examples | DATA_MODEL、UI_SPECIFICATION | T01/03/06 C12 | P1/5 |
| R02 | AC02 | SIMULATION_RULES | ARCHITECTURE、STATE_TRANSITIONS | T02/09 C01/02 | P0/2/6 |
| R03 | AC03 | SIMULATION_RULES | ARCHITECTURE、PROMPT_SPECIFICATION | T01/02 C02 | P2 |
| R04 | AC04 | SIMULATION_RULES、EVENT_CATALOG | DATA_MODEL、UI_SPECIFICATION | T02/03 C08/09 | P2/5 |
| R05 | AC05 | BUDGET_ACCOUNTING | DATA_MODEL、LLM_INTEGRATION、ERROR_HANDLING | T01〜04 C03〜05/10 | P1/3 |
| R06 | AC06 | MEMORY_MANAGEMENT | LLM_INTEGRATION、DATA_MODEL | T02/03/05 C06/07 | P4 |
| R07 | AC07 | INFORMATION_BOUNDARIES | PROMPT_SPECIFICATION、EVENT_CATALOG | T05 C08/11 | P1/2/4 |
| R08 | AC08 | CONFIGURATION | LLM_INTEGRATION | T04/09 | P0/1 |
| R09 | AC09 | SECURITY | ARCHITECTURE、SECURITY、EXPORT_FORMAT | T04/07/08/09 C11 | P0/1/5/6 |
| R10 | AC10 | STATE_TRANSITIONS、SECURITY | DATA_MODEL、ERROR_HANDLING、EXPORT_FORMAT | T03/08/09 C09/10 | P1/5/6 |
| R11 | AC11 | SCREEN_LIST/TRANSITIONS、HTML | UI_SPECIFICATION | T06/09 C12 | P5/6 |
| R12 | AC12 | RELEASE_PLAN、ADR0001/0002 | DEPENDENCY_POLICY、RELEASE_PLAN | T09/10 | P0/6 |
| R13 | AC13 | AGENTS、UX_GUIDELINES | TEST_PLAN、UI_SPECIFICATION | T01〜10 C11/12 | 全P |
| NFR01 | AC14 | 改訂依頼、ADR0009 | ARCHITECTURE、DATA_MODEL、EXPORT_FORMAT、SECURITY | T12 C13/15、V08 | P0/1/5/6 |
| NFR02 | AC15 | PROPOSAL、PRODUCT_PRINCIPLES | UI_SPECIFICATION、UX_GUIDELINES | T06/09 C14、V09 | P1/5/6 |

公開全履歴保持はR10、本人経験限定入力はR07で別々に検証する。通常回帰の課金禁止はR13、初回開始前の有料呼出し禁止はR08/R09。費用表示が推定であることはR05/UIで確認する。

R09／AC09（資格情報境界）と NFR01／AC14（OS 差の隔離）の #130 での検証は、対象別の型検査、合成回帰、OS ストア・WebView の実機検証をそれぞれ追跡する。通常版の OS 対応判定は C35 と G6 に従う。 [受入結果](../verification/issue-130/RUN_RESULTS.md)

未決事項の影響: Q03→R12、Q04/Q05→R01/R11、Q06/Q07/Q15/Q16/Q18→R05/R08/R10、Q08/Q19→R06、Q09/Q10/Q12/Q13/Q17→R02/R03/R07、Q11→R01/R10/R11、Q14→全技術、Q20→R10、Q21→R08/R09、Q22→R05/R06。採否と検証結果をOPEN_ISSUESに追記するまで要件確定と混同しない。

Q23〜Q25→NFR01/R08/R10、Q26→R08/R09、Q27/Q28→将来構想（MVP実装要件ではない）、Q29→NFR02、Q30→NFR01/R10。将来F01〜F06をMVP受け入れ完了の必須条件にしない。

## 外部レビュー追加追跡

| 要件 | AC | 指摘 | 正本設計 | 試験 | Phase |
|---|---|---|---|---|---|
| R08 | AC16 | H-01 | SECURITY/LLM_INTEGRATION | C16 V10 | P0/1/5 |
| R08 | AC17 | H-03/M-07 | LLM_INTEGRATION/CONFIGURATION | C18/29 V02/10 | P0/1/5 |
| R05 | AC18 | H-05 | BUDGET_ACCOUNTING/DATA_MODEL/STATE_TRANSITIONS | C20 V03/12 | P1/3 |
| R05 | AC19 | H-06 | BUDGET_ACCOUNTING/ADR0010 | C21 V03 | P3 |
| R06 | AC20 | H-04 | MEMORY_MANAGEMENT/PROMPT_SPECIFICATION | C19 V11 | P4 |
| R06 | AC21 | H-07 | MEMORY_MANAGEMENT/ERROR_HANDLING | C22 V11 | P4/5 |
| R07 | AC22 | M-01 | INFORMATION_BOUNDARIES/EVENT_CATALOG | C23 V11 | P1/4 |
| R10 | AC23 | M-04/M-05 | EXPORT_FORMAT/ADR0011 | C26/27 V12 | P5 |
| R01 | AC24 | M-02 | DATA_MODEL/ARCHITECTURE | C24 V12 | P1/2/5 |
| R11 | AC25 | M-03 | UI_SPECIFICATION/BUDGET_ACCOUNTING | C25 V09 | P3/5 |
| R05 | AC26 | M-06 | BUDGET_ACCOUNTING/ERROR_HANDLING | C28 V03 | P2/3 |

H-02はR08/R13/AC13、C17とPHASE_0_PLANの専用有料probeゲートに対応。通常回帰課金なしは不変。R09/AC09、R10/AC10、NFR01/AC14、NFR02/AC15も新境界/復元/UIに横断適用する。後続依頼でV01〜V12の隔離probeを部分実測した。[結果索引](../verification/phase-0/README.md)を参照。製品統合試験/実LLMは未実施。C35はNFR01/R09・AC14/09の段階解放gateを検証する。

## 第2回レビュー

| 要件 | AC | ケース | Phase0 |
|---|---|---|---|
| R02 | AC27 | C30 | V03/V05/V09/V12 |
| R09 | AC28 | C31 | V03/V05/V09/V12 |
| R05 | AC29 | C32 | V03/V05/V09/V12 |
| R05 | AC30 | C33 | V03/V05/V09/V12 |
| NFR02 | AC31 | C34 | V03/V05/V09/V12 |

## v0.6 改訂追跡

| 要件 | AC | IMP | 正本/判断 | 試験 | 実装フェーズ/実績 |
|---|---|---|---|---|---|
| R14 | AC39 | 003/004 | INFORMATION_BOUNDARIES、ADR0013 | C39/C46 | P3/P4/通常UIへ前倒し。normal DTO/IPCとMEMORY非投影、PR7/12/13 |
| R15 | AC39/AC44 | 005/006/007 | DEVELOPER_TOOLS、DIAGNOSTIC_TRACE_FORMAT、ADR0013 | C39/C45 | P4独立最小DEV/PR20診断。全debug・自動ファイル出力は別範囲（台帳参照） |
| R16 | AC39/AC46 | 013〜018 | UI_SPECIFICATION、VISUAL_DESIGN_GUIDELINES | C46 | P3/通常UIの限定意匠・封筒・管理。親UI候補/全P5と区別、PR7/13〜20 |
| R17 | AC40/AC41 | 020/022〜026 | LLM_INTEGRATION、CONFIGURATION、ADR0014 Proposed/ADR0015 | C40〜42 | 接続/判定/個別安全制約はPR7/20。default継承等の未決は台帳参照 |
| R18 | AC40 | 021 | BUDGET_ACCOUNTING、CONFIGURATION、ADR0014 Proposed/ADR0015 | C40 | Requests/Tokensの影響設計。固定初期値と作成templateを区別（台帳参照） |
| R19 | AC42 | 001/002 | STATE_TRANSITIONS、Q48 | C43 | 4.5Dの候補。採否/実装根拠は台帳参照 |
| R20/R01 | AC43 | 008〜010/019 | MEMORY_MANAGEMENT、PROMPT_SPECIFICATION、Q46 | C44 | P4の圧縮基盤/WORLD投影とseed/STATE/日常品質の候補を区別。011/012は保留候補で専用AC未採番（台帳参照） |
| R15/R13 | AC44 | 005〜007 | DEVELOPER_TOOLS | C45 | P4の分離/read-only検証は部分証拠。全trace異常/同一fake比較/対象OSの条件を含まない |

依頼原文§35→C46/モック索引、§36→POST_ALPHA_IMPACT、§37.1〜8→C39〜46、§38→Q51、§39→本PR記録。旧AC34/AC23の内部閲覧はDEVに限定、元の圧縮/復旧試験を削除しない。

## Phase 4 実装追跡

| 対象 | 製品検証 | 根拠 |
|---|---|---|
| R06/R07、AC06/07/34、C37/C38、M-13/M-14 | floor/Unicode/本人経験/分割・統合/有限性/原子head/再起動 | domain memory_rules、desktop memory_storage、[実行記録](../verification/phase-4/RUN_RESULTS.md) |
| R08、AC09/10 | Summary本人予約、旧Unknown/遅延旧fee、新ID・明示有限継続、電源/価格境界 | native memory / localhost counted TLS / driver recovery |
| R14、AC39、IMP-003/004 | 通常の本文非投影、M07/D10 metadataと確認操作 | frontend40 / normal IPC / Windows GUI |
| R15、AC39、IMP-005/006 | 独立DEVのread-only記憶検査、通常版除外 | readonly DB / registry / separate bundles / Debug+Release build matrix |

AC44の全JSONL/trace・3OS・実LLM品質をこの限定実装の合格へ含めない。[制限](../verification/phase-4/LIMITATIONS.md)と[安全性レビュー](../verification/phase-4/SECURITY_REVIEW.md)。

## 後続の通常版UI改善

| 要件 | 受け入れ条件 | 実装/検証の対応 |
|---|---|---|
| R06/R14/R15/R21 | AC45 | memory/playerの投影/上限入力拒否、memory recovery既存回帰、[通常記憶UIテスト](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/memory.test.mjs)、独立DEVのreadonly/現在世代上限検査 |
| R08/R16/NFR02 | AC46 | モデル登録/metadata/許可経路GET、通常Startのlocalhost陽性/同IDreceipt、[画面境界テスト](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/player-ui.test.mjs)、[モデル入力検証](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/model-registration.test.mjs)、GUI |
| R14/R16 | AC47 | native予算からの元気、AgentViewの処理段階非公開、EnergyBadge/管理/観察テスト |

採否は[全47画面レビュー](../ui/PLAYER_UI_REVIEW.md)、[実行記録](../verification/playable-ui/RUN_RESULTS.md)、[PR #13](https://github.com/mikoto2000/Mederium/pull/13)。元気の旧未決/非表示は最新の公開指示で置換し、記憶本文や気分の公開には広げない。

R08/R16/R17/NFR02・AC46/111/112。IMP-017 [#163](https://github.com/mikoto2000/Mederium/issues/163) の共通準備案内、モデル別の Native 準備状態、対象ダイアログと保存後の復帰を検証する。[初期設定導線の検証](../verification/initial-preparation/RUN_RESULTS.md)。

R02・AC02/AC27/AC82。通常版の新規DBと正常停止後の `Stopped`、観察中断からの `Paused` を起動時の登録済み IPC で検証する。初回の明示評価と起動時の追加送信0件を照合する。[#212 の実行記録](../verification/startup-lifecycle/RUN_RESULTS.md)

R08/R16/NFR02・AC46の無効開始案内: `disabled_player_control_explains_the_canonical_gate_without_dispatch` と `ui/tests/simulation.test.mjs` が同一snapshotの理由、操作領域内の案内・設定導線・待機/会計確認・準備完了時の非表示を検証する。[開始案内検証](../verification/start-guidance/RUN_RESULTS.md)。

R08/R16/NFR02・AC46: native PlaySetupIssueの対象ID、SetupFocus/PlaySetupPanelのモデル別移動/強調、nativeと共有する予算scope診断。R08/AC26: budget_clockとbudget_calendar_storageの同一期間再起動・旧保留・rollback・異常保持。[項目別案内の記録](../verification/setup-destinations/RUN_RESULTS.md)。

R08/R16/NFR02・AC46: `ui/tests/budget-editor-save.test.mjs`で同一revisionの繰返し方式変更・容量編集の口座保持・問題解消時の強調解除/別住人の識別を検証する。[保存修正](../verification/budget-editor-save/RUN_RESULTS.md)。


## 活動・金銭分離の追跡

| 要件 | AC | 設計・実装 | 試験・状態 |
|---|---|---|---|
| R05/R22 | AC48 | ADR0015、domain budget/plan、activity DTO | budget_separation、activity_budget_management、UI budget |
| R08/R09/R22 | AC49 | money_policy、frozen binding、5口座経路 | money_policy、uncapped_inference、既存dispatch/guard回帰 |
| R08/R22 | AC50 | connection_methods、native gateway/purpose | native fixtures、response_contract、counted native試験 |
| R05/R22 | AC51 | fee_facts、adapter parser、reconciliation | 混在料金/履歴凍結/訂正、UI明細 |
| R10/R22 | AC52 | migration0036、catchup、portable ZIP設計改訂 | schema35 fixture、旧Unknown保持、P5 ZIPは未実装 |
| R17/R18/R22 | AC53 | BudgetPanel/MoneyPolicyPanel、defaults/tutorial計画 | UI/GUI、未実装全体と区別 |
| R07/R15/R22 | AC54 | 独立memory-inspector、normal非公開 | read-only、normal/DEV build boundaries |

実施結果は[影響分析](../development/BUDGET_SEPARATION_IMPACT.md)と検証記録へ。実APIの成功や全OS合格を推測しない。


## R23 / AC55 / IMP-036

Domainの半量目標・有限上限はmemory_rules、出力枠分離/非短縮要約/原記憶保全はmemory_storage、通知の閉じた分類・世代分離はmemory::player::tests、文言/説明の関連付けはUI memory/model-registration、実React/CSSの導線はtest:memory-uiで検証する。[検証記録](../verification/memory-guidance/RUN_RESULTS.md)。PlaywrightはIMP-037の後続採用・未着手であり今回の実績ではない。


IMP-073は[記憶整理プロンプト契約](../design/MEMORY_SUMMARY_PROMPT.md)、`memory::commit::resource_coverage_tests` の v2 ワイヤ固定、`generation2::memory_tests` の計数・生成・会計、`memory::resource_recovery::tests` の承認付き継続・再計画で追跡する。生成品質と処理時間の検証は[後続Alpha評価](SIMULATION_EVALUATION.md#記憶整理プロンプトの比較評価-imp-073)に残す。

## R24〜R26 / AC56〜58

| 要求 | 受入 | 主な検証 |
|---|---|---|
| R24 | AC56 | turn_storageの受理→適用→公開・冪等、UI simulation/serviceの即時テーマ・上部正常保留除外 |
| R25 | AC57 | inference_bindingのdecision-v2契約、driverの現行方針入力、既存domain/engine抽選・沈黙・予算回帰 |
| R26 | AC58 | avatarの容量/形式/metadata除去/CAS/再起動、UI avatar、test:layoutのPNG/JPEG変換・発話左・追尾 |

[実行記録](../verification/observer-polish/RUN_RESULTS.md)。Computer Use/実LLMなし、実モデルの発話率は未評価。


## AOD候補の対応（製品未採用）

| 候補 | 親IMP | テスト案 | 状態 |
|---|---|---|---|
| AOD-R01 | IMP-031 | AOD-C01〜03 | 設計案のみ、現行抽選/予約は不変 |
| AOD-R02/03 | IMP-032 | AOD-C04〜14/18 | 新契約/保存/投影は未実装 |
| AOD-R04 | IMP-029 | AOD-C15 | [#278 専用ブランチの実装・受入証拠](../verification/scene-introduction/RUN_RESULTS.md) |
| AOD-R05 | IMP-006/007 | AOD-C17 | Memory Inspector以外の不足を整理、writer未実装 |
| AOD-R06 | IMP-032/033 | AOD-C16 | 静的モックのみ、コンパクト版未採用 |

正常沈黙の入力除外は保留（IMP-030）。R24〜26/AC56〜58の既実装/検証結果と、新候補の未実装を区別する。[設計レビュー](AMBIENT_OBSERVATION_REVIEW.md)。


## R27 / IMP-032 追加追跡

| 要求 | AC | 実装・テスト | 証拠 |
|---|---|---|---|
| R27 | AC59/60 | engine turn_machine / purpose_contract / turn_storage | [検証](../verification/current-activity/RUN_RESULTS.md) |
| R27/R09/R14/R15 | AC61/62 | memory allowlist / migration0037 / turn_storage / DEV build | [設計・安全性](../design/CURRENT_ACTIVITY.md) |
| R27/R16 | AC63 | SimulationPanel / simulation.test / observation layout | [画面](../verification/current-activity/RUN_RESULTS.md) |


## R28の追跡

| 要求 | AC | 実装・試験 | 証拠 |
|---|---|---|---|
| R28/R08/R17 | AC64 | model_contract / model_contract_storage / migration0038、legacy DB・receipt試験 | [検証](../verification/model-confirmation/RUN_RESULTS.md) |
| R28/R22 | AC65 | native confirmation facts/review、scoped_reconfirmation | [ADR0017](../adr/0017-fact-scoped-model-confirmation.md) |
| R28/R16 | AC66 | ModelContractPanel / modelContractMessages / play_setup / native IPC / browser fixture | [検証](../verification/model-confirmation/RUN_RESULTS.md) |

## 話者ラベル混入修正の追跡

| 要求 | AC | 実装・試験 | 証拠 |
|---|---|---|---|
| R03/R10/R11 | AC67 | TurnMachine::finish_utterance / inference_binding prompt / turn_machine / turn_storage | [TDD・検証](../verification/dialogue-speaker/RUN_RESULTS.md) |

| 要求 | AC | 実装・試験 | 証拠 |
|---|---|---|---|
| R08/R17/R22 | AC68 | connection_methods / driver connection_tests localhost fixture | [TDD・検証](../verification/dialogue-speaker/RUN_RESULTS.md) |

## 沈黙表示集約の追跡

| 要求 | AC | 実装・試験 | 証拠 |
|---|---|---|---|
| R11/R16 | AC69 | observationTimeline / SimulationPanel / silenceDisplay.test / observation-scroll fixture | [UI仕様](../ui/UI_SPECIFICATION.md)、[検証](../verification/silence-display/RUN_RESULTS.md) |


| 要求 | AC | 実装/検証 |
|---|---|---|
| R15 / IMP-041 | AC70〜72 | [#173 追補の検証](../verification/performance-profile/ISSUE_173.md)、[ログ契約](../design/PERFORMANCE_PROFILE.md)、profile unit/環境subprocess/Fake turn、[結果](../verification/performance-profile/RUN_RESULTS.md) |


## R01の後続改訂

IMP-044 / ADR0019 / AC73〜76 → domain configuration、desktop catalog/management/migration0039、AppのWorldEditor/AgentEditor/SampleEditor、immutable_definitions integration/実IPC/UI80件/Chromium4条件。[実行証跡](../verification/immutable-definitions/RUN_RESULTS.md)。


## C5 R15/R29〜32・AC93〜94の実証と最終CI

[実装/局所結果](../verification/resource-diagnostics/RUN_RESULTS.md)、[500正常turn/回復1500/care50](../verification/resource-diagnostics/LONG_RUN.json)、[コード118369bの有限性能正本](../verification/resource-diagnostics/PERFORMANCE.md)、[実行しない有限Alpha計画](../verification/resource-diagnostics/ALPHA_PLAN.md)。実Native pipelineを生I/OだけFakeにして、追加LLM/GameClock/RNGなし・ON/OFF/実worker書込失敗の不変性、Unknown/失敗終端、モデルrevision/期間/明示停止、短い所有OS資格情報echo除外を検証する。通常/診断/InspectorのDebug・Releaseと型/IPC/実binary分離を、従来回帰を含む65項目の最終CIへ組み込む。

合格の現在値は最終CI対象SHAとmain回帰/cleanupを[記録](../verification/resource-diagnostics/RUN_RESULTS.md)で確認し、局所試験を未実施の最終CIや全ACの合格へ読み替えない。全員不足後の活動再開はturn番号で照合し、Unknown/欠損/過去理由を現在状態や0から推測補完しない。実LLM品質・自然な生活リズム・全OS/配布GUIは未検証。

## IMP-048 後継仕様

R33 / AC95〜100 は [ADR0021](../adr/0021-postpaid-world-token-cap.md) に対応する。AC95 は通常版の HTTP 統合、AC96〜98 は台帳・実行境界、AC99 は既存規則と安全性、AC100 は移行と固定 SHA の全体回帰で確認する。旧 G2 の試験結果は新仕様の証跡に転用しない。

## 定義訂正（R34 / AC101〜104）

[ADR0022](../adr/0022-stopped-definition-correction.md) がADR0019の本文不変性を置換する。AC101は通常UI、AC102はdriver・カタログの境界、AC103は移行、AC104はFake推論と永続データ比較で検証する。証跡と残作業は[改善バックログ](../product/IMPROVEMENT_BACKLOG.md)のIMP-049へ記録する。

## 公開発話による元気消費（R35 / AC105〜108）

[ADR0023](../adr/0023-public-speech-energy.md) と [Issue #73](https://github.com/mikoto2000/Mederium/issues/73) に対応する。AC105・108はローカル計数とドメインの調整試験、AC106は公開確定と再処理のSQLite試験、AC107は既存データ・世界口座・結果保全の回帰を対象とする。統合の判定は[改善バックログ](../product/IMPROVEMENT_BACKLOG.md#imp-062)で追跡する。

## 通常版 v3（R16 / AC46・90・109・110）

箱庭の世界→場と画面遷移は Chromium の navigation、利用量の比較表・内訳は usage、会話欄・公開状態と秒表示は observe の各操作試験で確認する。Native の予定・進行中・停止系の読み取りは resource_driver の scheduler_contracts で検証する。採用と統合状態は [改善台帳](../product/IMPROVEMENT_BACKLOG.md#imp-056) と [PR #85](https://github.com/mikoto2000/Mederium/pull/85) で追跡する。

安全性レビューでは、世界・場の定義を React のテキストとして描画し、在席者と利用実績は既存の公開投影から取得することを確認した。残時間と進行中の区分だけを既存 snapshot に追加する。表示更新による推論・再送・資格情報参照はなく、依存追加は0件。実プロバイダーや他OS実機での検証は今回の対象外。

## R42 / AC123 / [IMP-059](../product/IMPROVEMENT_BACKLOG.md#imp-059)

[設定本文の保存と送信境界](../design/IMMUTABLE_DEFINITIONS.md)。Chromium の setup、generation2 の long_definitions_round_trip、stamina_contract、resource_binding・transport・Fake wire の definition_capacity、記憶整理の h1_contracts、既存の停止中訂正・利用実績回帰で追跡する。


## R44 / AC128〜131 / [IMP-099](../product/IMPROVEMENT_BACKLOG.md#imp-099)

[#257](https://github.com/mikoto2000/Mederium/issues/257) の受入条件と設定変更・終了確認・精算・停止の境界は[設計](../design/OBSERVATION_GENERATION_RETRY_DESIGN.md)に従う。[#257 の検証記録](../verification/issue-257/RUN_RESULTS.md)に受入ごとの証拠を記録する。[#216 の検証記録](../verification/normal-turn-generation-retry/RUN_RESULTS.md)は旧一回枠の証拠として参照できる。

## タスクトレイ常駐（R45 / AC132〜136 / IMP-096・IMP-100）

[R45](../product/REQUIREMENTS.md#r45) と [AC132〜136](ACCEPTANCE_CRITERIA.md#ac132-136) の検証入口は [Windows 隔離 Fake の証拠計画](../design/WINDOWS_OBSERVATION_TRAY.md#windows-隔離-fake-の証拠計画)。AC132 は実機操作・時刻 Fake、AC133 は Native 投影と UI 照合、AC134 は競合・失敗注入と隔離DBの再起動、AC135 は R43 回帰・OS通知・情報境界、AC136 は既存回帰・ビルド・依存・文書で確認する。実行結果と未確認事項は [検証記録](../verification/observation-tray/RUN_RESULTS.md)、採否と対応状況は [IMP-096](../product/IMPROVEMENT_BACKLOG.md#imp-096) を参照。

[IMP-100](../product/IMPROVEMENT_BACKLOG.md#imp-100) の確認表示・設定復元は AC132、取消と格納・設定保存の障害は AC134、観察と通知は AC132・AC134・AC135、権限と関連回帰は AC136 で追跡する。[Issue #290 の検証記録](../verification/issue-290/RUN_RESULTS.md)

小サイズ専用アイコンの受け入れは [#284 の検証記録](../verification/windows-small-icons/RUN_RESULTS.md) を参照。トレイ投影・格納・復帰・終了・情報境界の回帰は R45／AC132〜136、停止通知の回帰は [R43／AC124〜127](ACCEPTANCE_CRITERIA.md#ac124-127) で追跡する。

## 複数世界と場（R46 / AC137〜140 / Issue #228）

[R46](../product/REQUIREMENTS.md#r46) と [AC137〜140](ACCEPTANCE_CRITERIA.md#ac137-140) は [共有設計](../design/RESIDENT_TRANSFER_IMPLEMENTATION.md) と [隔離検証](../verification/issue-228/RUN_RESULTS.md) で追跡する。R45 と AC132〜136 はタスクトレイ常駐の契約に対応する。世界の切替後も場別のトレイ投影と R44 の Unknown 復旧を確認する。

## 世界の累積確定トークン消費量（R47 / AC141〜145 / IMP-098）

精算 UTC・予算比率に関する以下の検証は #340 前の図に対応する。現行図は [340-D2〜D4](ACCEPTANCE_CRITERIA.md#issue-340-利用量読取りの先行範囲) で追跡する。

[R47](../product/REQUIREMENTS.md#r47) と [AC141〜145](ACCEPTANCE_CRITERIA.md#ac141-145) の根拠は [設計](../design/WORLD_TOKEN_USAGE_CHART.md) と [検証記録](../verification/issue-242/RUN_RESULTS.md) を参照。

| 受け入れ条件 | 検証入口 |
|---|---|
| AC141 | UI の数量軸・率・超過の単体試験、合成 Playwright |
| AC142 | 通常世界口座の精算・訂正・更新を使う resource_execution_storage、SQLite の世界・期間照合、遅延 IPC を使う合成 Playwright |
| AC143 | world_usage_chart の集約・異常・索引試験、隔離した長期測定 |
| AC144 | world-usage-chart Playwright、既存の resource-ui の利用量・復旧シナリオ、通常 WebView2 |
| AC145 | 製品構成検査、通常 IPC レジストリ、標準回帰、独立レビュー |

## R48 / AC146〜148 ワールドセット

[R48](../product/REQUIREMENTS.md#r48) と [AC146〜148](ACCEPTANCE_CRITERIA.md#ac146148) は、選択入出力、本人記憶の継続、原子的な受入と再試行、サンプルおよび情報境界を追跡する。 [#351 の検証](../verification/issue-351/RUN_RESULTS.md) · [#357 の統一入口・旧 ZIP 移行](../verification/issue-357/RUN_RESULTS.md) · [v3 の形式と利用手順](../design/WORLD_PACKAGE_TRANSFER.md)

従来の定義 ZIP の検証は [#258 第1段階](../verification/issue-258/RUN_RESULTS.md) を参照する。観察状態のバックアップは #258 の別工程。

## 観察仲間 V1（R49 / AC149〜157 / IMP-097）

専用予算の設定・残量・期間に関する検証は #340 前の契約に対応する。現行の観察仲間の記録照会は [340-D1〜D4](ACCEPTANCE_CRITERIA.md#issue-340-利用量読取りの先行範囲) で追跡する。

| 受入条件 | 主な検証層 |
| --- | --- |
| AC149〜150 | Fake IPC の通常画面、永続設定、アクセシビリティ、表示副作用 |
| AC151〜153 | Rust の対象検証と確定規則、隔離 SQLite、Fake IPC の出典・保存・再表示 |
| AC154〜155 | 公開投影の許可リスト、越境拒否、独立予算の障害注入と対照観察、世界削除と初期構成 |
| AC156〜157 | Native 登録、共有接続と既存送信枠、用途別承認、Fake 送信と世界・期間・用途別精算、長期合成、性能と品質の記録 |

既存の R14、R41、R44、R46、R47 の関連回帰を含める。専用ブランチの通常入口で合成検証を実施。条件別の範囲と残作業は実装検証記録を参照する。[R49](../product/REQUIREMENTS.md#r49) · [AC149〜157](ACCEPTANCE_CRITERIA.md#ac149-157) · [設計](../design/OBSERVATION_COMPANION.md) · [検証計画と記録](../verification/issue-227/RUN_RESULTS.md)

## R50 / AC158〜164 予算期間の利用量調整（IMP-105）

以下は #340 前の期間差額調整の記録。旧調整と集計の分離、既存記録の保全は 340-D2・D5、現行の未確定明細は R36 の導線で追跡する。

[合意](https://github.com/mikoto2000/Mederium/issues/327#issuecomment-8246299383) · [正本](../simulation/BUDGET_ACCOUNTING.md#period-usage-adjustments) · [UI](../ui/UI_SPECIFICATION.md#r50-予算期間の利用量issue-327) · [検証記録](../verification/issue-327/RUN_RESULTS.md)。関連する既存保証は R33/AC95〜100、R36/AC114、R41、R46、R47/AC141〜145、R49/AC155〜156。確定計上、元期間の精算、送信・停止条件は既存の検証に接続する。

## Issue #340 統合後の利用量と #424

| 要件 | 統合後の追跡 | 旧契約の参照 |
| --- | --- | --- |
| [R29](../product/REQUIREMENTS.md#r29)・[R33](../product/REQUIREMENTS.md#r33) | 340-D2・D5・D6。利用量の記録、既存記録の保全、請求・接続先制限の区別。 | AC77〜82、AC95〜100 の世界予算部分。 |
| [R36](../product/REQUIREMENTS.md#r36) | 340-D1〜D4。受付条件、出所、未確定と精算の区別、集計・明細・全件 CSV。 | AC114 の従来の利用量画面。復旧と利用量の分離は継続。 |
| [R47](../product/REQUIREMENTS.md#r47) | 340-D2〜D4。判明分と報告・明細確認分の受付 UTC 累積図。 | AC141〜145 の精算 UTC・上限比率の図。 |
| [R49](../product/REQUIREMENTS.md#r49) | 340-D1〜D4。観察仲間の用途別記録。 | AC154〜156 の専用予算部分。承認と接続安全の要件は個別に追跡。 |
| [R50](../product/REQUIREMENTS.md#r50) | 340-D2・D5。旧調整・取消の保全と実績集計からの分離。個別明細は R36。 | AC158〜164 の差額操作と専用期間表示。 |

[現行要件](../product/REQUIREMENTS.md#issue-340-現行の利用量記録) · [340-D1〜D6](ACCEPTANCE_CRITERIA.md#issue-340-利用量読取りの先行範囲) · [#424 の検証](../verification/issue-424/RUN_RESULTS.md)

#352 は [R41](../product/REQUIREMENTS.md#r41)・[R46](../product/REQUIREMENTS.md#r46) と AC119〜122・AC137〜140 に対する所属分離の実装・移行・回帰を追跡する。R48 の独立選択ワールドセットは後続 #351 が扱う。[検証記録](../verification/issue-352/RUN_RESULTS.md)

#356 は R41・R46 と [受け入れ条件 356-1〜5](ACCEPTANCE_CRITERIA.md#issue-356) に対し、住人本人の明示削除、公開履歴と確定会計の保全、受入票の再試行を追跡する。[検証記録](../verification/issue-356/RUN_RESULTS.md)

[#371](https://github.com/mikoto2000/Mederium/issues/371) は R46 の住人管理表示と #356 の削除確認を対象とする。[確認条件 371-1〜7](ACCEPTANCE_CRITERIA.md#issue-371) · [検証記録](../verification/issue-371/RUN_RESULTS.md)
