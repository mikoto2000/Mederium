# 初期状態を導入し、比較可能な子を作る

## 入口を混ぜない

|方式|入力・証明|進捗と状態|許可と会計|
|---|---|---|---|
|Fresh（現行）|承認済み製品定義 v2 と初期設定|空の経験・記憶。製品が登録後に初期評価|当該試行の新規承認。EH-D02 を維持|
|CheckpointRestore（現行）|同一世代・対応ビルドの正規 manifest、DB、元試行・checkpoint receipt|既存製品が確定した履歴・進捗を保持し、新試行で Paused。到達済み状態の恣意的変更不可|G2 の過去の事実を保持。外部台帳は別管理で巻き戻さない。子の承認・資源権を別に確認|
|ResearchSeed（追加候補）|型付き研究状態、出典、適用操作、承認範囲の組。製品への到達可能性を主張しない|製品の初期座標と新しい進捗0を分離。入力条件と運転後の事実を別記|親の権限・会計・通信状態を持たない。研究由来を子孫でも解除しない|

通常復元から研究分岐を派生させる必要が生じても、保存 DB に直接差分を当てない。別設計で許可された論理状態だけを抽出して ResearchSeed とし、来歴を付け直す。MVP は合成データで作った凍結研究状態と隔離環境に限る。保存済み研究成果物、過去の隔離試行の結果、許諾済み観察ログ、正規 checkpoint の抽出・変換への拡張は、来歴・権利・導入条件の検証と個別設計・承認を要する。通常利用 DB への直接導入、任意 SQLite の無条件受理、任意 SQL、安全契約の迂回は禁止する。再開は同じ子の永続状態を優先する。研究試行から別の子を作る checkpoint 復元は、研究由来・適用済み入力・全体残枠を保持できる専用版の検査が揃うまで拒否する。正規 restore の能力は従来どおり。

## 共通欄と差分

共通層は既存の artifact ID・manifest・SHA-256 の扱いを拡張する。検討用の型表現であり現行 CLI の入力ではない。

~~~text
initialState = kind + adapter/schema/version + artifactRef + provenanceRef
artifactRef = opaqueId + mediaType + bytes + sha256
branch = branchKey + trialId + parentRef + commonDigest + variationRef
         + effectiveStateDigest + inputsDigest + policyDigest
~~~

- 参照は許可された専用 root 内の不変ファイル。絶対パスや URI の自由指定、リンク・再解析点・親遡行、過大・不明形式・重複キーは拒否。単一の検証済みハンドルから上限内のバイトを読み、その同じ内容を適用する。出典は作成者区分、生成手段・版、元の参照と権利、変換履歴、承認の対象範囲を持つ。digest だけで許可を推定しない。
- 入力参照ごとの bytes と件数、親子の合計、展開後・検証時の作業量に有限な上限を定義し、積算の桁あふれや上限未指定なら受理しない。製品定義 v2 自体の人数・本文上限は変更しない。合成ベクトルの最大実測値と隔離領域の空きから新規上限値を 4-B1 で検証する。
- 比較集合で親と分岐表、場面別入力・時計・乱数条件を先に固定。製品アダプターが比較可能な項目を正規射影し、許可された可変欄を固定の型付きスロットに置き換えて commonDigest を算出する。単なる任意除外リストは禁止。場面ごとの共通条件と全場面の共通条件を別に照合する。
- 差分は製品アダプターの型付き・版付き capability に従う。MVP の Mederium 初版は対象者1人の長期記憶本文とその不可分な根拠参照の置換。SOUL、容量、モデル、プロンプト、元気・回復、他製品の条件は別の capability で将来検証・承認できる。対象 ID・元版・旧 digest を前提条件にし、実効状態全体の digest、差分 digest、共通射影を子の保存後に再計算する。許可外項目が一つでも変わればグループ全体の実行を止める。H/R/M の名称や選択アルゴリズムをアダプターに渡さない。
- 製品内の論理 ID と参加順序を固定し、試行境界で名前空間を分ける。試行 ID の違いで抽選順が変わらないようにする。親を更新せず、各子に新しい trial、専用 DB、journal、成果物 root を与える。過去の承認、資格情報、grant、lease、execution ID、送信意図、予約、Unknown、精算は複製しない。元の未精算は元台帳に残し、同一実験の送信禁止を新しい子で迂回しない。

## Mederium の物理制約

1. [resources_0012.sql](../../crates/mederium-desktop/schema/resources_0012.sql) の resident_assessments は実 execution を参照する。[resources_0046.sql](../../crates/mederium-desktop/schema/resources_0046.sql) の resident_memory_traits は Provisional / Assessed に限定され、Assessed には SOUL hash・評価版・execution 等が必要。Provisional は既存の移行契約であり研究値の代替ではない。
2. [generation2/scene.rs](../../crates/mederium-desktop/src/generation2/scene.rs) の load_in は Assessed、持続力、元気を JOIN し、[resource_binding.rs](../../crates/mederium-desktop/src/resource_binding.rs) の source_in も正規状態を検査する。start_experiment の自動評価だけを省いても参加者や資格を正しく確定できない。
3. [resources_0015.sql](../../crates/mederium-desktop/schema/resources_0015.sql) では memory_heads → memory_sources → memory_jobs が外部キーでつながる。経験は simulation_turns・events に依存する。generation2/turns.rs の begin_turn は max(number) から採番し、複数の進捗・観測・復元経路が spoken / silent を直接数える。過去のダミー行は進捗・元出典・完全性を壊す。

