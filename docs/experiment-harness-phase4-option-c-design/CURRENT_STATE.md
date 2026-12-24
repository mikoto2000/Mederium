# 現行機能と要求の対応表

[設計索引](README.md) · [用途](USE_CASES.md) · [基本設計](DESIGN.md)

全行の調査基準は 2026-12-22 JST の [main fa1d93cb424e2554ba7062f742f33ae87b6c6604](https://github.com/mikoto2000/Mederium/tree/fa1d93cb424e2554ba7062f742f33ae87b6c6604)、製品 0.1.0。worker の契約は `mederium-resident-memory-v2`、G2 schema 52。版番号だけで実行互換性は決まらない。履歴の試験は当時の版で通った範囲に限る。この SHA でバイナリを作成・再認定したという意味はない。

## 調査版と実行できる版

**管理下でそのまま実行できる worker は固定基点 [d5d8dc41d2328e729e218e6a3c047b9b45bde7ac](https://github.com/mikoto2000/Mederium/commit/d5d8dc41d2328e729e218e6a3c047b9b45bde7ac) に限られる。** `managed_worker.py` の `BASE` は対応表 v1 の gitSha にこの値を要求する。単なる記入例ではない。固定版のファイル名は `mederium-experiment-dev.exe`。管理者が独立に作成・保護した対応表を信頼する方式で、SHA 欄だけでソース由来を証明する仕組みはない。

`git diff d5d8dc4 fa1d93c` では、worker 本体の `experiment/mod.rs`、`artifacts.rs`、`admission.rs`、`offline.rs` に差分はない。一方、Native の resource_payload、resource_turn_runner、resource_driver/experiment_offline、transport と統合試験に差分がある。build.rs の `experiment_build_id` は Desktop の src を含むファイル群と target から指紋を作る。固定版の受入を最新 Native に転記できない。#200 の別指紋拒否と F の gitSha 不一致拒否を維持する。以下は最新 main の実装調査と、各受入時点で確認した契約の対応関係。

### 固定版 A/A に入る前の照合

現時点では **事前照合未確認、A/A 着手準備 NOT READY**。ソースの固定 SHA と既存の受入記録は確認した。過去の #198 作業領域には同名 exe があるが、当該実体が保守担当が承認した固定版であること、SHA-256、compatibleBuild、独立対応表、両者の保管と有効な承認の組は特定できていない。同名ファイルを起動せず、対応表も作成していない。

1. 保守担当が検証・保護された `mederium-experiment-dev.exe` の絶対パスと独立管理の v1 対応表、承認記録を提示する。gitSha は `d5d8dc41d2328e729e218e6a3c047b9b45bde7ac`、target は `x86_64-pc-windows-msvc`、feature は `experiment-dev`、定義契約は `mederium-resident-memory-v2`、製品版0.1.0、schema 52。
2. 操作担当は保護されたパスと来歴を確認し、実体から独立に得た SHA-256 を対応表の binarySha256 と照合する。ビルド記録と compatibleBuild、静的契約と hello、同一ビルドの親 checkpoint と復元先を既存 verifier で照合する。取得と照合、実行の個別承認を分ける。比較用の権限は新規試行に限り別途確認する。
3. 不在、不一致、証拠なし、古い承認の流用が必要なら開始しない。利用者に保全対象の所在提示または別の進め方の承認を求める。最新版の実体を固定版とみなす対応表、互換照合の省略、旧成果の上書きを禁止する。

## 判定と追跡方法

「対応済み」は実装と受入証拠あり。「組合せで対応可能」は既存部品で構成できる。「設定・手順整備のみ」は運用の固定で足りる。「部分対応」は保証の一部が欠ける。「未対応」は実装が要る。「対象外」は案Cで扱わない。「未確認」は検証または設計を要する。右端に不足と次の作業を示す。否定的な判定で挙げる試験は隣接機能または拒否の証拠。空白を成功扱いしない。

以下は各表のソース・試験の接頭辞。T は `test_experiment_名前.py`。比較元は [Phase 0](../experiment-harness-phase0/README.md)、[4-A 時点の棚卸し](../experiment-harness-phase4-design/CURRENT_STATE.md)。特に [#198](https://github.com/mikoto2000/Mederium/issues/198) と [#200 の統合候補検証](https://github.com/mikoto2000/Mederium/pull/200) で成立した managed fork を含めて再判定した。

|略記|参照|
|---|---|
|E|[評価 CLI](../../scripts/evaluation/__main__.py)、[managed_worker.py](../../scripts/evaluation/managed_worker.py)、[fork.py](../../scripts/evaluation/fork.py)、[reporting.py](../../scripts/evaluation/reporting.py)|
|H|[制御](../../scripts/experiment_harness/core.py)、[campaign.py](../../scripts/experiment_harness/campaign.py)、[mederium.py](../../scripts/experiment_harness/mederium.py)、[成果物](../../scripts/experiment_harness/artifacts.py)、[集計](../../scripts/experiment_harness/mederium_analysis.py)|
|D、W|[Desktop](../../crates/mederium-desktop/src)、その [experiment](../../crates/mederium-desktop/src/experiment) の [mod.rs](../../crates/mederium-desktop/src/experiment/mod.rs)、[artifacts.rs](../../crates/mederium-desktop/src/experiment/artifacts.rs)、[approval.rs](../../crates/mederium-desktop/src/experiment/approval.rs)、[admission.rs](../../crates/mederium-desktop/src/experiment/admission.rs) と [下位モジュール](../../crates/mederium-desktop/src/experiment/admission)|
|T、F、J、G|[Python 試験](../../scripts/tests)、特に [F fork_preflight](../../scripts/tests/test_experiment_fork_preflight.py)、[J campaign_acceptance](../../scripts/tests/test_experiment_campaign_acceptance.py)、[G 台帳競合試験](../../crates/mederium-desktop/src/experiment/admission_contract.rs)。[運用手順](../experiment-evaluation/MANAGED_EVALUATION.md)、[Phase 2 検証](../experiment-harness-phase2/VERIFICATION.md)、[B1 統合後](../experiment-harness-phase4-b1/POST_MERGE_REGRESSION.md)も参照|

## 開始と状態の保全

|要求|判定|実装と確認範囲|制約・必要作業|
|---|---|---|---|
|正規 Fresh|対応済み|H `validate_mederium`、W `initialize_store`、D `resource_driver/experiment_offline.rs`、J・T worker_cli。world、place、1〜32名、revision 0、定義 digest、承認参照から隔離 G2 を生成。参加時評価も Native|定義のみを渡す。実績や既存 DB の移入は禁止。比較用の合成定義を固定|
|管理起動と版|対応済み|E managed_worker、[build.rs](../../crates/mederium-desktop/build.rs)、F・#200。Windows x86_64-pc-windows-msvc、experiment-dev、絶対パス、信頼別置の対応表と SHA-256、gitSha・compatibleBuild・静的照会と hello を照合|パスと実体を固定。別 build 拒否の実績あり。新基点の登録は管理側の明示的な変更と再受入を要する。旧表を上書きしない|
|確定境界の保存|対応済み|W artifacts、mod、H collect、J・T artifacts。フェーズ target 到達、静止、イベント同期後に一時領域で `VACUUM INTO`、検査・公開。最大16件、DB 512 MiB 枠|保存成功の receipt が必要。ディスク不足、未完了、版違いで中止。元 DB の代用コピーは禁止|
|内容と除外|対応済み|W artifacts の生成・検証、T artifacts・F。`state.sqlite` に正規履歴、記憶、元気、世界消費、過去 execution・usage・参照・イベント。credential 状態・操作を除き必要な版情報を保持|外部台帳、vault、Python journal、収集ファイル、プロセス内の時計・乱数状態は独立。DB 自体は本文を含み得る。秘密除去を公開許可にしない|
|manifest と真正性の範囲|対応済み|E `preflight / verify_native_source`、W artifacts、F。manifest v1 の種別、起点 trial・実験・artifact、版、構成 revision、正常数・最終番号、使用量、watermark、ファイル hash。操作要求の正規 bytes・digest・応答・親 DB 行と初期化を照合|`planDigest` は Native 初期化の digest。journal の全計画 `definitionDigest`、定義集合 `definitionsDigest` と使い分ける。2ファイルを固定し余剰・欠落を拒否。全記録同時改変への署名保証はない|
|安全な復元|対応済み|W `restore_checkpoint`、E `restore_child`、F・J。別 trial、新規空領域、expectedRevision 0。元 ID・checkpoint・manifest digest 等を束縛し同一操作を照合。観測予定を消し、子 ownerEpoch、次 revision、restore receipt を記録。再読込し Paused・readyStopped|操作衝突や不完全な書込みを成功にしない。元の時点以降の履歴や外部許可は復元されない。実効入力の同値検証は別途必要|
|未確定処理・異常終了|部分対応|W artifacts の DB 検査、W `reconcile_interrupted_advance`、T worker_cli・G。実行意図、開いたターン、held、未処理制御・整理・計数、通信・結果・必要口座の未確定等を検査。未送信確証は区別|正規 checkpoint 成立だけで親のその後や外部の静止は保証されない。元操作の復旧と全試行の照合を先行。未解決なら保留|
|旧版・異版間復元|対象外|F の worker 不一致拒否、[旧資料と新観測の検査](../experiment-harness-phase3a-regression/AR03_FINAL_VERIFICATION.md)。旧 journal の参照・復旧と現行 worker への復元は別契約|承認済み互換組以外は停止。独立 Fresh または別途検証した移行を選ぶ|

## 分岐と進行

|要求|判定|実装と確認範囲|制約・必要作業|
|---|---|---|---|
|停止済み親からの managed fork|対応済み|E fork、H Journal、F。計画 v1、管理 journal v2 と隣接 `.plan.json` を検証。Paused / Stopped / Completed、control・pending なし、指定済み完了 phase の checkpoint、進捗が target 以上。CLI の phase は1始まり|非管理 v1、回復待ち、未完了・receipt 不一致を拒否。最終地点を復元しても先にない区間の追加はできない|
|親非改変と子分離|対応済み|F `test_capture_free_fixed_plan_through_both_entrypoints` で親 journal・G2 の bytes、子の2・3区間、report、events、親の後続運転を確認。J `test_capture_free_managed_fake_fork` は完了親の途中地点から子1本、親予算不変|試行別 DB・journal・出力先。共有台帳全体は進む。親を同時運転しない。両試験の条件を統合して再確認|
|同一地点の兄弟2本|未確認|E restore_child は宛先ごとの新規作成。F・J に単一子の証拠。公開された親を消費する操作は見当たらない|2回呼ぶ構成は可能と見込む。兄弟間の grant・lease 重複、片側停止、親と他子の不変、累積枠を実証するまで未受入|
|子の権限と資源|対応済み|E `check_grants`、W `switch_projection / budget_for`、J。境界までの grant 一致、以降の有無維持、親にない ID と lease、lease 以外の資源条件一致。旧 grant は復元元との読取照合。子は登録前 usage 空・試行消費0、専用割当後に継続|親の実績は履歴。再送権や消費済み枠は複製しない。HTTPS は W `Frozen::inherit` の target 列照合、子の承認・必要な vault が別途必要。T https のループバック試験は子別 credential・承認・割当を扱う。HTTPS 兄弟の成立は未確認|
|固定計画の同条件反復|組合せで対応可能|E `comparable_plan`、F・J。両計画全体から各 grant と所定の切替 approvalRef を除いて比較。子向けの再承認を伴う同条件の続行が可能|後続 grant・lease 等は子に再発行し、実効条件の一致を別照合。全 JSON が同一という意味ではない。現行比較は grant 本文全体の一致や兄弟横断の一意性を保証しない。比較では許す更新を狭め、二子は追加検証する|
|本文収集付き fork|未対応|E `reject_capture`、F `test_capture_rejected_before_static_query_or_child_creation`。親・子のいずれかの setup.baselineEvidence またはどの区間でも options.capture が存在すると `ForkCaptureUnsupported`|後続区間だけでも不可。試行別許諾、出典、ページ・再開・重複処理を別設計。確定済み計画から削除しない|
|自由交流・上限・終了|対応済み|H core, campaign、W `run_to_target`、[Native 試験](../../crates/mederium-desktop/src/experiment/integration_contracts.rs)。1〜128区間、定義1 MiB、絶対 target は昇順の正整数、定義上最大 2³¹−1。spoken＋silent のみ加算|容量・時間・予算の方が先に尽き得る。失敗・中断・物理番号を別記。最終区間完了と資料完全性を分離|
|外からの固定入力|未対応|H `validate` と `validate_mederium`、T definition_contract、[D05](../experiment-harness-phase4-design/DECISIONS_REQUIRED.md)。初期定義固定と自由進行は可能|指定ターンへの一回限りの介入と消費 receipt は別契約。MVP は介入なし|
|停止・中断・再開|部分対応|H campaign、W mod、T campaign・worker_cli。区間境界で Paused、pause / stop 要求、Interrupted、Blocked、Completed を区別。操作記録照合後のPaused・Interrupted 等からの resume と別試行への restore を提供。Stopped・Blocked・Completed は同一試行の終端|停止要求時点で実行中の通信消滅は保証しない。中断を正常完了にしない。兄弟の連動停止・人手確認を追加|
|所有権・同時数|部分対応|H `Journal.owner`、W isolation、G、T worker_cli。journal の owner、試行ロック、worker の実行中操作、資源キーの競合を制御。制御要求は mailbox|全試行を束ねる並列数設定ではない。単一ホストで同一キー排他、親・子を直列化し、失効だけで横取りしない|
|seed・時計の指定|未対応|W `Driver` は SystemClock / SystemRandom。Native 試験にテスト時計・乱数あり、T definition_contract の定義に指定欄なし|入力条件と観測時点を固定。乱数位置・時刻の再現や実生成の完全一致は約束しない|

## 停止時の比較変数

根拠は H `validate_mederium / validate_https_model / change / _check_switch`、W `switch_projection / apply_switch`、E `comparable_plan`。T worker_cli の切替失敗、T https・baseline、J の切替、F の計画差分拒否が対応する。表の「復元後」は既定の次区間での操作。現在は **いずれも親子別の自由変更不可**。

|変数・判定|現行／復元後の範囲、再承認|入力・出力・記憶・会計への影響、必要作業|
|---|---|---|
|モデル・部分対応|事前登録した組へ停止時切替可。Fake 初期＋最大8候補、HTTPS 最大9。profile と connection は各々一意。予算ありは全員一括。復元後も同じ予定だけ。切替先 grant と資源が必要|要求・応答・将来の記憶と消費が変わる。切替直前後の住人、元気、記憶・job、最終番号を照合。製品規則を保ち、比較用に後続の組選択を限定追加|
|推論設定・部分対応|Fake 候補は summary の responsesNone / nonReasoning の限定形。HTTPS は能力版・根拠と confirmed.efforts 等に従う。登録済み組の切替のみ、再承認|要求内容、推論込み出力と上界、整理結果が変わる。独立ノブはない。別の許可差分と能力検証が必要|
|用途別モデル・未対応|decision / utterance / summary の reasoning 値とモデル分離は別。予算付きの用途別モデル割当・復元後変更なし|入力先、記憶出典、料金が分かれる。製品の経路定義、用途別承認と会計の別設計|
|温度等・未対応|実験 DTO に自由指定なし。復元後も不可|生成分布と記憶の再現性に影響。製品側の対応、wire・能力・再承認を要するため除外|
|出力上限・部分対応|HTTPS 登録時に context 内で指定。Fake grant は実効値512に一致させる。任意の上書き不可|切断、補正、整理失敗、予約額が変わる。別条件の承認・上界再計算が必要。初版固定|
|ターン間隔・設定・手順整備のみ（Fresh）|world.intervalSeconds は1〜86400。定義 digest と承認を取り直して独立開始。復元先変更は未対応|時間、元気回復、履歴、期間会計が変わる。既存仕様のまま同値固定|
|記憶設定・未対応|正規の評価済み容量や head は継承。整理方式や容量の注入、途中切替なし|将来入力、消費、保持内容と前提が変わる。別版での独立開始・再承認か固定素材研究へ|
|製品・アルゴリズム版・対象外（異版復元）|compatibleBuild 等を固定。変更は新しい対応表と独立承認|状態解釈、出力、検証と会計に波及。互換契約なしの復元を拒否し、製品改修の効果は独立系で測る|

## 予算・送信・復旧

|要求|判定|実装と確認範囲|制約・必要作業|
|---|---|---|---|
|実験全体・子別・一通信|対応済み|W admission `insert_grant / available_for`、G、J。checkpoint 外の `admission/budget-v1.sqlite` の scopes に experiment と trial の額・tokens・requests を固定。同一キーの異額を拒否。held＋spent を両枠から控除して ceiling（要求1）を照合|同じ台帳と experimentId が必須。親分を含む。budgetStatus は試行別額。実験全体は参加 trial の完全な集合と試行別額を静止境界で照合して集計し、最終予約の保証と区別する。別 ID・別台帳を束ねない。全分岐の正常数合計は計画から算出|
|目的・データの許否|対応済み|W `Grant::matches`、admission/dispatch、T https・G。モデル、接続・版、経路、用途、入力種別、wire 長・出力上限を照合|承認文字列だけで実際の用途を決めない。Fake は無予算でも動く経路あり。比較入口では全区間 grant と資源を必須化|
|用途・理由別回数と再試行|未対応（独立枠）|W admission、D resource_turn_runner の DecisionCorrection、T https・G。計数と生成は別予約。判断の補正は失敗別に元要求から追加の補正段階を通り、整理の分割等もあり得る|同一 execution の再送は0回。別 ID の追加生成を初回と用途名だけで区別できない。stop-first は内部呼出回数を制御しない。必要時は既存予約 transaction に理由・親・回数枠を追加|
|送信前上限と実測|部分対応|W admission/dispatch `before_wire`、pricing、G・T pricing_evidence、[料金契約](../experiment-harness-phase2/BUDGET_AND_SETTLEMENT.md)。要求・最大 tokens・最大額を最終送信前に一括予約。明細確定、保守消費、保留を区別|実効上界は入力制限、推論込み出力、単価・固定加算の証拠に依存。bytes 換算・実測閾値では保証不能。Fake の合成値を実料金に使わない|
|期限|部分対応|H `_drive_operation` の timeoutSeconds は操作単位1〜86400秒。W offline と D resource_driver/experiment_offline の transport 初期値は接続／本文 idle／総計が Fake 1／1／2秒、HTTPS 10／30／120秒。D resource_gateway の生成は接続設定も適用。T monitor・Gateway の timeout 試験|grant 終期、lease、監視失効、応答待機、通信期限は別。全子の完了・解放まで保証する時計はない。共通発行終端を固定し、待機超過時も照合|
|Unknown・再調停|対応済み|W admission/reconciliation、G の reopen・unsent、[精算記録](../experiment-harness-phase2/VERIFICATION.md)。execution 一意、G2 通信・結果・使用量・各口座を確認し外部精算。未送信確証、明細承認、同一 operation の receipt を使う|usage 未解決、超過、未完調停は実験内の新規予約を阻止。DB 間は一括 commit ではない。片側完了は証拠から再照合し、欠測を0扱いしない|
|先行完了・残存生成|部分対応|W admission/resources・lifecycle・monitor_contract、G owner_loss、T monitor・managed_lease。競合、撤回、停止、割当解放の確認がある|予約解消・ローカル停止・外部 drain は独立。全生成の終了や外部並列度は未証明。要求別完了または排他的 drain 等が得られない場合は次の子も止める|

## 観測と再現資料

|要求|判定|実装と確認範囲|制約・必要作業|
|---|---|---|---|
|計画・manifest・系譜|組合せで対応可能|E fork・reporting、F。確定計画、試行 ID、sourceTrialId、sourceDefinitionDigest、phase、checkpoint receipt、manifest、worker 対応表を対応付け可能|比較集合の一括 manifest はない。既存ファイルの参照・digest と実行順を運転記録へまとめる|
|定期・切替観測|対応済み|H `verify_collected`、W artifacts・memory_observation、T observation_contract・J。各区間内の昇順 observeAt、切替前後各1、初期分を含み計128以下。元気、容量、記憶使用量、進捗、job 等|capture なしでも可。Baseline 固有の初期・異常時観測は前提にできない。子は復元以降の完了区間と観測契約を検証|
|確定、発話、利用量、時間、理由|部分対応|W `sync_events`、H summarize、E report、F・T worker_cli。turnCommitted / turnTerminated、timeline、energySettled、executionUsage の revision、経過・生成時間、停止理由。履歴のある試行で壁時計を算出|履歴・生成時間欠測あり。イベントには継承分を含み得る。子ごとに元の ID 集合を差し引き外部試行別台帳と突合。elapsedWallMs と実処理時間を分離|
|資格・抽選・入力同値|部分対応|D resource_turn_runner、W artifacts、Native 試験・[#214](https://github.com/mikoto2000/Mederium/pull/214)。通常処理は実行される|候補全員の理由・乱数消費位置・本人別入力を report 単独で立証できない。必要な特性試験だけで比較し、未取得は不明|
|会話・行動本文、記憶本文|部分対応|W capture・source_manifest、T memory_sources・J。非分岐で個別承認された公開履歴や整理資料・出典ページを収集可能|分岐はメタデータ中心。本文比較を採用対象にしない。DB 直読による収集制限回避は禁止|
|結果・欠測・再現手順|設定・手順整備のみ（個別試行）|E reporting、F・T artifacts。status / report / artifacts / events。Completed と照合結果を分け、出力先は排他作成。計画・対応表・コマンドと対で保管|materialsComplete は計画に対する充足。未要求の本文、比較妥当性は含まない。未到達・未要求・破損・未報告を分け、欠測率を併記|
|匿名化・評価者向け票|対象外（実行層）|[既存採点](../../scripts/evaluation/scoring)、#200 の固定合成採点。D11 により追加本文保存は既定無効|実試行の自動匿名化・盲検は未確認。対応表分離・閲覧者審査・採点は評価側の別工程|
