# ローカル処理時間プロファイル（IMP-041）

Phase A / R15 / AC70〜72。[依頼正本](../development/PERFORMANCE_ENERGY_TASK.md)。通常版と独立DEV版のDebug/Releaseで同じ計測実装を使う。通常版の許可は処理種別・時刻・識別子だけであり、ADR0013の私的情報分離は維持する。

## 起動と保存先

起動プロセスで `MEDERIUM_PROFILE` が未指定なら、Rustの `debug_assertions` が有効な開発ビルド（worktree別保存先を使う通常版を含む）でON、ReleaseでOFF。どのビルドでも `1` はON、`0` はOFF。その他の明示値はOFF。設定は再起動時に読み込む。

```powershell
$env:MEDERIUM_PROFILE = '0'
npm run tauri dev
# ビルド済み通常Releaseで有効にする場合
$env:MEDERIUM_PROFILE = '1'
# .\target\release\mederium.exe
Remove-Item Env:MEDERIUM_PROFILE
```

macOS/Linuxのシェルも `MEDERIUM_PROFILE=0 <実行ファイル>` または `MEDERIUM_PROFILE=1 <実行ファイル>` を使う。両OSのnativeアプリは実機未検証。

通常版: 実際の `app_data_dir()/profiles/profile-{0..3}.jsonl`。開発版のworktree別保存先も尊重する。Windows通常Releaseの基本位置は `%APPDATA%/dev.mederium.desktop/profiles`。DEV版は独立した `app_data_dir()/profiles-dev`。DEVアプリ自体は現在read-only記憶検査版であり、そこで実行されないターンのspanは生成しない。プロファイリングが推論を追加することはない。

4ファイル×各1MiBの固定リング、キュー1,024レコード。新しいrunはslot0から始まり古いslotを順に上書きする。古い別runのslotが残る場合があるので、runIdで分離する。保持量は全起動を通じて最大4MiB＋0byteロックファイル。継続保存したい場合は停止後にファイルを別途コピーする。異なるプロセスは専用OSファイルロックで排他し、二重起動は計測を無効化して製品動作を続ける。利用者のDB・定義・無関係なファイルは削除しない。

## schemaVersion 2

1行1JSON。全項目は固定。未適用はnull。任意の文字列・エラー値・業務payloadはAPIが受け取らない。

| 項目 | 型・意味 |
|---|---|
| schemaVersion | 整数2。分析スクリプトは旧形式の1も受け付ける |
| runId | 計測起動ごとの独立UUID、シミュレーションRNGは使用しない |
| recordSequence | run内の1始まり採番。欠番はキュー欠損、prefix欠落はrotationまたは欠損 |
| event | runStart / spanStart / spanEnd / runEnd |
| wallReferenceUnixMs | run開始のSystemTime UTC epoch ms。会計時計に不使用、全行に再掲 |
| spanId / parentSpanId | run内のspan整数ID、親なしはnull |
| turnId / agentId / executionId | 正常なUUIDのみ、未確定/非UUID/該当なしはnull。表示名を代用しない |
| operation | 下記固定enum、runのmetadataではnull |
| startOffsetUs | run開始Instantからspan開始までの整数µs |
| endOffsetUs | 同じInstantからspan終了までの整数µs。spanStartではnull |
| durationUs | spanEndのendOffsetUs − startOffsetUs。その他null |
| outcome | spanEndのok / failed / interrupted。generationWaitの全体タイムアウトはtotalTimeout。runEndはcomplete、その他null |
| timeoutMs | generationWaitの開始・終了行にのみ付く、実際に適用した全体タイムアウト（整数ms） |
| droppedRecords | その時点のrun累積キュー欠損件数。runEndは最終件数 |

generationWaitのokはHTTP 2xxの本文受信完了、failedは全体タイムアウト以外の通信失敗または非2xx、中断は停止・実行許可の失効・通信Futureの破棄。ほかのspanでのok/failedは計装したRust Resultの成否。課金や会計完了・未送信の証拠には使わない。ターンの会話/沈黙等の業務結果や非公開の判断内容ではない。interruptedはpending Futureのdrop/panic unwinding。強制終了・停電は終端を保証できないためrunEnd不在、spanStartに対するspanEnd不在として扱う。runEndは全producer終了後にwriterが生成する。アプリ終了ではwriterを待って業務を止めず、通常終了でも末尾がflush前に失われる可能性がある。runEnd不在だけで異常終了と断定しない。

## 計測点

| operation | 実際の境界 |
|---|---|
| turn | 入場/turn ID確定後の記憶準備から永続化・scheduler終端まで |
| turnPoll | 有限Fake比較harnessの外側。製品の無処理pollは記録しない |
| turnWait | 実行済みturnの後に既存background loopが待つ250ms。設定されたターン間隔全体ではない |
| snapshot | catalog/会計/公開投影の取得。IPC転送/DOM描画は含めない |
| sqliteRead | catalog・DEV agents取得。SQL各文の全件traceではない |
| memoryRead / memorySelect | 個別記憶の再読込・DEV detail/stepのread-only取得 / maintain_memory（対象判定・必要時処理を含む） |
| memoryCompression | 有限memory job runner全体（内部待機・推論・保存を含む） |
| promptBuild | engine contextからnative Requestへの構築 |
| decision / utterance | RunBackendの住人別実行（予約/推論/精算/検証を含む） |
| participationLottery / speakerLottery | TurnMachineへの参加判定 / 発言権決定の確定呼出し |
| tokenCount | 既存NativeGateway入力計数要求（有料生成を増やさない） |
| llmRequest | NativeGatewayの予約済み生成 / HTTP要求全体。親子で重なる場合は加算しない |
| generationWait | 発話判断・発話/行動生成・記憶整理・持続力評価・記憶特性評価で、実際の送信開始直前から本文受信完了、通信失敗または中断まで。初期準備・本文受信後の処理・会計は区間外。ヘッダーを受信してから本文を読むまでの既存の永続化待ちを含む。接続確認と入力トークン数確認は対象外 |
| httpHeaders | reqwest send開始から応答headersまで。DNS/TLS/connect/server処理を含み、接続単独やTTFTと呼ばない |
| httpBody | 既存headers永続化後から非streaming本文受信完了まで |
| budgetReserve / budgetSettle | 既存SQLite予約 / 応答会計保存。別口座のUnknownやguardを変更しない |
| turnCommit | 原子turn確定・経験/現在行動/公開履歴の保存 |

