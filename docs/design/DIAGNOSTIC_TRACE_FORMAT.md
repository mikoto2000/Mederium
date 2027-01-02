# DEV診断JSONL（C5 / schemaVersion 1）

R29〜32・AC77〜94・ADR0020・IMP-043/006/007。現行実装の正本はこの節。以下の旧候補は設計履歴であり、全文再構築・金銭会計・manifest・通常版へのDEV開放は現行契約ではない。IMP-006/007全体の完成を意味しない。

`diagnostic-dev` feature / `mederium-diagnostic-dev`だけで組み立て・writer・観測queryをコンパイルする。同じ通常frontend/IPCを使い、新規分析画面は設けない。起動時既定有効、`MEDERIUM_DIAGNOSTIC_TRACE=0`でその起動だけ無効。通常版に変数による解放はない。Memory Inspectorは独立ビルドのまま保持する。

## 保存先・有限性

Tauri app-dataの`diagnostics/diagnostic-0.jsonl`〜`diagnostic-3.jsonl`。固定identifierは`dev.mederium.simulation`。Debugのdata rootは`dev.mederium.simulation/worktrees/<build ID>`、Releaseは固定identifierのapp-data。OSキーは`Mederium.Simulation.Generation2`（Debugはworktree ID付き）。通常版・Inspector・旧DBを読み替え/コピー/移行しない。

queue256件、record16KiB、file8MiB×4=32MiB。producerはtry_sendで待機せず、単一workerが書込順にsequenceを付ける。ファイルrotationは行の途中で分割せず古いslotを再使用する。新runのslot0以外に旧runのslotが残る場合があるためrunIdで分ける。ローカル専用、自動uploadなし。診断開始失敗は静的`MederiumDiagnosticUnavailable`、書込失敗は静的`MederiumDiagnosticWriteFailed`。業務処理・予約/精算・公開結果へエラーを戻さない。外部エラー本文・path・URLをstderrへ写さない。

## 共通field

`schemaVersion:1`, `runId:UUID`, `recordSequence:u64`（run内1始まり）, `droppedRecords:u64`（累積欠損）, `kind`。runIdは既存Driverのoperation sessionを再利用し、観測のためGameClock/RNGを追加消費しない。時刻基準はrunStartの`wallReferenceUnixMs`（SystemTime参照点）。性能経過・並列spanは独立の[通常profile](PERFORMANCE_PROFILE.md)で測り、JSONLの行数や壁時計から時間を合成しない。

| kind | 内容と確定境界 |
|---|---|
| runStart / runEnd | 開始参照点 / worker drainと既知欠損のcomplete。正常終了でも全期間保持を保証しない |
| lifecycle / runReason | checkpoint保存済みstate/runIntent / 実分岐の固定原因（予算不足・source/accounting guard・明示開始/停止等）。stateから原因を推定しない |
| stamina | agent/execution ID、state、確定level/capacity、新しく検証した理由のみ。reasonStateはfresh/suppressedUnsafe/historical/notAssessed。過去理由は再取得せずnull |
| turnStart / residentStart | 予約commit後。turn/world/number/vigor、開始時level/capacity/raw/held、行動種別、本人に渡す定性的疲労、実際のdecisionSelected。元気不足で省略された住人も含む |
| decision | 検証済み意思/欲求/提案行動種別。架空理由・行動本文は出さない。提案は公開確定と区別する |
| lotteryCandidate / lottery | 既存の重み、total/draw（u128を十進文字列）、仮当選者。total0はdraw=null、乱数消費なし。確定発話とはturnEndのspokenを結合する |
| execution | immutable予約のscope/purpose/bound、通信/結果/usageの独立状態、版、input/output/totalと報告/計数/保守推定の根拠、口座別hold/accounted/精算版/超過。snapshotのstageはreserved/received/worldSettled/energySettled/probeSettled/recovered/corrected。Unknown/未受領はnullで区別 |
| recovery / residentEnd / turnEnd | terminal commit後のimmutable回復receipt（before/after/held/own/other requested/applied）と元気/行動種別、実際のspoken/silent/failed/interrupted。失敗/中断は正常回復しない |
| userCare | command/agent ID、受理時適格・除外、確定before/after/held/requested/applied。不在住人も適格なら対象。command+agentで重複を除く |

