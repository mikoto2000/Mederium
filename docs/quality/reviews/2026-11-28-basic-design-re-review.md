# 第2回基本設計レビュー対応

対象main/review commit: 0695525e68994c24974b529654234051accf4a9f。最新origin/mainも同じ。前回14件とADR0010/0011、3Crate/actor/ApplicationServiceを維持。設計修正をcommitしてからPhase 0の隔離probeを開始する。有料API許可なし、実キーを探索しない。

| ID | 判定・理由 | 修正方針/正本 | 要件・AC/試験 | 残余リスク/未決 |
|---|---|---|---|---|
| H-08 | Accepted: 次turnを作れない待機で編集が閉塞する | STATE_TRANSITIONS/ARCHITECTURE/DATA_MODEL/UI、管理安全境界/FIFO、run_intent、公開待ち | R02/R01 AC27 C30 | 実sleep通知はOS検証が必要 |
| H-09 | Accepted: lifecycleだけでは他課金入口を迂回可能 | 永続scope guard、全gateway前検査、照合CAS、課金照会禁止 | R09/R10 AC28 C31 | 送信後guard追加で既送信を取消保証しない |
| M-08 | Accepted: 債務の吸収と残繰越が曖昧 | BUDGET_ACCOUNTING/DATA_MODEL、追記allocationと吸収/未吸収、訂正は未吸収優先/吸収済みだけ現在還元 | R05 AC29 C32 | 無料化ではなく過去義務の訂正、境界をprobeで検証 |
| M-09 | Accepted: cap0は予約0を拒否する理由でない | VerifiedNoCharge+金銭0+本人余力を許可、負残高/guardは停止 | R05/R08 AC30 C33 | 負残高でも無料許可案は既存安全停止との一貫性を優先し不採用 |
| M-10 | Accepted: 全能力の手入力は開始負担 | LLM_INTEGRATION/CONFIGURATION/UI、出典/検証区分付き同梱profile、欠落だけ高度設定 | NFR02 AC31 C34 | 未検証モデル・古い価格を確定にしない |

設計採用案: M-08は未吸収から減額し実吸収済みのみ現在還元。過去だけ訂正は過大控除が残り、全額現在還元は未吸収を二重creditする。M-09の負残高では無料も停止、0残量無料許可と区別。仕様の変更はなく既存安全基準の明確化。guard中の課金結果照会は汎用例外を避け禁止する。

Phase 0の検証結果・再レビュー・Phase1判断は[SUMMARY](../../verification/phase-0/SUMMARY.md)へ記録する。probeの成功を実モデル・未試験OSの保証にしない。
