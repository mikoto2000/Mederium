# 旧財務契約とG2の対応

C4b-5の撤去前の対応表。下記は削除許可範囲の棚卸しであり、表の記載だけで削除済み/検証済みと扱わない。現行G2の予算・元気・Unknown・精算・時計・情報境界を維持し、旧金銭口座やRequests固定予算の動作は再現しない。

| 旧入口/試験 | 残す保護 | 現在の証拠/扱い |
|---|---|---|
| desktop storageのExecutionStore実装・tests/gateway.rs 2件、engine gatewayのexecute/FakeLlm | 予約前の予算/guard検査、送信前intent、同ID一回、モデル操作前停止 | [G2実行台帳](../../../crates/mederium-desktop/tests/resource_execution_storage.rs)の原子的予約/重複ID/同時cohort/一回claim、[現在gateway](../../../crates/mederium-desktop/src/resource_gateway.rs)のclosed flight/取消/未承認worldの無通信、[Native driver](../../../crates/mederium-desktop/src/resource_driver.rs)の単一lease/Power/停止を維持。旧固定Requests・account_targets/FakeLlmを退役対象とする。Request/Purposeは共有inference moduleを維持 |
| accounting.rs、crash_recovery.rs、budget_debt_recovery/storage.rs | 口座別原子精算/差分/並列/Unknown/再起動・強制終了後の保全 | [G2実行台帳](../../../crates/mederium-desktop/tests/resource_execution_storage.rs)と[復旧](../../../crates/mederium-desktop/tests/generation2_recovery.rs)。新しい[子プロセス5段階](../../../crates/mederium-desktop/tests/support/g2_abrupt_recovery.rs)で強制終了・片側精算・Unknown/超過保持を確認。旧金額債務・四重金銭口座は廃止対象、共有settlement差分計算は現行G2で使うため保持 |
| budget_calendar_storage/period_storage/timezone.rs | clock/session/CAS/再起動/期間単位の一回更新・Unknown/元期間消費保持 | [G2世界台帳](../../../crates/mederium-desktop/tests/world_token_storage.rs)のsticky時計異常/飛越期間/期限session/設定失効/手動更新/期間origin保全/receipt原子性、[G2実行台帳](../../../crates/mederium-desktop/tests/resource_execution_storage.rs)の旧期間へのusage精算。共有IANA calendar・ClockReading/BudgetClock/PeriodWindow/RefillKindは保持/分離 |
| activity_budget_management/global_budget_management/connection_test_budget/budget_definitions/plan_storage/overview/amounts.rs | 正確な整数・所有/CAS・停止境界・不足時全体rollback・旧保留・表示 | [G2設定](../../../crates/mederium-desktop/tests/resource_settings.rs)、[G2管理](../../../crates/mederium-desktop/tests/resource_management.rs)、[G2利用量](../../../crates/mederium-desktop/src/resource_ledger/usage_report.rs)、[世界台帳](../../../crates/mederium-desktop/tests/world_token_storage.rs)、[実行台帳](../../../crates/mederium-desktop/tests/resource_execution_storage.rs)。世界token/本人Eと別有限probeへ対応し、旧住人固定budget・四重金額・Requests・料金換算は廃止対象 |
| inference_evidence/model_contract/storage/money_policy.rs | usageのKnown/Unknown・原始fact保全・revision/CAS・Native count/能力証拠・失敗時全量精算 | [token契約](../../../crates/mederium-desktop/src/resource_model.rs)、[Native binding](../../../crates/mederium-desktop/src/resource_binding.rs)、[G2実行台帳](../../../crates/mederium-desktop/tests/resource_execution_storage.rs)、[resource response](../../../crates/mederium-desktop/tests/resource_response.rs)。旧料金/無料承認/Uncapped catchupは廃止対象。共有の応答/lease/秘密echo保護は別途確認して保持 |
| management_queue/turn_storage・旧turn engine/domain | FIFO/CAS/不変定義/原子公開/本人情報境界/中断時非公開 | [現在G2 turn](../../../crates/mederium-desktop/tests/generation2_turn.rs)、[現在管理](../../../crates/mederium-desktop/tests/resource_management.rs)、[不変定義](../../../crates/mederium-desktop/tests/immutable_definitions.rs)、[現在engine](../../../crates/mederium-engine/src/resource_turn.rs)。旧確率参加/固定元気/Mock補充は廃止対象。共有Experience/Decision/公開DTOは保持/分離 |