executionの`origin`はNativeまたは確認後訂正のProviderStatement/VerifiedAdapterRecount。後者をNative報告値として扱わない。`worldSettledRevision`と`energySettledRevision`は独立し、片口座の成功だけで両方完了としない。World/Energy/ConnectionTestのdelta/releasedと、元気口座のdiscardedEnergyCreditも実際の版付きreceiptから記録する。ConnectionTestのheld/accounted/精算版/超過はWorld/Energyと独立し、未適用はnull。実績を集計する際はexecutionIdごとの最新usageRevisionを選び、stageの反復を追加料金として足さない。異なるrunを横断する場合もexecutionIdを保って重複排除する。Unknownを0へ変換しない。接続先名・モデル名・秘密参照・identity JSON・raw errorはこの形式に含めない。

## 秘密境界

閉じたenum・UUID・数値を中心にし、任意JSON/メッセージwriterを提供しない。例外の持続力理由は現在のNative credential echo除外と厳格な構造検証後に限り、永続化levelと一致させる。URL/認証らしい自由文・不透明token・制御文字があれば理由全体を省略する。正規表現による安全保証だけに依存しない。プロンプト・LLM応答全体・SOUL・個別MEMORY・非公開判断理由・認証header・APIキー・アクセストークンは出力しない。理由省略は評価確定や会計を変更しない。通常UI/CSV/profileへのDEV値追加はない。

## 完全性と分析

`runEnd.complete`はdrainと既知欠損の状態だけで、rotationによるprefix消失を補えない。開始行・1始まりの一意連続sequence・全行の欠損counter・改行/JSON・正常終了行を合わせて完全性を判定する。途中切れ/欠番/重複/不正行/開始消失/終了なしは不完全。欠損分の状態・usage・理由を現在DBから推測補完しない。

```powershell
python scripts/analyze_diagnostic.py <app-data>/diagnostics/diagnostic-0.jsonl <app-data>/diagnostics/diagnostic-1.jsonl
```

出力はrunごとの保持状態、正常/失敗turn、用途別最新usage、Unknown観測数、own/other回復、user careの数値集計。原文理由は再出力せず、ファイルを共有する前の秘密混入確認も利用者側で行える。正常沈黙は有効な体験であり、成功率と会話品質を混同しない。実LLM品質は別の有限Alpha評価を必要とする。

固定合成ファイルから個々の実行を確認するときは `--executions` を指定する。

```powershell
python scripts/analyze_diagnostic.py --executions --purpose Utterance $syntheticTrace
```

`executionDetails` は run 内の実行 ID ごとの明細。`--run-id`、`--turn-id`、`--purpose` は明細にだけ適用する。関連表示は明示ターン ID と同一 run 内の一意な開始・終了を照合し、双方に一致する正の整数のターン番号があれば `confirmed`（確認済み）を返す。ほかの状態は `notRecorded`（記録なし）、`unknown`（不明）、`notApplicable`（対象外）。関連が確認済みの場合、`turnOutcome` は `turnEnd` に記録されたターンの確定結果を示す。ターン番号の欠落・不正・不一致は `unknown` となり、run の `complete` も `false` になる。`complete` は選択した記録の保持状態で、各用途の収録範囲とは別の判定になる。

利用量は最新の明示 `usageRevision` を使う。未受領、`Unknown`、`Invalid`、矛盾・不正値は明細の `total` が `null` になる。最新スナップショットの利用量・用途・住人 ID に矛盾がある場合や、利用量の判定に必要な項目が不正な場合は、明細で `Unclear` と表示して用途・住人別の利用量集計から除外する。実測ゼロは `Known` の `0` として保持する。複数 run の利用量を通算する際は、実行 ID ごとに最新利用量版を選んで重複を除く。[合成ファイルの照合と範囲](../verification/issue-421/INVENTORY.md)

---

# 旧候補・改訂履歴（現行仕様へ適用しない）

# 診断トレース形式候補 v1

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。C5の採用範囲は資源/判断/会計のDEV JSONL。旧全MEMORY復元/金銭trace候補は今回対象外。diagnostic-dev限定、schemaVersion1・queue256/record16KiB/file8MiB×4、normal profileと型/保存先を分離。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

