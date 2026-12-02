# 基本設計: アーキテクチャ

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。純domainに資源/正規化/抽選/回復、engineに凍結turn。nativeがclock/RNG/LLM/storage portと短transactionを担いReactはserviceのみ。G2世代とDEV実行buildを分離。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

## Phase 0 の反映（2026-11-28）

[ADR0012](../adr/0012-phase-zero-evidence-and-gates.md)によりWindows基盤からCONDITIONAL GO。3crate最小probeのdomain依存0/fake Store交換、React service SSR、Tauriの業務permission/CSPを実測。製品API/非同期effect全体は未検証。native依存をdomain/engine公開型へ漏らさず、P1でgraphとcontractを機械検査する。probeを製品workspaceへ昇格しない。解放条件は[SUMMARY G1〜G6](../verification/phase-0/SUMMARY.md)。

状態: レビュー用提案、2026-11-28 改訂。企画 v0.4 と [ADR0009](../adr/0009-platform-independence.md) の採用方針を前提とする。設計上の選択・数値は承認前であり、実装済み・実機検証済みではない。関連: R01〜R13、NFR01/NFR02、AC01〜AC15。

## 範囲と根拠

単一 WORLD / PLACE、複数 AGENT、純粋ターン制、BYOK、Local-first を維持する。正本は [資料索引](../README.md) の担当仕様、判断保留は [OPEN_ISSUES](../product/OPEN_ISSUES.md)。ワイヤーフレームは画面構成の根拠で、数値は採用しない。複数世界、移動、関係性解析、クラウド、外部ツール、司会者は実装対象外。

## 責務と依存方向

6 Crate（domain / engine / llm / storage / credentials / desktop）案は境界が明確だが、初期にはインターフェース変更とビルド設定が増える。**3 Crate を推奨**し、I/O は desktop 内のモジュールで隔離する。独立配布や複数アダプターの必要が生じたときだけ分離する（Q14）。

```mermaid
flowchart TD
  UI[React features] --> SERVICE[ApplicationService contract]
  PLATFORM[TauriPlatformAdapter] --> SERVICE
  PLATFORM --> IPC[Tauri Commands / DTO]
  IPC --> APP[mederium-desktop: composition / application]
  APP --> ENGINE[mederium-engine: use cases / ports]
  ENGINE --> DOMAIN[mederium-domain: pure rules]
  APP --> ADAPTER[llm / sqlite / credentials / package adapters]
  ADAPTER --> ENGINE
```

矢印はコンパイル参照方向。ApplicationServiceはUIの参照する契約、composition rootがTauri実装を注入する。featuresは具象adapterをimportしない。domain は Tauri/Tokio/HTTP/SQL に依存しない。engine は ports とターン調停を所有し、desktop が具象を注入する。credentials は HTTP アダプターだけに秘密を渡し、engine には渡さない。

| 層 | 責務 | 禁止する責務 |
|---|---|---|
| domain | 型付き ID、元気、予約条件、抽選、記憶範囲、状態遷移 | 時刻取得・乱数生成・I/O |
| engine | 単一世界 actor、境界変更、推論計画、復旧、公開確定 | UI 状態・キー読出し |
| llm adapter | 能力確認、プロンプト配送、応答検証、usage 正規化 | 抽選・予算例外 |
| sqlite adapter | 原子的操作、クエリ、migration、プロセス排他 | LLM 呼出し中の transaction 保持 |
| credentials adapter | OS 保管・削除・URL バインド・明示メモリ保管 | キーの DTO 化 |
| package adapter | allowlist ZIP、検証用 staging、復元計画 | 任意ファイルのコピー・コード実行 |
| desktop / IPC | composition、許可リスト、入力検証、エラーの無害化 | SQL/HTTP/シェル汎用コマンド公開 |

ports は `LlmGateway`, `Clock`（単調時計と会計時計を分離）, `RandomSource`, `Store`, `CredentialStatus`。通常テストは fake を注入。domain の関数に乱数値・時刻・スナップショットを渡す。テスト用 seed を運用秘密として扱う必要はないが、モデルの出力再現は保証しない。

