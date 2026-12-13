# 現行機能と境界

調査点は [dc8f8ac](https://github.com/mikoto2000/Mederium/tree/dc8f8acad91112cad385ab78940da63e0de2a8bf)。行はこの版の目印。**対応済み**は表に書いた限定的な機能、**設定で対応可能**は既存の許可範囲で指定できるもの、**部分対応**は再利用に差分が必要なもの。**未対応**は新契約が必要、**対象外**は別の担当、**要確認**は根拠不足を示す。記載したテストのうち今回実行した範囲は[検証記録](TEST_PLAN.md)を参照。関数の存在を結合試験の合格には数えない。

利用者レビュー後の採用方針と MVP の範囲は[判断記録](DECISIONS_REQUIRED.md)を参照。この棚卸しで扱うコードは調査基点の版。

通常入口の G2 移行検査は、正規系列に加えただけの表を拒否する根拠にならない。研究 DB の永続識別と副作用前拒否は新規契約。[B1 の検証境界](INITIAL_STATE_AND_BRANCHING.md#永続形式と通常版の拒否)

## Python の実行管理

P は [scripts/experiment_harness](../../scripts/experiment_harness/)、T は [scripts/tests](../../scripts/tests/) の `test_experiment_*.py` の `*` 部分。特記しない限り現行 Mederium 経路を評価する。

|項目|判定|現行の入口と限界|関連 T|
|---|---|---|---|
|宣言的定義・凍結|対応済み|[core.py](../../scripts/experiment_harness/core.py) の read_json / validate / FrozenPlan。重複キー・非有限数、未知欄等を拒否。v1、1 MiB、1〜128 phase、昇順絶対 target。setup 内の意味は製品側|harness、definition_contract|
|実行順・比較集合|部分対応|campaign.py の run_campaign / _drive は1 journal を直列進行。initialize / change / advance / collect を注入。比較集合全体の均一性、条件別残枠、複数 journal の完了判定は持たない|campaign、campaign_acceptance|
|操作と中断|対応済み|core.Journal は SQLite の凍結計画、snapshot、operations、control と OS owner lock。intent を先に保存し accepted / finish、pending を復旧。worker 側 receipt と突合。CLI の再要求と生成の再送は別|harness、protocol、worker_cli|
|任意の進捗単位|部分対応|core は adapter / unit を文字列として保持。T campaign の Synthetic は completed_issue、25中断→50→100、articles を返す。一方 [__main__.py](../../scripts/experiment_harness/__main__.py) の load_plan / execute / fork、report は Mederium を直接呼ぶ|campaign、harness|
|停止方針・期限|設定で対応可能|core.Policy は製品の blocking を覆せない。mederium.py の validate_mederium、Mederium._drive_operation は timeoutSeconds 1〜86400、採取は別の900秒枠。全分岐の実行期限とは別|harness、campaign、protocol|
|採取・評価|部分対応|Mederium.collect、artifacts.CaptureSet / EventRange、baseline_evidence.verify、mederium_analysis.summarize、report。評価名は public / memory / turns に限定。評価器の任意差し替えや匿名票出力 API はない|artifacts、archive、memory_sources、observation_contract|

## Rust 製品との接続

D は [crates/mederium-desktop/src](../../crates/mederium-desktop/src/)、W は [D/experiment](../../crates/mederium-desktop/src/experiment/)。以下の Rust 試験名・ファイル名はこの範囲から辿れる。

|項目|判定|根拠と制約|既存の試験・確認箇所|
|---|---|---|---|
|隔離 DB とプロトコル|対応済み|D/experiment_dev_main.rs の Windows 専用入口、W/mod.rs の serve / Worker::handle、W/isolation.rs の Trial::claim / pin_trial / PrivateSecurity。既知フォルダー、試行ごとの G2、所有権・再解析点・ACL、共有台帳を分離。継承 stdio JSON Lines v1、1行1 MiB|isolation.rs、T protocol・definition_contract|
|Fresh|対応済み|P/mederium.py:85 validate_mederium と W/mod.rs:122 Initialize::approved、Worker::initialize_store。mederium-resident-memory-v2 の原文・版と許諾。空状態で登録し D/resource_driver/experiment_offline.rs:374 start_experiment が未評価の持続力と記憶力を扱う。Pending なら評価を要求。通常の予算付き Fresh では Stamina と MemoryTraits の許可が必要。固定能力注入欄なし|T definition_contract、https の distinct_memory_axes|
|停止中のモデル変更・自由交流|設定で対応可能|Mederium.change、Worker::preview_switch / apply_switch、run_to_target、ResourceDriver::tick_experiment。許可済み設定内の切替と通常の自由進行。全員の発話やターンごとの一定件数は保証しない|T worker_cli、campaign_acceptance|
|正常ターン上限|設定で対応可能|W/mod.rs:1063 advance と run_to_target、D/resource_driver/experiment_offline.rs:485。spoken / silent の絶対数で次の着手を抑止。失敗・中断は別。複数試行合計の上限は別途必要|W/integration_contracts.rs の reaches_500_and_600_without_starting_an_extra_native_cycle|
|正規 checkpoint と復元|対応済み|W/artifacts.rs の checkpoint / verified_checkpoint / verify_database、W/mod.rs:1730 Worker::restore_checkpoint。DB・manifest・digest、同一実験と compatibleBuild、世代、停止、復元先と来歴を検査。新試行は Paused。観測 JSON は不可|T worker_cli、W/artifacts.rs|
|比較分岐|部分対応|P/__main__.py:251 fork と W/approval.rs:121 Frozen::inherit。既存 checkpoint の lineage と到達点を引き継ぎ、権限を再取得する経路。任意の親状態や記憶だけの変更は許さない|T worker_cli の multiphase_worker_collection_and_stopped_fork|
|研究固定状態・固定経験導入|未対応|W/mod.rs の Initialize / Restore、閉じたメソッド集合。任意の過去状態はどちらの入力でもない。D/memory/snapshot.rs の head_in は既存の正規出典に依存|T definition_contract の反例は既存入力のみ|
|固定イベント・公開問いかけ|未対応|D/scene_storage.rs の apply_theme、generation2/scene.rs の load_in に公開待ちの処理はある。実験用に話者・宛先・投入順・境界を束縛した一度限りの問いかけ操作はない|W/mod.rs:718–754、既存の公開履歴試験では未証明|
|乱数・時計|部分対応|W/mod.rs:48 の Driver は SystemClock / SystemRandom 固定。D/resource_driver.rs の ResourceDriver は差替え可能、resource_turn_runner.rs の uniform_below_u128 と arbitrate へ渡す。分岐ごとの固定・再開位置は指定不可|W/integration_contracts.rs、D/resource_driver.rs テスト|
|予定観測・記憶整理資料|対応済み|W/artifacts.rs の capture_scheduled_at / observe_current、memory_observation.rs の measure、archive.sql、baseline_capture.rs、source_manifest.rs。通常の確定由来のみ。研究起源の表現は別途必要|W/memory_observation_tests.rs、capture.rs、T memory_sources|
|生応答・独立再生|未対応|本文採取は公開履歴・記憶素材が対象。D/transport.rs の応答処理・usage と W/capture.rs に汎用の承認付き生本文保全・再生契約はない|T archive、artifacts は限定採取の証拠|
|匿名票・正解・採点|対象外|評価側に置く。製品や campaign の必須欄にしない|研究側の試験と区別|

## 通信と会計

|項目|判定|根拠と制約|関連回帰|
|---|---|---|---|
|総要求・トークン・金額|設定で対応可能|W/admission.rs の Grant、Ledger::insert_grant / available_for。experiment / trial の共通上限と1通信 ceiling。計数も別予約。共有には同じ実験 ID と同一台帳、整合した上限が必要|W/admission_contract.rs、T pricing_evidence|
|用途別禁止|設定で対応可能|Grant::matches が purposes と data を照合。指定外の用途を拒否できる。現行 valid_scopes は文字種・件数・長さを検査し、製品の全用途辞書との一致までは証明しない|admission_contract、T https|
|用途別回数・条件別枠|未対応|一回の requests は1。Grant に byPurpose や条件軸の累計枠なし。phase は権限の照合単位。個別の枠を試行総額で代用できない|同上、用途別競合試験は新規|
|訂正・追加生成の禁止|部分対応|D/resource_payload.rs の DecisionCorrection::for_failure / correct_decision と resource_turn_runner.rs:205–269。行動種別・出力上限補正も Decision。Summary の分割や追加処理も用途だけで識別不可|D/resource_driver/tests/registration_contracts.rs、responses_payload.rs|
|並列度・先行未精算|部分対応|campaign は直列。Ledger::available_for は同一実験の未解決予約等を拒否。G2 の dispatch_order は全応答待ちを直列化しない。D/memory/resource_runner.rs に JoinSet。外部の残存生成や任意並列上限とは異なる|admission_contract の parallel_calls、D/resource_gateway.rs の dispatch_order 試験|
|全体・一通信期限|部分対応|Grant の期限、監視期限、D/transport.rs の TransportLimits、ResourceGateway::generation_limits。実験 gateway の初期値は接続10秒、本文 idle 30秒、総120秒。生成は接続設定も参照。全分岐終了・drain 余裕を含む期限ではない|D/resource_gateway.rs、T monitor|
|用途別推論|設定で対応可能|P/mederium.py:234 validate_https_model、W/https.rs Capability::reasoning。decision / utterance / summary と根拠版。#144 後の confirmed.efforts も確認。全用途自由指定ではない|T baseline、https|
|DEV HTTPS・ローカル HTTP|対応済み／未対応|Model::register、Grant::validate、Python の3か所で HTTPS。D/route_policy.rs が通常版で扱う LAN HTTP は DEV 権限にならない|T https、[DEV 構成](../experiment-harness-phase3a-regression/DEV_FIXTURE_TESTS.md)|
|凍結 wire の照合|部分対応|D/resource_gateway.rs の guard_experiment、W/admission/dispatch.rs の DispatchBudget::actual_request / DispatchReservation::before_wire は実際の body と宛先を照合。独立したシナリオの期待値、許された原因・順序との照合は不足|T https、W/admission_contract.rs|
|Unknown・精算・調停|対応済み|Ledger::settle_in、W/admission/reconciliation.rs、G2、usageReconcile。根拠のない解放は不可|admission_contract、T https|
|監視・停止・解放|対応済み|P/monitor.py tick / halt、W/admission/managed.rs、W/admission/lifecycle.rs の monitor_stop / transition_with_clock。署名・失効・owner 喪失・drain 証拠|W/monitor_contract.rs、T monitor・managed_lease|
|Fake と最終予約の結合|部分対応|W/offline.rs:45,133 の FixtureWire は D/transport.rs:522 send_inner で生の I/O だけを置換。予約付きなら before_wire を通るが未設定でも模擬応答可能。新しい研究試行では未設定の拒否が必要|W/integration_contracts.rs、T campaign_acceptance・https|
|707e の完了証拠と実運用|要確認|現時点の個別 execution 対応、他用途との競合、管理者の証明能力はコードから確定できない|実環境調査なし|
