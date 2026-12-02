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


<a id="premerge-imp-006"></a>

## IMP-006 C5統合前の現在欄

source `a8bbd281584e622553c7a4a5cdd5b1e1bcd52bca`（最終CI前の記述を履歴として保存）。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.1/21がデバッグ画面を確定。全タブの配置・差分表示等は提案。最小記憶検査の採用は[ADR0013](../adr/0013-observer-and-developer-builds.md)。

### 現在の実装状況

mainの独立read-only Memory Inspectorは現在G2の人格・元気・Memory head/source/step/経験等を調査する限定機能。旧Alpha DB/旧attempt/金額へのfallbackはC4で撤去済み。PR58の未マージ実装では別identifier/DB/lock/cache/OSキーのdiagnostic-devを追加し、同じApplication/Driverで資源/判断/抽選/精算/回復/ユーザーcareを型付き有限JSONLへ出す。新しい専用分析画面は作らず、既存Inspectorを保持する。今回範囲のコードと局所検証を、main統合済みの全DEV完成と扱わない。

### 実装・検証の根拠

[C5実装/実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)、[500正常turnの実績](../verification/resource-diagnostics/LONG_RUN.json)、[有限性能比較](../verification/resource-diagnostics/PERFORMANCE.md)、[診断形式](../design/DIAGNOSTIC_TRACE_FORMAT.md)。[`diagnostic.rs`](../../crates/mederium-desktop/src/diagnostic.rs)、[`diagnostic_observations.rs`](../../crates/mederium-desktop/src/diagnostic_observations.rs)、[`実Native統合fixture`](../../crates/mederium-desktop/tests/support/resource_c5.rs)。500正常commitはSQL seed/Completed stubを使わず、2runで欠損0、回復1500/care50を照合。実Nativeの失敗/Unknown/モデル変更/予算休眠と明示再開、36turn×3条件の不変性、短い所有OS資格情報のecho除外/片付け、閉じたstderrも確認。最終CI/mainの結果は同記録へ追補する。

既存read-only入口は[`MemoryInspector.tsx`](../../ui/src/MemoryInspector.tsx)と[`memory/inspector.rs`](../../crates/mederium-desktop/src/memory/inspector.rs)。旧金額診断の現在値は履歴へ分ける。

### 残作業・未検証事項

今回の限定C5の最終CI/main統合/回帰/cleanup。既存の全DEV観測対象・対象OS/AC44の残部は別途の採用範囲に従う。C5ファイル出力だけで全デバッグ画面や全DEV機能を完了にしない。実LLM品質/全OS/配布GUIは未検証。



<a id="premerge-imp-007"></a>

## IMP-007 C5統合前の現在欄

source `a8bbd281584e622553c7a4a5cdd5b1e1bcd52bca`（最終CI前の記述を履歴として保存）。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §22.1がファイル出力自体の確定要求。JSONLは§22.2の第一候補であり、形式まで採用した意味ではない。

### 現在の実装状況

PR58の未マージ実装に、diagnostic-dev限定の逐次JSONL writerとローカル分析を追加。queue256/record16KiB/file8MiB×4、try_send/単一worker sequence/欠損/rotation/開始終了、障害時の静的警告を持つ。現在のNative sourceで検証した持続力理由・元気/疲労/行動種別・判断省略/意思/欲求/実抽選・用途/住人別usage/Unknown/口座別receipt・確定回復/care・実際の休眠/再開理由を記録する。通常版の型/writer/変数解放はない。全文MEMORY復元/全trace候補/全DEV画面の完成へ拡大しない。

### 実装・検証の根拠

[C5実装/実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)、[500正常turnの実績](../verification/resource-diagnostics/LONG_RUN.json)、[有限性能比較](../verification/resource-diagnostics/PERFORMANCE.md)、[診断形式](../design/DIAGNOSTIC_TRACE_FORMAT.md)。[`diagnostic.rs`](../../crates/mederium-desktop/src/diagnostic.rs)、[`diagnostic_observations.rs`](../../crates/mederium-desktop/src/diagnostic_observations.rs)、[`実Native統合fixture`](../../crates/mederium-desktop/tests/support/resource_c5.rs)。500正常commitはSQL seed/Completed stubを使わず、2runで欠損0、回復1500/care50を照合。実Nativeの失敗/Unknown/モデル変更/予算休眠と明示再開、36turn×3条件の不変性、短い所有OS資格情報のecho除外/片付け、閉じたstderrも確認。最終CI/mainの結果は同記録へ追補する。

writer/別ビルドの実体は[`local_jsonl.rs`](../../crates/mederium-desktop/src/local_jsonl.rs)、[`diagnostic_dev_main.rs`](../../crates/mederium-desktop/src/diagnostic_dev_main.rs)、[`固定config`](../../crates/mederium-desktop/tauri.diagnostic-dev.conf.json)。全文MEMORY候補を実装した根拠にはしない。

