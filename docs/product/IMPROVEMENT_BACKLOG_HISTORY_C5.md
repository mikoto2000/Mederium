# C5更新前の現在欄（履歴専用）

正本は[現在の台帳](IMPROVEMENT_BACKLOG.md)。source `118369be99fb58fe1ead658a339a8b61d4749e37` の現在欄/根拠/残作業と採用理由を、C5の実装/検証記録へ更新する前に保全する。完了や未着手の過去表現を現在値へ読み替えない。

<a id="imp-006"></a>

## IMP-006 開発者デバッグ画面（変更前）

原採否/対応状況: 採用 / 一部実装済み。source `118369be99fb58fe1ead658a339a8b61d4749e37`。

### 採否・判断根拠
[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.1/21がデバッグ画面を確定。全タブの配置・差分表示等は提案。最小記憶検査の採用は[ADR0013](../adr/0013-observer-and-developer-builds.md)。

### 現在の実装状況
独立Memory Inspectorで人格・元気・要約・生経験・実入力・段階・旧attempt/Unknown・活動/金額診断を閲覧可能。ターン分析・LLM分析・イベント横断・live traceの全画面はない。

### 実装・検証の根拠
[`ui/src/MemoryInspector.tsx`](../../ui/src/MemoryInspector.tsx)、[`ui/src/inspector.ts`](../../ui/src/inspector.ts)、[`crates/mederium-desktop/src/memory/inspector.rs`](../../crates/mederium-desktop/src/memory/inspector.rs)。read-only UPDATE/DELETE拒否、DBハッシュ不変GUIは[P4検証](../verification/phase-4/RUN_RESULTS.md)、追加料金診断は[分離の検証](../verification/budget-separation/RUN_RESULTS.md)。

### 残作業・未検証事項
他の採用済み観測対象を最小設計へ分割し実装。全DEVと通常版の同一入力結果/RNG不変、AC44の対象OS検証が残る。IMP-007と連携。

<a id="imp-007"></a>

## IMP-007 ターン単位ファイル出力（変更前）

原採否/対応状況: 採用 / 設計中。source `118369be99fb58fe1ead658a339a8b61d4749e37`。

### 採否・判断根拠
[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §22.1がファイル出力自体の確定要求。JSONLは§22.2の第一候補であり、形式まで採用した意味ではない。

### 現在の実装状況
trace形式の文書・DEVモックのみ。製品のターン単位writer/export入口なし。SQLiteイベントやprobe成果物はこの出力の実装ではない。

### 実装・検証の根拠
[DIAGNOSTIC_TRACE_FORMAT](../design/DIAGNOSTIC_TRACE_FORMAT.md)、[DEVELOPER_TOOLS](../design/DEVELOPER_TOOLS.md)、[`crates/mederium-desktop/src/turns.rs`](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/src/turns.rs)。製品src全体にJSONL writerなし。R22の診断項目追補だけでは出力完成としない。

### 残作業・未検証事項
形式・容量・欠損/異常時挙動を決定してbounded writerと必要UIを実装。AC39の自動記録とAC44全条件、秘密検査/同一fake比較/OS確認。

<a id="imp-026"></a>

## IMP-026 LLM変更時の予算互換性（変更前）

原採否/対応状況: 採用 / 一部実装済み。source `118369be99fb58fe1ead658a339a8b61d4749e37`。

### 採否・判断根拠
旧台帳の安全制約採用を維持。[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md)のモデル変更で通知/自動変換なし、[ADR0015](../adr/0015-activity-and-money-separation.md)のrevision再確認も確定。default変更の保存方式はQ44の提案。

### 現在の実装状況
PR57でNative超過確認と明示承認も通常UIへ接続し、製品bb7230bの全48CI成功、最終文書a513138を通常merge cfbe627。main Rust440/UI44/文書232/退役境界33/台帳12/ambient4と通常cleanupまで完了した。C5のDEV診断/500正常turn/性能/有限Alpha計画を継続し、採否/対応状況は維持する。

通常App/Power/読み取り専用InspectorはPR45でG2へ切替済み。現在のtoken契約・固定model・入力計数・総出力の確認、凍結identityと送信前revision照合、口座別精算・Unknown保持を製品経路へ接続した。モデル変更で元気補充・持続力再評価・世界予算resetを行わない。PR49/51/53とPR55では、その保護を維持して旧方式の入口と依存を整理している。採用/一部実装済みを維持する。

PR56で旧会計core/domain/SQL/schema・料金metadataを整理し、固定分類/強制終了/取消/モデルCAS/話者ラベル等の保護をG2へ先に保持した。192退役ケースを元44 Git blobへ照合。製品465ce16の標準48項目と最終文書9ea096aが成功し、通常merge58770a0、main Rust429/UI41/契約回帰・専用worktree/branchのcleanupまで完了。C4超過承認UIも後続PR57で統合・main回帰・cleanupを完了。C5は継続中で、採否/対応状況は維持する。

### 実装・検証の根拠
[G2製品切替とCI/main記録](../verification/resource-app-cutover/RUN_RESULTS.md)、[現在のtoken能力契約](../../crates/mederium-desktop/src/resource_model.rs)、[Native入力・revision境界](../../crates/mederium-desktop/src/resource_binding.rs)、[実行・Unknown・超過・数量追記の回帰](../../crates/mederium-desktop/tests/resource_execution_storage.rs)。PR55の[共有Memory/経路/資格情報の保全](../verification/resource-core-retirement/RUN_RESULTS.md)は、製品コード6c2bf61の標準48項目で検証済み。過去の料金/活動方式に関する根拠は履歴と区別する。

### 残作業・未検証事項
C4のNative超過review/承認の製品導線と、C5の長時間・性能・診断検証を継続する。PR56の旧財務core/schema整理は標準48項目・通常merge58770a0・main回帰/cleanupまで完了。実モデル能力・品質・実LLMは未検証で、実API利用許可は別途未取得。未採用default一括変更/共通LLMは今回対象外。旧料金/回数方式は完成させない。

<a id="imp-031"></a>

## IMP-031 元気による発話意思判断の参加抽選見直し（変更前）

原採否/対応状況: 採用 / 実装中。source `118369be99fb58fe1ead658a339a8b61d4749e37`。

### 採否・判断根拠
2026-12-01の元気再設計に関するユーザーの優先6項目承認で正式採用。旧比較案のうち採用範囲は上記に限定。採用時点では製品実装未着手。現在はC3a内部実装済み・C3b製品切替待ち。IMP-030の試験希望をこの抽選変更へ転用しない。

### 現在の実装状況
PR57でNative超過確認と明示承認も通常UIへ接続し、製品bb7230bの全48CI成功、最終文書a513138を通常merge cfbe627。main Rust440/UI44/文書232/退役境界33/台帳12/ambient4と通常cleanupまで完了した。C5のDEV診断/500正常turn/性能/有限Alpha計画を継続し、採否/対応状況は維持する。

PR45で通常製品をG2へ切替済み。元気の確率的参加抽選を通常経路から廃止し、適格者全員の個別判断とcohort予約、判断精算後の発話欲求×元気による厳密重み付き抽選、最大一発話、原子commit/回復/管理境界を接続した。PR49で旧Actor/Gatewayを撤去し、PR51/53とPR55でも現在の会計・記憶・通信の保護を維持する。採用/実装中を維持し、C5未完了のため正式完了とはしない。

PR56で旧会計core/domain/SQL/schema・料金metadataを整理し、固定分類/強制終了/取消/モデルCAS/話者ラベル等の保護をG2へ先に保持した。192退役ケースを元44 Git blobへ照合。製品465ce16の標準48項目と最終文書9ea096aが成功し、通常merge58770a0、main Rust429/UI41/契約回帰・専用worktree/branchのcleanupまで完了。C4超過承認UIも後続PR57で統合・main回帰・cleanupを完了。C5は継続中で、採否/対応状況は維持する。

### 実装・検証の根拠
[G2製品切替とCI/main記録](../verification/resource-app-cutover/RUN_RESULTS.md)、[旧Actor/Gateway撤去](../verification/resource-retirement/RUN_RESULTS.md)、[現在の純engine](../../crates/mederium-engine/src/resource_turn.rs)、[通常Native turn](../../crates/mederium-desktop/src/resource_turn_runner.rs)、[原子的保存](../../crates/mederium-desktop/src/generation2/turns.rs)。PR55は[現行保全](../verification/resource-core-retirement/RUN_RESULTS.md)と製品コード6c2bf61の標準48項目を検証済み。旧TurnMachine/participationを現在の製品入口と扱わない。

### 残作業・未検証事項
IMP-043と一体でC5の500正常Fakeターン・診断不変性・性能比較を行う。PR56の旧固定元気/参加抽選/turn/domain整理は標準48項目・通常merge/main回帰/cleanupまで完了。旧方式の比較値「3人元気85固定なら判断数期待値2.55→3（約17.65%増）」は当時の条件付き計算で、総費用/発話率や長時間の増加を保証しない。実LLM評価は別許可後。

<a id="imp-043"></a>

## IMP-043 元気の自律回復と世界単位トークン予算への再設計（変更前）

原採否/対応状況: 採用 / 実装中。source `118369be99fb58fe1ead658a339a8b61d4749e37`。

### 採否・判断根拠
2026-12-01の一連のユーザー承認（優先6項目、世界予算、25%のお手入れ、世界の活気、SOUL評価、休息/お手入れ、定性的疲労、毎ターン判断、元気不足時回復、世界/場のお手入れ範囲、移行不要、通常画面/利用量/診断ファイル優先）により採用。内部容量・回復率・疲労境界は暫定値。優先度P1/Phase4.5は登録上の提案。具体的な実装契約・要求/AC/ADRは後続設計で決定し、登録のみを実LLM試験や無関係な機能の実装許可にしない。

### 現在の実装状況
PR57でNative超過確認と明示承認も通常UIへ接続し、製品bb7230bの全48CI成功、最終文書a513138を通常merge cfbe627。main Rust440/UI44/文書232/退役境界33/台帳12/ambient4と通常cleanupまで完了した。C5のDEV診断/500正常turn/性能/有限Alpha計画を継続し、採否/対応状況は維持する。

A/B/C0/C1/C2/C3a/C3bは各記録の範囲で統合済み。PR45で通常App/Power/読み取り専用InspectorをG2へ切替え、Native Memoryの明示有限復旧、登録/公開DTO/停止中管理を接続した。PR47のC4aで通常の活気・残量通知・利用量/CSV・Known精算復旧を追加。PR49/51/53で旧UI/Actor/Gateway、共有の旧金融依存、承認済み旧Native会計経路を整理した。

PR55のC4b-4ではG2のMemory保全9件を追加し、旧金額復旧/Mock planner/旧SQL fallbackを撤去。経路承認・資格情報の既存安全試験をG2へ移し、Nativeコンパイルで未使用を確認して旧入口だけを撤去した。製品コード6c2bf61の標準48項目と文書追補73a663aの最終検査が成功し、PR55を通常merge b506bd3。mainのRust611/UI41・文書/台帳/依存境界回帰と専用worktree/branchの通常cleanupも成功した。採用/実装中を維持し、C4b-5の残部整理へ続ける。

PR56で旧会計core/domain/SQL/schema・料金metadataを整理し、固定分類/強制終了/取消/モデルCAS/話者ラベル等の保護をG2へ先に保持した。192退役ケースを元44 Git blobへ照合。製品465ce16の標準48項目と最終文書9ea096aが成功し、通常merge58770a0、main Rust429/UI41/契約回帰・専用worktree/branchのcleanupまで完了。C4超過承認UIも後続PR57で統合・main回帰・cleanupを完了。C5は継続中で、採否/対応状況は維持する。

### 実装・検証の根拠
[C3製品切替](../verification/resource-app-cutover/RUN_RESULTS.md)、[C4a UI/usage/CSV](../verification/resource-operations-ui/RUN_RESULTS.md)、[C4b-1](../verification/resource-retirement/RUN_RESULTS.md)、[C4b-2](../verification/resource-financial-retirement/RUN_RESULTS.md)、[C4b-3](../verification/resource-memory-retirement/RUN_RESULTS.md)、[C4b-4の対応表・検証](../verification/resource-core-retirement/RUN_RESULTS.md)。過去の実装途中の数値や未接続記述は更新履歴の当時の状態であり、現在値と区別する。

### 残作業・未検証事項
C5のDEV限定JSONL・500正常Fakeターン・性能比較・有限Alpha評価計画を継続する。旧財務core/domain/schema残部の整理はPR56の標準48項目・通常merge58770a0・main回帰/cleanupまで完了。新旧DB互換/移行は実装しない。実モデル品質・実LLM/有料APIは未検証で、利用許可は別途未取得。
