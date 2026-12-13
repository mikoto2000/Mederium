# 既存の直列 campaign を拡張する案

**採用した基本構成。** 型・保存形式・停止理由の最終仕様は段階ごとに確定する。 新しい製品ランナーは作らない。Python が分岐の予定と証跡を所有し、Rust DEV が各試行の事実と実送信の可否を決める。外部台帳は checkpoint の巻戻し対象に含めない。

~~~text
条件・入力の manifest ──→ 比較集合の索引（Python、直列）
                            ↓ 同じ experiment、新しい trial ごとの Journal
                       run_campaign ──→ 製品別 CLI adapter
                                              ↓ 継承 pipe / JSON Lines
認可された素材 ──→ DEV 入力検証 → 隔離 G2 → 通常の Driver・Turn
                                       ↓                ↓
                             操作と出典の receipt   Gateway / wire 照合
                                       ↓                ↓
                               検証済み成果物     外部台帳 → Fake または承認済み経路
                                       ↓                ↑
                               評価用アダプター     独立発行元の証拠
~~~

## 外部契約の差分

- 現行 v1 を変更せず、比較用の版付き envelope を追加する案。別ファイルの manifest を既存計画から無断で読ませない。共通欄は experiment、adapter と capability 版、進捗単位、順序付き分岐、初期状態参照、入力列、方針、公開可能な評価出力種別。条件と成果物参照は版・種別・バイト数・SHA-256・出典を持つ。製品本文は別の私有成果物に置く。
- 比較集合の正規 manifest から親 digest を求め、各子の不変計画には親 digest、分岐キー、子 ID、親状態・差分・実効状態、入力列、時計・乱数、能力、予算・採取ポリシーを束縛する。親に子の確定後 digest を再帰的に含めない。実行時の進捗と証拠は別索引。評価キーは運転側から到達不能にする。
- `core.validate` の共通構造と adapter 固有検査を分離し、CLI の load_plan、実行、fork、report は登録済みの adapter に委譲する。既存 initialize / change / advance / collect の順序を維持。拡張は初期状態の検査・受理、境界入力適用、実効状態・送信可否・取得物の検査に限る。アダプターは静的に明示登録し、定義から任意コードやコマンドをロードしない。
- 既存の worker 版確認、hello の protocolVersion、definitionContract、observationContract、capabilities と compatibleBuild を再利用。新しい初期化・入力操作と理由付き予約を独立に交渉する。旧 worker、未知の版・単位・目的、未対応の組合せは DB 取得・外部操作前に拒否。JSON Lines の厳密な要求・応答、1 MiB の制約を維持。大きな入力は隔離領域内の検証済み参照で渡す。
- WORLD・PLACE・SOUL の製品定義 v2、モデル設定、研究状態の schema は別に管理する。正規定義に任意の拡張欄を入れない。新形式が必要なら明示版と fixture を両言語で追加し、旧型を暗黙変換しない。

### 言語に依存しない照合

[既存の規約](../experiment-harness-phase2/JOURNAL_AND_RECOVERY.md)を引き継ぐ。パイプは UTF-8、LF 終端。制御用 JSON は BOM なし、整数と真偽を区別し、未知欄・重複キー・非有限値を拒否。正規化はオブジェクトのキーを Unicode 符号位置順に再帰ソート、配列順は保持、空白なし。Unicode 正規化をせず非 ASCII をそのまま用い、引用符・逆斜線・制御文字を JSON 規則でエスケープする。正規データとファイル原文・実 wire を別々に SHA-256 小文字 hex で束縛する。改行や明示 null を補正しない。UTC は Unix epoch からの整数ミリ秒、処理期限はプロセス内の単調時計。順序の照合は操作 ID、revision と sequence による。

[JSON](../../scripts/experiment_harness/examples/canonical-json-v1.json)、[台帳](../../scripts/experiment_harness/examples/admission-v8-contract.json)、[製品定義](../../scripts/experiment_harness/fixtures/product-definitions-v2.json)、[記憶容量](../../scripts/experiment_harness/fixtures/memory-capacity-v1.json)のベクトルを基準に、比較用の共通射影と承認 digest の期待値を将来追加する。プロセス固有のオブジェクトは永続化しない。

## 1ターンの通り道