### 残作業・未検証事項

限定C5は最終CI/main統合/回帰/cleanupを確認する。元の全DEV保存/復元候補・追加観測・全OS/AC44の残部は今回範囲と別に管理し、本文復元の候補を自動採用しない。実LLM品質は未検証で、専用分析画面は追加しない。



<a id="premerge-imp-026"></a>

## IMP-026 C5統合前の現在欄

source `a8bbd281584e622553c7a4a5cdd5b1e1bcd52bca`（最終CI前の記述を履歴として保存）。

### 採否・判断根拠

旧台帳の安全制約採用を維持。[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md)のモデル変更で通知/自動変換なし、[ADR0015](../adr/0015-activity-and-money-separation.md)のrevision再確認も確定。default変更の保存方式はQ44の提案。

### 現在の実装状況

C1〜C4はPR57通常merge cfbe627までmain統合・回帰・専用worktree cleanup済み。旧金銭/Requests方式互換の独立完成は不要として撤去し、採用範囲をIMP-043の9安全条件（能力/計数/input-output-context/固定source revision/予約精算/Unknown/E補充禁止/持続力再評価禁止/World reset禁止）へ統合した。PR58では実NativeでE消費後の固定モデルrevision更新と古い能力契約の拒否/再確認を検証し、E/評価/World periodと実績が不変、Stamina生成が1件のままを確認した。最終CI・main統合前なので採用/検証中とする。未採用default一括変更/共通LLMは追加しない。

### 実装・検証の根拠

[C5実装/実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)、[500正常turnの実績](../verification/resource-diagnostics/LONG_RUN.json)、[有限性能比較](../verification/resource-diagnostics/PERFORMANCE.md)、[診断形式](../design/DIAGNOSTIC_TRACE_FORMAT.md)。[`diagnostic.rs`](../../crates/mederium-desktop/src/diagnostic.rs)、[`diagnostic_observations.rs`](../../crates/mederium-desktop/src/diagnostic_observations.rs)、[`実Native統合fixture`](../../crates/mederium-desktop/tests/support/resource_c5.rs)。500正常commitはSQL seed/Completed stubを使わず、2runで欠損0、回復1500/care50を照合。実Nativeの失敗/Unknown/モデル変更/予算休眠と明示再開、36turn×3条件の不変性、短い所有OS資格情報のecho除外/片付け、閉じたstderrも確認。最終CI/mainの結果は同記録へ追補する。

採用した安全条件の製品実体は[`resource_model.rs`](../../crates/mederium-desktop/src/resource_model.rs)、[`resource_binding.rs`](../../crates/mederium-desktop/src/resource_binding.rs)、[`独立精算`](../../crates/mederium-desktop/src/resource_ledger/outcomes.rs)、[`元気口座`](../../crates/mederium-desktop/src/resource_ledger/energy.rs)。C4までのmain証拠は[全Phase統合記録](../verification/PERFORMANCE_ENERGY_REPORT.md)。

### 残作業・未検証事項

採用した9安全条件のC5最終CI/main回帰/cleanupを確認する。実モデルの能力・料金/計数料金・品質・実LLM利用は未検証で、有限Alpha実行は別許可/予算が必要。旧金銭/回数方式の互換や未採用default一括変更は今回の残作業に戻さない。



<a id="premerge-imp-031"></a>

## IMP-031 C5統合前の現在欄

source `a8bbd281584e622553c7a4a5cdd5b1e1bcd52bca`（最終CI前の記述を履歴として保存）。

### 採否・判断根拠

2026-12-01の元気再設計に関するユーザーの優先6項目承認で正式採用。旧比較案のうち採用範囲は上記に限定。採用時点では製品実装未着手。製品切替はPR45、旧内部撤去はPR49〜56、超過確認を含むC4はPR57まで統合済み。IMP-030の試験希望をこの抽選変更へ転用しない。

### 現在の実装状況

PR45で通常製品をG2へ切替し、適格者全員の個別判断/cohort予約、判断精算後の発話欲求×元気の厳密抽選、最大一発話、正常沈黙/原子commit/回復を接続。旧参加抽選はPR49〜56で撤去し、PR57までmain統合・回帰・cleanup済み。PR58の現在Native 500正常turnでは判断443/元気不足省略1057、発話52/沈黙448、全員不足の無推論256とその後の実判断再開を確認。trace OFF/ON/書込失敗の各36正常turnで公開履歴/会計/Memory/Clock/RNGが一致した。最終CI・main統合を残し、採用/検証中とする。

### 実装・検証の根拠