IMP-007、R15、ADR0013。ターン単位自動記録は確定。JSONL/下記数値/完全snapshot頻度は提案。通常版にwriter/組立処理を含めない。

## ファイルとレコード

runごとのmanifest.jsonとevents-000001.jsonlに集約し、過剰な種類別ファイル分割を避ける。manifest: schema_version=1、app version/Git SHA、run ID/start、初期WORLD/PLACE/SOUL/任意seed、participant IDs、prompt version、実効LLM/継承/default/価格revision、根拠、初期予算/方式、間隔/圧縮設定。キー/credential参照/認証URL/query/ヘッダーを含めない。

```json
{"schema_version":1,"run_id":"demo","sequence_number":12,"event_id":"e12","timestamp":"2026-11-29T00:00:00Z","turn_id":"t3","agent_id":null,"execution_id":null,"kind":"TurnEnded","commit_status":"committed","outcome":"silent","complete":true}
```

候補schemaの共通fieldはschema_version/run_id/world_id/place_id/turn_id/agent_id/event_id/execution_id/memory_revision/timestamp/sequence_number、無関係IDはnull。run内単一writerの単調sequenceでファイル横断順序を定める。因果は関連IDで表し、壁時計順だけに依存しない。

| kind | 記録内容 |
|---|---|
| TurnStarted | 固定参加者、元気/口座snapshot、state、memory/profile/default/price revision |
| DecisionCompleted/Skipped | 対象/省略理由、意思/欲求/架空理由、実行ID、採否 |
| SpeakerSelected | 候補/重み/既存抽選値/当選、追加RNGなし |
| LlmCompleted/Failed | request用途/設定revision、latency、本文採否、usage成分/確度、cost取得根拠、予約/精算参照 |
| MemorySeed/Append/Compacted | 元revision/新revision、source coverage、追加内容/圧縮前後全文、成功/失敗 |
| StateCommitted | 採用後のみstate前後/revision。通常eventへ流さない |
| TurnEnded | spoken/silent/failed/interrupted、spoken時speaker_id、確定snapshot refs、latency、完全性/欠損数 |
| SettingsChanged/Gap/Error | 再生速度/有効設定revisionの変更、欠損sequence範囲/理由、安全なerror code |

未確定はcommit_status=pending、成功commitの結果はcommitted、中断はinterrupted。ログ成功をcommit証拠の代替にしない。発話/沈黙がない失敗を正常沈黙と記録しない。turn開始だけでcrashしたrunは末尾に終了レコードがなく不完全と判定する。

## 記憶復元と容量比較

毎turn全文snapshotは実装単純だが人数×記憶長×turn数で増大。推奨は初期全文+append/圧縮前後全文+revision連鎖、100turnごと完全snapshot候補。汎用event sourcing基盤は作らず、記憶だけの連鎖を検証する。連鎖欠損後は次の完全snapshotまで復元不能と明示。任意turnの完全復元はcompleteな範囲だけ保証し、推測補完しない。

上限候補: queue256件/8MiB、record2MiB、file16MiB、run256MiB、総計1GiB。閾値は実測前。超大recordは切捨てを完全本文と呼ばずGapとする。番号付きrotationとmanifestの順序一覧、run上限到達はtrace停止+警告、進行中runを黙って消さない。容量整理は利用者の明示削除、既存saveへ影響なし。trace無効でも会計履歴は通常通り保存する。

末尾改行なし/不完全JSONは最後の一行だけ隔離して読む。中間不正行・sequence欠番・重複は検出し完全性false。queue drop時は欠損counterをmanifestと後続Gapに記録、全部保存不能の異常終了も正常完了印を付けない。

全文prompt/response保存はDEV個別設定でoffを推奨。内部記憶trace自体にも創作/私的内容があることを案内しローカル保存・自動uploadなし。secretを受け取らない型allowlistを先行、error/URLはsafe code/非秘密IDへ。自由textへの認証echoを検出した場合はtraceに転記せず隔離し、秘密除外を単なる正規表現マスクだけに依存しない。

## 外部分析例（DuckDB、実行は未検証）