## 実行・スナップショット

engineはコマンド/外部結果から状態と次の効果（LoadSnapshot/Reserve/Infer/Commit/Wait）を決める。Tokioのspawn/sleep/channel、reqwest応答、SQLx transaction、ファイルpathを公開型に含めない。native driverが効果を実行して結果を返す単純な調停とし、汎用effect frameworkは導入しない。actorは直列処理モデルの呼称であり、actorライブラリを必須にしない。将来のWorker driverはMVPで作らない。

| 現在必要な責務/契約 | Tauri MVP | 将来候補（未実装・未検証） |
|---|---|---|
| Store: reserveAll/settle/commitTurn/commitMemory/importAtomic | SQLite/SQLx。CRUDでなく原子的な業務単位 | IndexedDB transaction。SQL構造の模倣は要求しない |
| LlmGateway: plan/result/usage/failure | reqwest。秘密はadapter内で取得 | Fetch API。CORS/headers/ローカル接続は別検証 |
| CredentialStatus + adapter内部のsecret利用 | OS store、明示メモリ保持 | ブラウザ資格情報方針。OS同等の保護は未保証 |
| Clock/RandomSource、Wait/実行キャンセル | native時計/RNG、Tokio driver | browser時計/RNG、Worker driver。停止/寿命を再評価 |
| package byte stream + user-selected file handle | nativeファイルdialog/OS FS | File API。共通論理ZIP契約を利用 |
| ApplicationService: query/command/subscription | Tauri adapterだけがinvoke/Channel/Eventをimport | WASM/Worker message adapter。service契約の版を確認 |
| 任意の外部同期 | MVPには契約も実装も追加しない | Storage Provider候補を将来評価 |

予算・記憶・公開範囲の不変条件はdomainが計画/検証し、Storeが同一revision条件で原子的に永続化する。nativeのSQL設計だけにルールを隠さない。

一つの actor がターンと管理キューを直列化する。推論タスクは制限付き並列、結果は AGENT ID 順に集約し、応答到着順で抽選しない。実turn開始で設定 revision、参加者、公開イベント上限 sequence を固定する。途中編集・テーマは管理安全境界まで pending、Stopped/Paused/BudgetWaitingでは即時適用できる。公開内容はpublication_pendingへ分けて次実turnで経験化し、管理適用だけのturnを作らない。停止要求は別の制御経路で actor に伝え、新規送信を止める。

参加抽選の E は要約精算後・判断前。発話重みの E は全判断精算後のスナップショットで計算する案。候補の発話費用を読み取り評価し、当選者だけ原子的に予約する。予算period/対象口座/price/見積りrevisionを条件として当選者だけ原子予約し、正当なrevision変化はStaleBudgetSnapshot、同条件で不可能ならInvariantViolation、保存失敗はStorageFatalとする。再抽選しない。乱数消費順は参加者 ID 順、参加ごと1回、正重み候補があれば発話抽選1回。重みは整数/有理数で計算し境界の丸めを固定する。

既定180秒。次開始は `max(前開始+間隔, 前完了)`、経過分をループ実行しない。スリープ検知時は新規送信を禁止、復帰は Paused。検知遅延や時計差の扱いは Phase 0 実機ゲート。会計時刻はプロンプトに含めない。

## IPC 契約案

変更コマンドはcommandIdと対象keyごとのexpectedTargetRevisionを持ち、acceptedTargetRevision/appliedRevision/status/requestIdを返す。テーマappendは対象revision不要。snapshotRevisionは通知再同期専用。同じcommandIdは同じ受理結果と最新status、異なるpayloadは拒否。pending投影に対する旧対象revisionはConflict。金額・大きな整数は10進文字列で送り JS の精度損失を防ぐ。