[C5実装/実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)、[500正常turnの実績](../verification/resource-diagnostics/LONG_RUN.json)、[有限性能比較](../verification/resource-diagnostics/PERFORMANCE.md)、[診断形式](../design/DIAGNOSTIC_TRACE_FORMAT.md)。[`diagnostic.rs`](../../crates/mederium-desktop/src/diagnostic.rs)、[`diagnostic_observations.rs`](../../crates/mederium-desktop/src/diagnostic_observations.rs)、[`実Native統合fixture`](../../crates/mederium-desktop/tests/support/resource_c5.rs)。500正常commitはSQL seed/Completed stubを使わず、2runで欠損0、回復1500/care50を照合。実Nativeの失敗/Unknown/モデル変更/予算休眠と明示再開、36turn×3条件の不変性、短い所有OS資格情報のecho除外/片付け、閉じたstderrも確認。最終CI/mainの結果は同記録へ追補する。

純engineは[`resource_turn.rs`](../../crates/mederium-engine/src/resource_turn.rs)、通常Nativeは[`resource_turn_runner.rs`](../../crates/mederium-desktop/src/resource_turn_runner.rs)、原子確定は[`generation2/turns.rs`](../../crates/mederium-desktop/src/generation2/turns.rs)。元気の参加乱数を使わず既存の発言権drawだけを消費する。

### 残作業・未検証事項

AC88〜89のC5最終CI/main回帰/cleanupを確認する。実LLMの会話頻度・人格に沿う休息/お手入れ・話題反復/チル体験は有限Alpha計画に残し、Fakeで生成品質を完了にしない。旧方式の条件付き期待値を現在の総費用/発話率の保証として使わない。



<a id="premerge-imp-043"></a>

## IMP-043 C5統合前の現在欄

source `a8bbd281584e622553c7a4a5cdd5b1e1bcd52bca`（最終CI前の記述を履歴として保存）。

### 採否・判断根拠

2026-12-01の一連のユーザー承認（優先6項目、世界予算、25%のお手入れ、世界の活気、SOUL評価、休息/お手入れ、定性的疲労、毎ターン判断、元気不足時回復、世界/場のお手入れ範囲、移行不要、通常画面/利用量/診断ファイル優先）により採用。内部容量・回復率・疲労境界は暫定値。優先度P1/Phase4.5は登録上の提案。具体的な実装契約・要求/AC/ADRは後続設計で決定し、登録のみを実LLM試験や無関係な機能の実装許可にしない。

### 現在の実装状況

Phase A/BとC0〜C4はPR57通常merge cfbe627までmain回帰・専用worktree cleanup済み。通常App/Power/InspectorはG2、WORLD/SOUL登録確定後不変、独立World token cap/E/5段階持続力/3活気/個別判断と発言権抽選/原子回復/ユーザーcare/利用量・alert・CSV/安全なUnknown・新ID復旧と超過承認を接続し、旧固定予算/金額core/schema/旧Native経路を撤去した。PR58未マージのC5では型付き有限DEVファイル、実Native500正常turn、ログ障害/ONOFF不変性、Debug/Releaseの有限性能測定、実行しないAlpha計画を追加。製品実装の機械検証と生活リズム・生成品質を区別し、採用/検証中とする。実LLM/有料API0。

### 実装・検証の根拠

[C5実装/実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)、[500正常turnの実績](../verification/resource-diagnostics/LONG_RUN.json)、[有限性能比較](../verification/resource-diagnostics/PERFORMANCE.md)、[診断形式](../design/DIAGNOSTIC_TRACE_FORMAT.md)。[`diagnostic.rs`](../../crates/mederium-desktop/src/diagnostic.rs)、[`diagnostic_observations.rs`](../../crates/mederium-desktop/src/diagnostic_observations.rs)、[`実Native統合fixture`](../../crates/mederium-desktop/tests/support/resource_c5.rs)。500正常commitはSQL seed/Completed stubを使わず、2runで欠損0、回復1500/care50を照合。実Nativeの失敗/Unknown/モデル変更/予算休眠と明示再開、36turn×3条件の不変性、短い所有OS資格情報のecho除外/片付け、閉じたstderrも確認。最終CI/mainの結果は同記録へ追補する。

[全Phase/要求の統合記録](../verification/PERFORMANCE_ENERGY_REPORT.md)と[詳細設計](../design/ENERGY_WORLD_TOKENS.md)を参照。通常UI/CSVはC4、Domain/会計/engineはC1〜C3、有限DEVと統合機械検証はC5、実LLM品質は別の有限Alphaとして証拠を分離する。

### 残作業・未検証事項

C5最終65項目CI/自己レビュー/通常merge/main回帰/cleanupと証跡保存を実施する。実LLMによるAlpha品質・自然な生活リズム・暫定容量/回復率の妥当性・全OS/配布GUIは未検証。[有限Alpha計画](../verification/resource-diagnostics/ALPHA_PLAN.md)は別の明示許可/有限予算とmetadata料金等の確認が必要で、この依頼で実行しない。製品実装/機械検証の完成とAlpha品質を別判定し、残作業を無許可の実APIへ読み替えない。