|段階|正本と拡張位置|
|---|---|
|1 シナリオ進行|比較集合から次の許可済み分岐・絶対境界を選ぶ。Python が耐久 intent を保存する|
|2 初期化|Worker::initialize_store / restore_checkpoint と別に研究専用の受理経路を置く。永続識別と導入 receipt の検証後にだけ ReadyStopped。進行は [段階別の実行資格](RESEARCH_EXECUTION_BOUNDARY.md) を別途照合|
|3 正規状態遷移|Worker::advance → run_to_target → ResourceDriver::start_experiment / tick_experiment。通常の NativeCycle と DEV の CycleWork が共有する native::run_cycle_with_gateway に接続。異なるのは状態の供給元と通信制約|
|4 生成の必要性|native::run_cycle_profiled が整理と圧迫時の有限処理を判断。resource_turn_runner::run_resource_turn が判断候補、資格、抽選、発話を扱う。初期評価や補正を要求した時点で理由を取得する|
|5 凍結|製品の prepare_decision_drafts / prepare_utterance_drafts、memory/payload.rs、FrozenResourcePayload を使う。生の回答や入力から用途名を推測しない|
|6 方針照合|既存の readiness、発言資格、エネルギー、G2 の reserve / claim、DispatchPermit を維持。早期拒否に加え、ResourceGateway::guard_experiment → DispatchBudget::actual_request で実入力、権限、原因と親を照合|
|7 最終予約|DispatchReservation::before_wire → Ledger::reserve_wire / reserve_inner 内に[既存の枠と用途・理由の検査](EXECUTION_POLICY.md)を追加。承認・停止・資源・期限の検査と同じ書込みロックで確定|
|8 送信|PinnedTransport::send_inner が照合済みの同じ bytes を一度だけ使用。研究 MVP は必ず FixtureWire 系の Fake を通す。運転後の費用除外で禁止を代替しない|
|9 応答検証|製品の契約検証とエラー分類を使う。補正要求は新たな段階4として扱う。未承認なら送る前に停止|
|10 結果確定|Turn::arbitrate、発話検証、commit_turn_checked / normal_commit_in、記憶の確定処理を再利用。Python で発言・元気・記憶を合成しない|
|11 使用量と精算|G2 の通信・usage と各口座、外部予約の revision を照合。実装上は各通信の前後で進み、判断の精算は抽選・発話より先にも発生する。ターン末にまとめて払う順序には変更しない|
|12 進捗|製品の確定 receipt と capture_scheduled_at、イベントを照合し、子 journal と親索引へ反映。次通信の前に精算と [D10 の先行処理終了条件](SAFETY_AND_ACCOUNTING.md#先行通信の終了証拠)も再検査|

通常版と DEV の共有箇所は [native.rs](../../crates/mederium-desktop/src/resource_driver/native.rs)、[実験用の Driver](../../crates/mederium-desktop/src/resource_driver/experiment_offline.rs)、[turn runner](../../crates/mederium-desktop/src/resource_turn_runner.rs)、[draft と確定](../../crates/mederium-desktop/src/generation2/turns.rs)を参照。送信の検査対象は [Gateway](../../crates/mederium-desktop/src/resource_gateway.rs)、[DispatchBudget](../../crates/mederium-desktop/src/experiment/admission/dispatch.rs)、[実際の I/O 直前](../../crates/mederium-desktop/src/transport.rs)、[Ledger](../../crates/mederium-desktop/src/experiment/admission.rs)。新しい分岐ごとに別のプロセス管理機構やプロンプト構築処理を追加しない。

## 複数の正本をまたぐ復旧

親索引は分岐キーと子 ID・計画 digest の一意対応、状態、最後の receipt 参照を SQLite に保存する。比較全体に一つの実行 owner と、進行可能な子1つの耐久な割当を持つ。epoch・子 ID・計画との対応を操作受理と最終予約で照合する。単独 owner と書込み transaction で子 ID を先に割り当て、同じキーで別の子を作らない。既存 Journal は子ごとに維持する。親と子、G2、外部台帳をまたぐ単一 transaction は仮定しない。

親は予定 → 準備中 → 準備完了（停止中） → 実行中 → 照合待ち → 完了を記録。異常は停止・要調停、未実行の分岐は未実行のまま。owner 喪失時は新規送信を止め、子の操作 ID、Native receipt、予約と usage、成果物 digest から進捗を再構成する。子作成前の中断は同じ割当を再確認し、受理済みなら receipt のみ取り込む。不明な実行を未実行に戻さない。再開には人の明示判断が必要。親の完了は全必須分岐、全採取・精算・終了証拠の一致を条件とし、品質の良否から独立させる。

### 比較全体の子試行所有期間

P4A-IR-03。owner は比較の進行権を持つ。子試行の実行権、個々の通信、予算予約、外部資源の lease は独立した事実。進行可能な子は同時1。実行権の取得は固定入力の適用や判断前の状態確認より先に行う。判断の検証、資格・抽選、発話と確定、精算、成果物採取、停止確認まで同じ子に維持する。無通信や精算済みの中間状態でも所有は継続する。

C で既存 owner lock と耐久 receipt を再利用し、比較の所有 epoch・実行中の子・完了状態を拘束する。D で同じ所有を最終予約でも検査し、F で停止・精算・終了証拠とともに失効記録を照合する。次の子は先行子の確定進捗、精算、必要な採取と終了証拠、停止状態を照合し、引継ぎ receipt が確定した後にだけ進行できる。owner 喪失・停止書込み失敗・未確定時は後続を閉じ、先行子の証拠と明示再開を要求する。別の試行／owner の生成は解除条件にならない。

複数 DB の一括 transaction は仮定しない。親・Native・外部台帳の照合が不一致なら進行不可。権限の正本、epoch 更新と既存ロックの使い方、先行子の完了と次子取得の競合解決は C・D・F の詳細設計で確定する。