| Command 群 | 入力と出力 | 制約 |
|---|---|---|
| get_snapshot / subscribe | revision / sequence → 観察 DTO / Channel | 欠落・再接続時は snapshot 再取得 |
| start / pause / resume / stop | commandId → 状態 | 状態表に従う。開始前検証 |
| save_world/place/agent, set_members, enqueue_theme | 型付き定義 → pending revision | actor 境界で適用 |
| save_connection / set_secret / delete_connection | URL設定 / 一時秘密 → 状態のみ | secret の取得コマンドなし |
| list_history / list_usage（通常）、get_turn / get_agent_memory（DEVのみ） | filter / cursor → 公開/運用allowlist DTO、DEV専用DTOを分離 | 範囲上限とページング、LLM には流用しない |
| replenish / reconcile_usage | 対象口座・数量・evidence key/revision・根拠 → ledger revision | 残holdと既accounted差分をpreview、監査記録 |
| recover_memory_step | job/step/generation、旧execution、追加費用承認 → 新execution/status | actor経由、新ID/新予約、旧hold保持、CASで一attemptのみ採用 |
| validate_import / commit_import / export / reset | ダイアログ由来 handle → 検証結果/進捗 | 停止状態、検証 digest 一致、パス任意指定禁止 |

Channel は操作進捗・状態差分用、Events は秘密なしの `snapshot_invalidated` 通知に限定。通知は配送保証の正本にせず SQLite から再取得。未完成発話は永続公開せず、MVP は本文ストリーミングを避け「生成中」を表示する推奨。

## React 構成

features: observation（通常O01、DEV専用O03/O04）, history（O02）, world/place, agents, connections, budget, settings/data, onboarding。shared は IPC client、フォーム、accessibility、無害化 Markdown。Zustand 候補は snapshot cache・選択・フォーム状態のみ。予算・抽選・時計・記憶範囲の正本は Rust/DB。管理画面遷移で actor を unmount/停止しない。IPC DTO と LLM 入力 DTO を共有しない。

UIのApplicationServiceは業務command/queryと購読解除可能なsubscribeを提供し、transport型（Channel/Event/WASM pointer）を返さない。`platform/tauri`だけにTauri依存を許し、起動点で注入する。component testはfake serviceを使い、import境界検査で直接invokeを拒否する。browser adapter/factoryや汎用plugin registryを今から実装しない。

## 将来拡張と保証範囲

MVPではnative driverだけを作り、domainにOS依存が入らないことを検証する。Rust/WASMはドメイン再利用候補で、全crateをWASM化しない。[Rust公式target資料](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html)はOS相当機能の制約を示しており、そのままの移植は保証できない（2026-11-28参照）。Web構想の正本は[企画書](../product/PROPOSAL.md)。

世界データの可搬性は手動ZIPに限定し、同期/多端末lease/merge/vector clockは固定しない。外部provider上のバックアップとライブ共有は別機能。MVPの上限/排他は端末間の合算を保証しない。Web/sync導入前に未確定実行の復旧、所有者、秘密、料金、競合の受け入れ条件を別途決める。

## 設計レビューの優先点

予算予約と公開 commit、本人限定プロンプト、復元後会計を先にレビューする。以降は [DATA_MODEL](DATA_MODEL.md)、[LLM_INTEGRATION](LLM_INTEGRATION.md)、[IMPLEMENTATION_PLAN](../development/IMPLEMENTATION_PLAN.md) を参照。