D03 に従い、DEV 専用の研究事実と、製品ドメインへ渡す型付きの実効状態を分離する。研究事実を G2 の正規評価・過去 job の行にしない。通常版で研究 schema を受け付けない。別 DB に正規処理を丸ごと再実装する案は挙動が乖離するため採らない。

|領域|導入時の検査と運転中の供給先|
|---|---|
|定義・参加|WORLD、PLACE、SOUL は [v2](../experiment-harness-phase3a-regression/DEFINITION_CONTRACT.md) の検証をそのまま通す。登録 revision 0、原文、所有・所属、一意な ID、在席と対話者、順序、iconDataUrl と modelProfileId の明示 null、別に凍結するモデルを照合。不在者を発言させない|
|経験・公開履歴|本人の経験と公開入力の別列。元ターン・順序・主体・可視性・参照先を検査し、製品の project と同じ投影を通す。フロンティア以後かつ起点以下、範囲外・重複・他者 Self を拒否。在席しない期間の経験を補わない|
|記憶|長期本文、元経験の範囲、作成方法、frontier、revision を束縛。0 ≤ frontier ≤ 経過座標、履歴との対応、空／未確定の区別。研究構築の記憶は根拠の参照と加工種別を保持。版から job 数を推定しない|
|能力・容量|持続力、短期・長期の段階、容量表版、由来、実際の評価根拠があればその版を照合。[容量表](../design/memory-capacity/RESIDENT_CAPACITY.md) で再導出。研究指定に評価版・実行 ID を創作しない。短期は各可視ターンの UTF-8 bytes/4 切上げ合計、長期は本文で一度切上げ。初期状態が整理を要求する場合、整理禁止の試験には受理しない|
|元気・行動・資格|持続力からの上限、現在量、保留なし、世界予算・活力、活動本文と種別の整合を照合。参加・本人性・モデル・資源条件に基づく eligibility は製品で再計算し、想定値と不一致なら停止。発言権の直接指定は不可|
|時計・乱数|場面ごとの時刻・列・版・消費位置を照合。実際の承認時計は注入しない。[再現条件](SCENARIO_AND_REPRODUCIBILITY.md)を参照|

### 最初に成立性を示す接続点

- DEV 専用の不変な起点表（試行・住人・区分・元座標と順序を一意化）と可変の試行状態を同じ隔離 SQLite に置く案。共通の製品ドメイン型に変換する限定的な読取り境界を設ける。登録・参加、readiness、scene、resource_binding、turn の再検証、元気の予約・精算・回復、観測の全てが同じ由来・revision を見る。与件を正規の Assessed に変換しない。元気の可変残高は既存制約との結合を点検し、実際の増減は既存の取引と同じ transaction・演算で確定する。
- 新規物理番号は試行内1から。例では開始座標386＋新規物理1＝研究上387、正常数は最初の成功時だけ1。失敗後は座標と正常数がずれる。参加者ごとの経験数は実際の出典を数える。386件の成功、3 job、過去の利用量を登録しない。
- [active_memory_in](../../crates/mederium-desktop/src/memory/commit.rs)、[capture_job_in](../../crates/mederium-desktop/src/memory/snapshot.rs)、容量計測と観測には「研究起点の可視経験＋今回の確定差分」の順序付き射影を一つ供給する。長期 head は起点値と以後の正規確定を区別し、初期 frontier 268 と新規物理番号1を直接比較しない。通常の整理要否・圧迫判定を維持し、E11-C1 相当のシナリオで整理が必要なら停止。研究起源の実整理を解禁する前に、元出典・revision・F02 と再起動時の照合を拡張する。
- 観測 v3 は変更しない。研究分岐には別の明示的な observationContract 候補を設け、起点、実効値、開始後の増分、由来（研究指定・正規評価・実行後確定・欠測）を別欄にする。研究指定と正規評価の証拠は排他。正規評価を主張する場合は v3 と同等の版・表・値・由来の検査を課す。旧 reader に v3 として渡さない。専用ビルド・schema 非対応の restore と通常インポートを拒否。
- **設計上の最大の不確実性**は上記 JOIN と残高・送信元検査の全経路。4-B で同一合成状態の通常経路と比較し、安全性・由来・製品規則の再利用を満たせなければ B2 で中止する。規模・保守性・残りの投資価値を含む [B2 後の利用者判断](ROADMAP.md#b2-完了後の利用者判断ゲート) を経て先へ進む。別案は小さな共通の型付き読取り処理の抽出。SQL 条件の削除、架空の評価、通常版での実行時フラグは代案にしない。

## 導入と復旧の契約案

1. 専用 root を新規 claim し、入力一式と権利・容量・版・上限を検証。書込み前に試行 ID、operation ID と入力 fingerprint を耐久記録する。既存試行への導入は拒否。
2. 作成中は送信・進行不可。既存の複数段階の初期化が一括 transaction とは仮定しない。準備中の隔離 DB で検証・設定後、同じ接続の書込み transaction で研究事実、親子参照、初期観測の根拠、実効 digest、初期化 receipt と ReadyStopped を同時確定する。外部ファイルの一括原子性を仮定せず、不変ファイルを先に同期・検査し、最後の DB 記録で公開可否を決める。
3. 起動・進行のたびに完了マーカーと根拠を確認。確定前の crash は未完了として隔離し、送信・上書き不可。検証可能な同一操作のみ未完工程を再開し、判断できなければ新規試行へ。確定後に応答だけ消失した場合は同一 ID・同一入力で保存 receipt を返す。別入力や別の初期化は競合。成功しても明示進行前の生成0件。