現時点では前PR55のMemory/経路/資格情報に続き、旧固定口座Gateway、旧金銭Overview、旧料金fact/usage保存、旧金銭同意の公開入口、旧料金契約/保存を単独撤去した。[退役した30ケースの名前・元SHA・後継の保護](RETIRED_TESTS.json)を保存する。IMP-034の固定10分類は旧保存試験の退役前にG2へ移し、再起動/不変/保存障害と実Native経路で確認した。その他の旧familyはまだcompiled source/旧fixtureがある。Native製品の旧財務API160件の利用者検査は前phaseの一時deprecated/-D deprecatedで成功し、20 sourceを元hashへ復元した。SQL依存や共有型を含め、各削除前に実際の参照を再確認する。一括storage置換や現行gateの迂回を行わない。

現在のtoken契約の保全は[5件のG2回帰](../../../crates/mederium-desktop/tests/support/token_model_contracts.rs)を参照。旧料金契約の14件には料金表/無料/旧移行を含み、現在のtoken能力/Native count/固定modelとは区別する。原子的receipt、同時CAS、停止/未完turn、古いreceiptの非再有効化を先に確認した。

## 旧財務component撤去の断面

上記「その他の旧familyはまだcompiled source」という時点の後、pool/停止guardの配置分離、通常Nativeの13 module未使用コンパイル、SQLite書込み待ち取消のG2移植を経て、desktopの旧会計componentを撤去した。退役記録は内部試験を含む120ケースになった。現在のG2 turn最終書込みrollback・途中取消・FIFO/rebase/CAS・不変定義・本人経験・World/E独立精算・Unknown/元期間・強制終了5段階を後継の証拠とする。G2 Driverの3試験が観測に使っていた旧status getterは、現在のplayer snapshotに替え、assertを保持した。

共有pool/storage/lifecycle、現在のresource_ledger/connection_holds、IANA calendarと現行通信保護は保持する。旧domain/engineの金銭・参加抽選/TurnMachine、参照がなくなった旧SQLファイル、G2 schemaに残る旧料金DDL/fieldの整理はこの時点で未完了。C4超過確認UIとC5の長時間・診断・性能検証も別の残作業であり、この撤去を依頼全体の完了とはしない。

## 最新の実装断面（PR56 draft）

旧desktop財務componentに続き、旧engine TurnMachine・domain金額/固定元気/参加抽選/旧scheduler、旧SQL39、G2 schema内の旧料金2表/Memory金額列、旧billing_class/料金専用Error、Mockという無効mode名を整理した。台帳は192退役ケース。共有clock/calendar/TokenUsage/settlement/Experience/Decisionは元本文と同一、現在WorldRun/World-E/Unknown/通信保護は保持する。現在token契約revisionによるscene失効・古いreceiptの非巻戻しも新たに確認した。

前段の「旧domain/engine/SQL/schema未完了」は当時の記録であり、最新では上記実装と個別回帰まで完了。全標準CI・最終review・通常merge/main回帰/cleanupは未実施。C4超過確認UIとC5全体は残作業である。

最新の検証結果: 製品465ce16で標準48項目が全成功。現在のRust429/Native196・UI41/TLS12とDebug/Release/各namespace・起動・秘密/通信境界を確認し、192ケースを元44 Git blobへ照合した。前段の全CI未実施は当時の記録であり、最新の未完了は通常merge/main回帰/cleanupとC4超過承認UI/C5。[manifest](CI_RESULTS.json)。