Tauri の capabilities は WebView ごとに権限を制約できるが、独自コマンド内部の検証も必要。[公式資料](https://v2.tauri.app/security/capabilities/)（2026-11-28 参照）。版・feature の固定は Phase 0 で行う。

保留キューの受理/適用revision・FIFO・対象依存失敗・crash復旧は[DATA_MODEL](DATA_MODEL.md)が正本。すべての製品課金入口は同actorへ直列化し、予算の候補snapshot一致条件は[BUDGET_ACCOUNTING](../simulation/BUDGET_ACCOUNTING.md)。課金と結果の状態は口座別に独立し、集約Unknownを実行の唯一stateにしない。

set_secretは永続payload/hash照合の例外。同commandIdは秘密内容に関係なく保存済みstatusを返して再書込せず、変更したキーは新commandIdで登録する。キー本文/hashを冪等台帳へ保存しない。

第2回レビュー補足: 管理適用は実turnと独立する安全境界を使い、BudgetWaitingでもFIFO適用してrun_intent/guard付き再評価をする。架空turnなし。ApplicationServiceの開始/接続テスト/新ID復旧も永続scope guardへ到達し、UIの非活性表示だけで強制しない。正本はSTATE_TRANSITIONS。

## v0.6 の追加境界

3crate/単一driver/ports/service/platform adapterを維持。[DEVELOPER_TOOLS](DEVELOPER_TOOLS.md)のcompile時診断portへ既存結果だけを投影し、通常版では専用データ生成もしない。通常queryは公開observerと運用managementのallowlist、DEV queryは別handler/DTO/ACL。デザイン刷新はReact/CSSで行い抽選engineを変えない。

BudgetModeResolverは純粋入力として課金特性・metadata/観測・安全上界を受け、可否/reasonを返す。Adapterは正規化だけ、Storeは原子性、既存Energyは予算派生。新framework/独立provider entity/4つ目crateを必須にしない。default解決はapplicationで境界snapshotを固定、world/placeへ継承層を増やさない。


## 2026-11-30: 独立した活動制約と金銭保護

domain plannerは保護時5口座/承認済み上限なし時1活動口座を扱う。native money_policyが方針とrevision付き同意を管理し、凍結snapshot/予約/送信意図/claimで検証する。adapterは通信・結果・usage/料金の抽出、共通会計はnative storage/domain。ReactはApplicationService、IPCはplatform adapterへ。新規依存/別gateway/網羅的model表なし。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## AOD候補の責務分離

公開行動を採用した場合、Keep/Setと採否は純粋Domain/Engine、版付き応答のparseと計数/予約はnative adapter、atomic保存と経験参照はSQLite adapter、通常の確定値表示はservice→platform adapter経由のUIとする。汎用行動scheduler/STATE plugin/GM/追加行動LLMは導入しない。既存の技術activityを再利用して通常版へ漏らさず、private Decisionの理由と公開更新型を分ける。具体案と未決は[設計](AMBIENT_OBSERVATION_DESIGN.md)、変更順は[計画](../development/AMBIENT_OBSERVATION_PLAN.md)。今回は製品コード未変更。


## 現在の公開行動（R27 / IMP-032）

現在の行動は壁から観察できる本人の短文であり、非公開STATE（気分/関心/意図）・既存の技術処理activityとは別。今回の[確定仕様](../design/CURRENT_ACTIVITY.md)を追加仕様とし、[機械的検証と人間の比較評価手順](../verification/current-activity/RUN_RESULTS.md)で実装・生成品質・体験評価を区別する。通常観察はアイコン付近に確定済み行動を静かに表示し、未設定は空欄、履歴で会話欄を埋めない。独立LLM/参加政策/情景/コンパクト/私的内面を追加しない。


## C5の限定診断adapter

`diagnostic-dev`だけで現在のApplication/ResourceDriverへtyped JSONLを接続する。各ResourceLedgerは起動時に弱参照を一度だけ受け取り、storeを越えたprocess-global sinkを置かない。業務commit後の任意読取りと既存の純値から閉じたenum/UUID/数値を組み立て、bounded try_send→単一worker→固定ringへ書く。理由は現在のNative echo/構造検証後の持続力だけに限定し、失敗は静的警告/欠損へ落として業務Resultへ返さない。

通常profileは別のsealed metadata Recordのままで、共有するのは有限ファイル/rotation処理だけ。Domain/engineへTauri/SQLx/時計/乱数/新loggerのルールを持ち込まない。Fakeはcfg(test)のraw wireだけをSource/route/credential authorization後に差し替え、同じcount/parse/予約/精算/Memory/正常commitを通す。[現行形式と保存先](DIAGNOSTIC_TRACE_FORMAT.md)、[実証](../verification/resource-diagnostics/RUN_RESULTS.md)。新しい通常UI/分析画面や製品Fake選択を増やさない。