```sql
SELECT speaker_id, count(*) AS speech_count
FROM read_json_auto('events-*.jsonl', format='newline_delimited')
WHERE kind = 'TurnEnded' AND outcome = 'spoken' AND commit_status = 'committed'
GROUP BY speaker_id;
```

同じIDでDecisionCompletedとSpeakerSelectedを結合すれば希望/当選比、TurnEndedで沈黙率/latency、LlmCompletedのcost source/model revisionで費用、MemoryCompactedで圧縮頻度を集計できる。金額集計は整数nano単位で行い浮動小数点を会計へ戻さない。モデル品質は記録だけから自動断定しない。


## 2026-11-30: 活動・金銭分離によるtrace契約改訂

計画中JSONLにはactivity.unit(requests/tokens/legacyMoney)、energy basis、予約/精算revision、moneyPolicy.mode/revision、fee.source/nullable amountNanoUsd/reason、adapter、probe結果/usage有効性/token上界根拠を追加する。Unknownのamountはnull。生本文/秘密/credential referenceを追加しない。既存実装は独立DEV読取り画面までで、JSONL出力は未実装。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## AODの記録候補（形式未採用・writer未実装）

[設計/不足項目](AMBIENT_OBSERVATION_DESIGN.md)に合わせ、Decision eligibility/参加済みdraw/skip code、精算後energy/候補重み/除外code、input countと推論の別カウンタ、構造検証code、公開行動の旧/提案/確定値・採否を候補fieldへ追加する。モデル内部推論やAPIキーを取得せず、架空reason/全文入力もprivate扱いで通常UIへ流さない。

観測有無A/Aは同じFakeのLLM/RNG/公開結果/会計/記憶を比較し、記録失敗はGap/完全性falseへ。queue/record/run上限は既存値を提案として維持し、勝手に採用済みや0負荷と扱わない。過去の未保存理由を現在状態から埋める分析は禁止。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。


IMP-041の性能ログは[独立schemaVersion 1](PERFORMANCE_PROFILE.md)。通常版にも存在するため、このDEV診断形式のpayload/内部値は共用しない。IMP-007の診断writer完成とは区別する。

## IMP-048 の送信時点の予算

Execution の DEV 記録は、計上対象設定、claim トランザクションで観測した確定計上量、同時点の上限を保持する。フィールドは count_towards_world_budget、world_usage_before、world_cap_before。旧 claim と独立接続テストは該当値を null とし、上限なしの世界でも world_usage_before は記録する。上界・予約を持たない実行は当該フィールドが null になる。既存の使用量と独立した口座の計上量を参照する。処理時間プロファイルの公開項目に追加しない。


発話判断の既存結果分類がPurposeContractとなった場合、SQLiteに保存済みの固定値を実行スナップショットの `decisionFailure` に含める。`code` は違反条件、`field` は該当する定義済みフィールド名またはnull。保存後の `decisionRejected` ステージでは実行ID・ターンIDを含む。同じ詳細は後続の精算スナップショットにも現れる。

### 発話判断の補正実行

補正の実行スナップショットには任意の `originalDecisionId` と `decisionCorrectionVersion` を追加する。既存の `turnId`、`agentId`、`executionId`、通信・結果・利用量・確定ターンを結び付けて、同じターン内の追加実行を識別する。通常版のSQLiteには固定コードを持つ元実行とのリンクを保持する。初回違反率は補正実行を除き、補正の実施件数、成功率、追加利用量、補正後に停止した件数はこのリンクと既存factから集計する。登録済み・未送信は送信回数に加えない。応答本文、修正前の値、判断理由や記憶は診断へ追加しない。

R40の上限到達診断は実行スナップショットの任意フィールド `outputTokenLimitReached` に記録する。固定の `basis`（`Explicit` または `ConfirmedUsage`）と正の `sentLimit` のみを値に持つ。数量の根拠は既存の入力・出力カウンターと報告元を使い、`reportedReasoningOutput` と `elapsedMs` は取得できた場合に記録する。SQLiteは既存の `Truncated` に対する詳細factを追加し、このfactのない行は原因不明のまま扱う。実際に補正を登録すると `originalDecisionId` と `decisionCorrectionVersion` を持つ別実行が現れ、送信有無と結果はその実行の通信・結果factから確認できる。過去の診断に対する推定補完は行わない。
