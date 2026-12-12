# 旧記憶方式 Baseline 用の実験基盤

設計は [#133](https://github.com/mikoto2000/Mederium/pull/133)。製品基線 `d919e7740997135b3b6f77bb6822d9ea05bcd9c0` に対して experiment-dev の構成、Python owner と独立監視を追加した。[検証と再現](VERIFICATION.md)を参照。通常製品のターン、抽選、持続力、元気、世界会計、記憶整理・確定、モデル切替のアルゴリズムは基線を使う。Phase 3b は未承認。

## E1 モデル契約

httpsSettings.models[] に capability を任意追加し、Baseline では必須にする。例はワイヤに送らない説明用値。

~~~json
{"api":"CompatibleResponses","revision":1,"evidenceSha256":"<64 lowercase hex>",
 "support":"responsesNone","decision":"default","utterance":"default","summary":"nonReasoning"}
~~~

G2の既存adapter名 `OpenAIResponses` は双方のワイヤ形式を指定する。事業者の判定には固定route・能力資料のapi・料金根拠のadapterを使用する。公式経路と互換経路を識別し、互換先では inputMethod=Unavailable。review済みモデル設定全体の正規JSON SHA-256をgrant.configurationSha256に束縛する。用途設定はG2の版付きtoken-modelに保存し、既存のpayload構築・違反判定・usage記録を使う。StaminaとConnectionTestは常に既定、defaultではreasoningフィールド自体を送らない。Summaryの非推論指定違反は結果採用を拒否して会計証拠を残す。R10の最終予約で、料金証拠のadapter、経路、モデル、入出力上界、validity、資源条件を照合。互換先に公式の料金・計数証拠を流用する承認は成立しない。別profileへの変更は停止・preview・apply・前後観測・明示resume。旧定義の追加欄は省略できる。

## E2 観測境界と計測

`setup.baselineEvidence=1` で初期観測、予定24件、切替前後2件を識別して保存する。初期評価前のenergy欄だけは理由付きの未生成を許し、予定観測・切替では全住人の値を必須とする。reportは切替前後とapplyの3件を元のoperation receiptに照合する。250/500/600は予定24件に含まれる。異常停止時は安全な現在値と原因を保存し、取得不能時はoperation、理由、直前に検証した観測を参照する。完全checkpointからの別試行復元では初期観測を再生成しない。全ての住人測定を従来のobservationと同じ読み取りトランザクションで行う。

|residentMemoryの項目|単位・根拠|
|---|---|
|agentId / completedTurns / lastTurnNumber|住人と観測IDを対応、正常ターン絶対数と物理終端|
|experienceTurns / normalExperienceTurns / nonNormalExperienceTurns / shortTurns|G2 experienced_turnsと終了済みturn。現headのcompactedThroughより後を未整理として数える|
|shortBytes / shortUnits|本人のagent_experiencesから可視Placeとsubject照合済みSelfを既存のprojectで投影。各ターン内の本文UTF-8長合計を4で割り切上げ、ターン間で加算|
|longBytes / longUnits / longDigest|現行head本文のみのバイト数、ceil(bytes/4)、UTF-8 SHA-256。空文字は0単位|
|memoryRevision / compactedThrough / committedJobs / interruptedJobs|G2 head、確定job数、失敗・中断歴を持つ異なるjob数。後日成功したjobは両歴に現れうる|
|profileId / modelRevisions / energy / energyCapacity|profile/connection/token contract各版を順に並べる。元気のrawと容量。未取得項目はnullとmissing理由|
|shortDigest / method|visible-turn-utf8-ceil4-v1。各非空投影ターンの先頭に00、各イベントに01・UTF-8バイト長u64 big-endian・本文を順にSHA-256へ入力。測定時間は観測全体のresidentMeasurementUs|

#132 の memory-utf8-v1 と同じ可視投影・ターン単位の切上げを使う。Baselineでは測定値を整理発動や対象選定の入力にしない。SOUL・設定・ID・JSON包装を容量に含めない。

## E3 本文保全と採取

G2のhead更新に続くCommitted更新の同じtransactionで、DEV専用triggerがjob、住人、revision、through、確定source_idを保存する。前要約・経験は既存の不変素材、確定後はその参照先を保護する。新規の空要約は空文字として表現。失敗遷移は世代・status・reasonとともに別の事実として保存。入力素材を残し、不採用のStagingは採取しない。リトライと分割はusageイベントのgeneration・stepId・stepOrdinal・replaces・executionIdで照合し、モデル・推論指定・通信・usageの根拠を記録する。通常製品にこのschemaや実験用本文の無期限保存は追加しない。

初期化で採取許諾、境界と本文種別を固定する。v2 capturePageはbaselineBoundaryと、公開ならfromCompletedTurns、記憶ならmemoryJobIdを指定。public scopeは `(from,current]`、正常ターンに結び付くPlaceイベント。記憶はjobFacts、immutable sourceId、eventId・turn・sourceSequence、前後revision・範囲・digestを返す。承認範囲を外れる取得は拒否。課金・送信の許可とは別である。

- 1ページ128行・512 KiB、v2は試行全体512ページ（最大256 MiB）、旧経路256ページ。通常の1本文64 KiBを越える値は8,192 Unicode scalarずつ分割。各partのSHAと全体source digestを順次検証する。資格情報に似た文字列は本文全体で検出し、該当値を省略した必須採取は失敗扱い。NULを含む値も省略として記録する。
- 1回のSQL取り出しは128行まで。分割前提でも64 KiB以下の値を128件取得する場合、Rust側の一時本文は最大約8 MiBと行メタデータになる。シリアライズ後の1ページは512 KiBまで。SQLiteのソート・一時表、Pythonのイベント索引、OSキャッシュは別に作業領域を使用する。512ページを全部一つのバッファに読み込まない。単一操作の待機と採取全体の期限は別に検査する。
- journalに操作と応答を永続化する。再取得時は同一ID・同一要求だけを許可する。公開区間は重ねず、同一許諾で採取済みの確定jobは既存ファイルを再検証。中断時のstagingは作成予定ページのprefixと一致した場合だけ専用ディレクトリ内で再作成する。
- reportでは各ページのdigest・cursor・part・欠測、全公開event ID、job ID、出典範囲、住人別revisionと前後本文hashを検査。イベントwatermark、各観測・checkpoint、G2と外部usageの照合は独立した検証項目。Python journalの `capture_reservations` は試行単位。1ラベルに512 KiBを割り当て、最大512枠。BEGIN IMMEDIATEで照合・追加し、再実行時は同じ枠を使う。旧journalの未完了操作も予約済みとして移行する。採取失敗やファイル削除で枠は復活しない。物理領域は3bで専用割当する。新規準備4 GiB、再開および新規のページ書込み前1 GiBの空きを確認し、収集のページループは900秒を上限とする。個別の進行中I/Oには別途worker応答timeoutがある。

## E4 独立発行元と監視

実験ownerと監視CLIは署名鍵を持たない。発行元は実際の共有許可と状態を確認し、承認済みの一つの操作に署名する。所有者を分けた管理者サービスと2つの私有ディレクトリが実環境の前提。署名は正規JSON UTF-8（キー順・空白なし、金額と時刻は整数）に対するEd25519。検証にはCargo.lock既収録のring 0.17.14をexperiment-devだけで直接使用する。ringのCargo manifestのライセンス式は `Apache-2.0 AND ISC`。同梱のLICENSEを参照。Pythonは標準ライブラリを使用する。

1. 許可するlease、資源キー、route、issuerPublicKey、開始/48h終端、予算上限、共有条件を登録。元のallocation termsのdigestを保存。managed leaseの初回observationはnull、最大6h。実験定義・phase grantと独立発行元の公開鍵を照合する。
2. `monitor-allocation JOURNAL --worker WORKER --lease UUID --inbox RESPONSES --outbox REQUESTS --through-phase N` を別プロセスとして起動。各60秒、期限61分以内に入るtickから更新を要求する。観測TTLは最長180秒。restartは台帳revisionと観測時刻から次の処理を選ぶ。監視は生成・資格情報登録・resume・releaseの操作を持たない。
3. 依頼名は `UUIDv5(leaseUUID, "<revision>:<action>").json`。内容はoperationId、experiment、trial、lease、expectedRevision、action。発行元は依頼箱を読み、実測と事前許可を照合する。応答は同名ファイルを別の受信箱にatomic rename。termsにissuerを含め、observeは `observation={status:"current",observed_ms,valid_until_ms,competition}`、renewはvalidUntilMsを指定する。時刻は全てUTC UNIX ms。
4. `{allocationDigest,operationId,terms,evidence}` の正規バイト列に署名する。この段階のtermsはsourceSha256を除く。署名とevidenceを入れたUTF-8 JSONをsourceTextとし、その原バイトSHA-256を最終terms.sourceSha256に入れる。受信する外側のJSONはoperationId・terms・sourceText。発行元がデータを観測できた時だけwithinSharedLimits=trueを表明する。DGXのqueue/in-flight・稼働・GPU/メモリと競合、OpenAI projectの観測可能な制限/429・他利用を私有の証拠に残す。観測できない負荷は欠測として扱う。
5. Native台帳は**手動のallocation-updateでも**署名・元のallocationDigest・資源・trial・期限・budget・revisionを検査。異なるIDや内容での再発行、期限切れの延命を拒否する。同一operationと同一digestの再読は一つのreceiptを返す。署名済みsourceTextは各4 KiB、1lease最大4,096遷移。証拠欠落、署名不一致、失効・拒否・owner喪失はstop-first。チャットの常時監視を要しない。
6. 解放はowner停止、in-flight/Unknown解消、発行元のqueue=0、inFlight=0、lastExecutionIdとdrainedAtMsを照合する別操作。最終予約時刻とexecutionは同一外部台帳transactionで記録する。owner喪失などはreconcile-release、通常はrelease。クライアントのtimeoutだけでは解放できない。異常後の監視ラッチに自動解除・自動resumeはない。

### 監視停止の確定と復旧（F01・F04）

発行元の拒否や監視欠損を検出したmonitorは、専用admissionディレクトリに試行固定の停止マーカーを排他的に作成し、同期書込みする。続いてNativeの `allocationStop` にleaseと機械判読可能な理由を渡す。操作は独立したallocation-control経路で実行できる。管理対象leaseの試行・実験を照合し、外部台帳の `BEGIN IMMEDIATE` 内で最初の理由を記録し、ActiveをRevokedへ遷移させる。繰返しは最初の理由を返す。署名による割当、renew、drainの権限は発行元が保持する。

停止確定と最終予約の線形化点は各writerのCOMMIT。後続のpreflight・予約は、同じ試行の停止記録で拒否される。既に予約済みならG2の耐久的未送信証拠、または使用明細との調停が必要になる。外部処理が残る間は保留し、異常停止した割当は署名・queue・inFlight・最終executionとdrain時刻の照合後にreconcile-releaseする。正常な観測を受け取っても停止は保持する。このラッチが確定した試行は明示resumeを受けても新規予約を拒否する。担当者が再運転を承認した場合は、利用可能な完全checkpointを検証し、別試行にforkして新規grant・資源割当・残予算・期限を照合する。元試行の保留と停止理由は引き継ぎ資料に残す。通常のPhaseBoundaryは同じ試行でresumeできる。

SQLite書込み失敗時はNativeの最終予約が別系統のマーカーの存在も検査する。Python journalへのpauseは進行の停止要求。Nativeから停止receiptが返らなければ `NativeStopUnconfirmed`、さらにjournalも記録不能なら `StopPersistenceUnconfirmed` を報告する。担当者は監視を再起動して停止を再照合し、台帳・発行元・未解決予約を確認する。マーカーの手動削除を復旧手順に含めない。監視プロセスが停止通知前に強制終了した場合、既存の署名済み観測が失効するまで（最大180秒）はNativeからその障害を識別できない。すべての停止通知先が同時に到達不能な区間には、即時停止の保証はない。後続の有効観測が得られずTTL・lease・絶対期限のいずれかに到達すれば新規予約を拒否する。

試行の絶対期限Tに対し、監視証拠は `min(観測時刻+180秒,T)` まで、更新leaseは `min(更新時刻+6時間,T)` まで。いずれも上端を含まない。T以後も既予約の精算・外部drain照合を行える。

### 確定した元出典との照合（F02）

DEV workerはG2の同じ整合スナップショットで、固定済みcontext、選定されたturn ID・番号、ordinal順の元経験・前要約から既存のsnapshot_hashを再計算する。確定トランザクションに記録されたagent、revisionと採用sourceを照合し、出典件数・集合digest・採用source IDをjobごとに一度だけ `mederium.memorySourceManifest` イベントとして記録する。snapshotの私有contextや本文はイベントに含めない。最大65,536入力・入力本文64 MiBの制限下で、1 jobずつ検査する。ページの有限枠は512件、合計256 MiBのまま。

集合digestは順序付きの各論理行 `[sourceId,kind,sourceSequence,eventId,turn,SHA256(UTF-8本文)]` を空白なしUTF-8 JSON（Unicodeをそのまま記録）とLFで連結したSHA-256。前要約が空の初回にはPreviousSummary行が存在しない。最後に不変参照から解決したAfterSummaryを含める。本文が空でも空バイト列のSHAを使用する。採取側はreceiptと各ページファイルのSHA、cursor、連続するpart、再構成後の本文を検査してから、集合の件数・順序・digestと採用revisionを独立したイベントに照合する。過去の確定jobの同一receiptを再利用した場合にも同じ検査を行う。失敗・Superseded等は確定後本文の採用を許さない。

レビュー時の封印済み互換ビルドにはmanifestイベントがない。完了済み試行のreportに限り、凍結した定義に対応する最終checkpointのreceipt・manifest・DBファイルSHAを検証し、immutable・read-only DBから元snapshotと期待集合を独立再計算する。対象は既知の旧compatibleBuildに限定する。新形式で必要なイベントが欠けた場合、または互換確認に必要なcheckpointが欠けた場合は資料不完全となる。

Phase 3bの未確認事項は実発行元・署名鍵・実機の競合観測・外部終了判定・OS権限・経路・素材と費用の承認。フェイク発行元は隔離試験中にだけ存在する。
