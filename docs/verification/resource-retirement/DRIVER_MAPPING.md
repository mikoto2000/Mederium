# 旧Driverを外す前の対応確認

C4b・R29〜32。通常applicationのimport/構成はResourceDriverであり、旧driver moduleの外部参照はPower adapterの旧sink/enumだけだった。cratesの他production source・integration tests・verificationのRust参照を検索し、旧Actorの起動経路が通常Appにないことを確認した。旧Actor本体を外す前にPowerの共用enumを分離し、実G2 sinkで再検証する。

| 旧Driverの責務 | 残すG2経路・証拠 |
|---|---|
| Start/Pause/Stop、排他・処理終了待ち | resource_driver、operation_context、scheduler。C4a Native281件および新Driverの停止/lease/context/scheduler試験 |
| power通知 | powerのNativePowerSink for ResourceDriver、専用PowerEvent。G2 sinkのunitと所有HWNDの合成通知/解除試験 |
| ターン準備・全員判断・抽選・公開 | resource_turn_runner/engine::resource_turn/generation2::turns。cohort・支払済みfact・正常/失敗・単一公開・LCM抽選のC3証拠 |
| 会計/Unknown/個別復旧/Memory | resource_ledger/resource_gateway、G2 Memory runner/recovery。C1/C2/C3の口座別receipt・元head保全・固定TLSと有限承認の証拠 |
| 旧Mock/住人予算/金銭の実行 | 新仕様で廃止。現行UI/IPCに入口を戻さず、旧Actorとともに撤去する |
| 旧MockのA性能基準・観測不変性 | 当時の基準/ソースcommit/ログを履歴として保持。G2同条件の再測定と観測不変性はC5で実施し、旧Actorをそのためだけに製品へ残さない |

これはSource全層の撤去完了を示さない。Storage/Memory/transportの共有処理は一層ずつ別に確認する。実LLM/有料API・実スリープは実行しない。