内部enumの未使用候補はログへ合成しない。接続単独・生成最初のtoken・UI反映・scheduler間隔全体・未実行並列キューは計測しておらず、0や推定値で補わない。現在の住人判断は逐次実行。`tokio::join!`の同一task内並行では親を共有し、spawnした別taskへはcontextを自動伝播しない。将来spawn化する際は明示伝播が必要。

## 安全性と負荷

無効時はInstant/SystemTime/UUID生成・文字列生成・ファイル作成を行わず、固定型wrapperとcontext有無確認だけ。UUID引数の検証コストは残る。writerは別threadでtry_sendを受け、トランザクション内でファイルI/Oやキュー空きを待たない。満杯は破棄して件数加算。書込失敗は固定文 `MederiumProfileWriteFailed`、起動失敗は `MederiumProfileUnavailable` をstderrへ一度表示し、以降の業務処理を継続する。書込不能時の永続的な障害記録自体は保証できず、末尾の欠落としても識別する。

APIキー・認証headers・URL・モデル名・prompt/response・WORLD/SOUL/MEMORY・理由・抽選重み・元気値は一切渡さない。通常ログにDEV内部値を追加しない。追加LLM・シミュレーション乱数・外部telemetryはない。pin-project-liteは既存lockの0.2.18を直接使用し、unsafe手書きと非同期Futureの複製/追加heap allocationを避ける。

## 分析例

```powershell
python scripts/analyze_profile.py <profilesディレクトリ>
```

runごとにspanEndのoperation別count/p50/p95/合計µs、最終欠損件数、未終端span数、runEndの有無を出力する。runEndがなければ欠損件数は保持行から分かる下限であり、保持prefix欠落も表示する。親子関係と `[startOffsetUs,endOffsetUs]` の重なりを原本で追い、turnの実経過を根にして支配的な区間を調べる。durationの総和は入れ子・並行・同じHTTPを重複して含むため、turn時間やクリティカルパスとして解釈しない。欠損/rotationがあるrunでは完全な経路を断定しない。

`generation.requests` はrun内の実行IDごとに `waitUs`、`timeoutMs`、`outcome` を1件出力する。待機時間は `generationWait` の実測スパンを用いる。全体タイムアウトの期限は通信直前の準備にも適用されるため、実測時間と設定時間には差が出る。入れ子の `llmRequest`、`httpHeaders`、`httpBody` は加算しない。旧ログの実行ID付き `llmRequest` や終了行が欠けた実行は、判明しない時間をnull、判明しない終了理由を `unknown` として件数に含める。終了行が欠けても開始行の実効上限は利用できる。

`observedWaitUs` は完了行が記録された待機区間の和集合、`observedTurnUs` は記録されたturn区間の和集合、`inTurnWaitUs` は両者の重複時間。turn内に占める観測済み待機の割合は `inTurnWaitUs / observedTurnUs` で求められる。欠損した区間は割合に反映されない。

性能ベースライン、4構成検証、安全性自己レビューは[実行記録](../verification/performance-profile/RUN_RESULTS.md)。実LLMの待ち時間・品質・3OS実機評価は別。


## C5の現行G2診断ビルド

`diagnostic-dev`も通常と同じNative cycle/profileを使用し、独立したsimulation app-dataの`profiles`へ出す。Memory Inspectorの`profiles-dev`とは別である。診断の内部数値・理由は[別のDEV形式](DIAGNOSTIC_TRACE_FORMAT.md)だけへ出し、このmetadata profileへ追加しない。現行Nativeでの`turn`はMemory準備から実turnまで、`turnPoll`はturn runner境界、`budgetReserve`/`budgetSettle`はG2の予約/World精算。旧participationLottery等は履歴を分析する固定名として残るが、現行の元気参加抽選を復活させない。LLM/HTTP親子spanの重複を生成回数として数えない。


C5では`energySettle`（独立した元気口座の精算transaction）、`energyRecovery`（元の回復計画とSQLite反映block）、`turnCommit`（現行G2の最終fence/原子公開/commitと任意の確定後観測）を実Nativeへ接続する。回復block本文・SQL・計算順は一致を確認する。`energyRecovery`は最終commit前のRust Resultで、span成功だけを正常turn確定の証拠にしない。turn ID/execution IDは既存の値を相関し、E/容量/種別/理由/usage量を通常profileへ追加しない。`budgetReserve`は現行G2のWorld/E予約とそのadmission確認を含む区間で、入力count/全事前準備と同一ではない。親子spanを単純加算しない。
