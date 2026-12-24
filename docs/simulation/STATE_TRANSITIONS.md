# 状態遷移（基本設計案）

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。BudgetWaitingの世界予算不足をDormantとして扱い、runIntentと安全guardに従って更新後再開。明示pause/stop/restartは自動開始しない。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

第2回レビューの管理境界規則は末尾節を正本とする。「次境界」は管理安全境界を指し、次turn開始を必要としない。

| BudgetWaiting中の操作 | 安全境界の処理と再評価 |
|---|---|
| 活動可能agent追加 | 所属/設定を適用、公開内容を保留、本人のモデル/記憶/全予算/guardを検査 |
| 予算補充 | 付与と債務吸収を原子的に反映し余力再計算。Unknown/guardを解除しない |
| 基本活動容量変更 | 分母変更、付与額は増やさず元気を再計算 |
| モデル/接続変更 | profile/接続先binding/文脈を再検証。変更だけで接続テスト・有料推論を起動しない |
| 記憶圧縮不能の解消 | 文脈/出力/元本文範囲を再検証。guard/予約/新ID承認規則を維持 |
| agent退出 | 参加集合から除外、公開は次実turn。全退出はStopped/run_intent=false |
| 複数保留操作 | accept_sequence FIFO、対象別revision/依存失敗を同commit、無関係targetは継続 |
| 異常終了後 | Appliedを再適用せずpending再構成、Paused/intent=falseで管理適用。明示再開まで推論禁止 |

上記適用後も自動再開は元のrun_intent=trueかつ活動可能かつ全guard解除時だけ。Paused/Stoppedを編集でRunningにしない。

```mermaid
stateDiagram-v2
    [*] --> Stopped
    Stopped --> Running: 明示開始
    Running --> Pausing: 一時停止要求
    Pausing --> Paused: 安全境界
    Paused --> Running: 会計guard解除後の明示再開
    Running --> BudgetWaiting: 全員予算不足
    BudgetWaiting --> Running: 補充・再開条件成立
    Running --> Error: 重大エラー
    Error --> Paused: 復旧
    Running --> Stopping: 停止要求
    Stopping --> Stopped: 保存完了
    Paused --> Stopped: 停止
    BudgetWaiting --> Stopped: 停止
```

ターン: Preparing → Compacting → Selecting → Evaluating → Arbitrating → Generating → Committing → Completed。候補なしは Silent → Committing。生成失敗は Failed → Committing（継続可の場合）。重大エラーは Error。沈黙は稼働状態ではない。

AGENT: 未参加 / 待機 / 要約中 / 判断中 / 傾聴 / 発話中 / 予算待ち / エラー。推論は通信・本文結果・usage取得・各口座の予約精算を独立管理する。送信前の未送信証明がある場合のみ解放可能。

## 詳細遷移表（レビュー用提案）

関連 R02/R03/R05/R06/R10。永続化は [DATA_MODEL](../design/DATA_MODEL.md)、異常処理は [ERROR_HANDLING](../design/ERROR_HANDLING.md)。初期図の Error は復旧まで推論禁止。全状態で snapshot 読取と停止要求を受け付ける。未記載遷移は InvalidState とし状態を変えない。

| 現状態 | 入力/条件 | 次状態 | 原子的記録・制約 |
|---|---|---|---|
| Stopped | start、参加者/接続/文脈/予算正常 | Running | 明示開始を記録。ゼロ人は開始拒否 |
| Stopped | 不足設定/予算 | Stopped | 検証結果のみ。テーマなし/一人は許容案 |
| Running | pause | Pausing | 新規送信禁止、送信済みだけ終了待ち |
| Running / Pausing | stop / 終了承認 | Stopping | stopを優先、新規送信禁止 |
| Pausing | 安全commit完了 | Paused | checkpoint保存 |
| Stopping | 安全commit完了 | Stopped | 保存成功後のみ終了可 |
| Paused | resume、前提正常 | Running | 次ターン1回、遅延補完なし |
| Paused | stop | Stopped | checkpoint保存 |
| Running | 全員予算/要約費不足 | BudgetWaiting | 次turn/LLMを作らず待機理由保存 |
| BudgetWaiting | 補充境界/手動補充で条件成立 | Running | ユーザー開始済みの稼働に限り再開、補完なし |
| BudgetWaiting | pause / stop | Paused / Stopped | 補充による自動再開を解除 |
| Running | 全員が非予算理由で活動不能 | Paused | 手動確認を要求、反復失敗を防止 |
| Running | 境界で参加者0 | Stopped | 退出event後停止 |
| Running / Pausing / Stopping / BudgetWaiting | OS sleep | Paused | 新規送信禁止、通信中断と未解決口座だけ不明管理 |
| 任意 | DB/整合性/安全性の重大障害 | Error | 可能な範囲でcheckpoint、送信禁止 |
| Error | 整合性確認と手動復旧 | Paused | 自動再送しない |
| 通常版の起動 | 新規DB、または実行意図と未完ターンがない保存済みStopped | Stopped | 実行意図なし。会計の復旧は保存済みの事実に従う |
| 通常版の起動 | 既存Paused、観察中断、その他稼働中または矛盾したチェックポイント | Paused | 実行意図なし。未完ターンをInterruptedとして終端し、未確定の通信・使用量・口座は復旧契約に従う |

同じ start/pause/stop command ID は冪等。同内容でも別startをRunning中に送れば AlreadyRunning。Pausing/Stopping中resumeはBusy。管理画面への遷移は稼働に影響しない。設定/テーマ/所属変更はキューへ受理し、実行turn中は終端、turn間待機/Stopped/Paused/BudgetWaitingは管理安全境界で適用する。

## ターン遷移

| 状態 | 正常出口 | 例外・停止 |
|---|---|---|
| Preparing | 境界適用commit→Compacting | 不正pendingは拒否、重大保存失敗→Error |
| Compacting | 必要な本人要約→Selecting | 失敗者を保留。他者は続行、全員不能なら世界待機 |
| Selecting | ID順に参加抽選→Evaluating | 全員不参加はSilent |
| Evaluating | 同一snapshot、全結果確定→Arbitrating | 不正判断者除外。全判断失敗ならFailed |
| Arbitrating | 正重みから一人→Generating | 候補0はSilent、正当なrevision変化ならInterrupted、不変条件/保存障害ならError、再抽選なし |
| Generating | 完成・検証→Committing | 空/不正/失敗はFailed、未完成非公開 |
| Silent / Failed | outcome付きでCommitting | 正常沈黙だけSilenceRecorded |
| Committing | 経験・結果・turn終端を一括commit→Completed | disk/DB失敗→Error |
| 非終端 | 停止要求 | 新規LLM禁止。送信中完了を反映、未開始段階はInterruptedでcommit |

Completed の outcome は spoken/silent/failed/interrupted。turn ID/番号を再利用しない。境界で公開済みテーマ/入退出と予約精算は、後段の失敗でも巻き戻さない。途中crashは確定済み範囲だけ復元し、未完turnを再実行しない。

## AGENT と推論

AGENT 状態は当該turnと在席/記憶/予算から導出する。未参加→参加で待機、待機→要約中/判断中/傾聴、当選→発話中、turn終端→待機。予算/記憶不足→予算待ち、非予算障害→エラー保留。退出は次境界で未参加へ。予算枯渇でも在席中は経験を取得。管理表示のエラー保留と人格的状態を混同しない。

| 軸 | 状態・許可遷移 | 不変条件 |
|---|---|---|
| transport | NotSent→SendIntentRecorded→Responded/Interrupted/CanceledAfterSend、未送信のCancelled/FailedBeforeSend | SendIntentRecordedをdurable保存してからHTTP。Interruptedから同IDで再送しない |
| result | Pending→Valid/Invalid/Missing、Missing→Validは根拠ある結果復元のみ | usage確定から本文成功を推定しない |
| usage | NotAvailable→Partial/Complete/Estimated、根拠revision付き訂正 | 入出力/reasoning等の欠落を0としない |
| reservation（各account） | Held→Unknown/Settled/Released、Unknown→Settled、Settled→Settledは差分訂正のみ | 二重解放なし、既精算を再加算しない。Releasedは未送信証明のみ |
| memory step | Pending→WaitingBudget/Running→Succeeded/ResultMissing/Blocked、ResultMissing→新generationのRunningは明示承認のみ | 旧execution/hold維持、新execution予約、成功staging再利用、head一括CAS |

集約表示はFullySettled/PartiallyUnknown/Unresolvedで、実行の単一stateへ統合しない。crashは取得済み証拠/既精算口座を保持し、未確定分だけUnknownへ。全scopeで送信前予約する規則は維持する。

保留操作はAccepted→Applied/Rejected/DependencyFailed。対象別accepted/applied revisionとFIFOをDATA_MODELに従い管理し、同じtargetの失敗依存だけ止める。停止中は安全境界で適用する。再起動直後の停止状態は[起動時ライフサイクル](../design/STARTUP_LIFECYCLE.md)に従い、自動送信しない。

ライフサイクル独立の復元会計guard AccountingReviewRequiredがある場合は通常公開履歴/復旧metadata（記憶本文はDEV）と精算/設定を許し、start/resume/自動補充による稼働再開を拒否する。解決・再認証・必要予算の確認後にガード解除、明示再開。通常稼働のUnknown保持と、archive復元直後の開始許可は別条件。

## 実行環境との境界

状態/遷移可否/再入規則はdomain、sleep/終了/時計/送信結果を観測する処理はnative driverに分離する（NFR01）。Tokio/Tauriのsignal型を遷移の公開型へ含めない。将来のtab終了/Worker破棄をnative sleepと同じ通知保証としない。Web版の追加状態・同期による自動再開は未採用であり、MVPの明示開始・中断時のPaused復元・同IDのUnknown自動再送禁止を維持する。

## 第2回レビュー: 管理安全境界と実行許可（H-08/H-09）

ターン境界と管理安全境界を分離する。Runningの実turn中は終端、turn間待機/Stopped/Paused/BudgetWaitingは即時の管理安全境界でFIFO適用し、Errorでは復旧に必要な操作だけを許す。管理適用に架空turnを作らない。accepted/applied対象revision・依存失敗・冪等性は維持。テーマ/入退出の公開内容はpublication_pendingへ積み、次の実turnで順序通り公開し在席経験を確定する。

追加/退出/補充/容量変更/モデル接続変更/圧縮不能解消後に活動可能性を再評価。容量変更だけでgrantは増やさない。全員退出ならStopped。run_intentは人間start/resumeでtrue、pause/stop/終了/sleep/crash復元でfalse。BudgetWaitingからの自動再開はrun_intent=true、参加者/活動条件成立、全guard解除に限定。人間Paused/Stoppedの編集だけで再開しない。crash後pendingを再検証/管理適用してもrun_intent=falseでPaused。

AccountingReviewRequiredはライフサイクル独立の永続guard。scope(app/world/account)、blocker証拠、revisionを持ち、stop/restart/補充/設定/退出/初期化では消えない。start/resumeと共通gatewayの計画/予約/送信意図commit/HTTP直前にscopeとguard revisionを検証する。途中guard追加なら未送信を止め予約解放、送信済みの結果/精算は記録する。Decision/Utterance/Summary/ConnectionTest/承認新ID復旧、無料推論も全対象。

world guardはそのworldと関連口座、app金銭口座に未解決義務を復元した場合はapp guardを全世界/接続テストへ適用。帰属不明はapp scopeにする。worldを外した接続テストでもapp guardは残る。解除は根拠付き照合で全blocker解決、account/guard revision一致、必要な再認証/予算確認を満たす専用transactionだけ。無料かつ非推論と確認されたusage照会/外部画面の手動照合は許可、guard中の課金付き結果照会はMVP禁止。汎用迂回なし、通常公開履歴/復旧metadata（記憶本文はDEV）・exportは許可する。

## 一時速度・default変更の提案（R17/R19）

倍率0.5/1/2/4/最大を候補、interval_eff=base_interval/rate、next=max(last_start+interval_eff,last_end)。最大はlast_end直後、重複turnなし。待機中変更は同じlast_start/last_endでdeadlineを再計算し、既に過ぎたら次tickで最大1turn。実行中変更は推論を中断せず次待機へ。過去deadlineの埋め合わせなし。

pause/stop/sleep/障害/予算待ちは倍率より優先。再開は既存の管理状態/明示再開規則に従い、速度変更自体はrun_intentを立てない。同sessionのpause/resumeは倍率保持、stop/restartで1倍を推奨。会計時計/補充周期/agent入力/世界内時間は不変。最大は時間当たり消費が増える旨を明示し、全guard/並列/有限予算を維持。待機skipは未採用IMP-002。

default変更は管理安全境界で一括適用しturn内で混在させない。非互換agentは設定理由を保持し推論禁止、全員非予算理由で不能ならPaused。予算方式/残量の自動換算・圧縮・補充なし。


## 2026-11-30: 独立した金銭方針gate

Unconfiguredは準備不足、Uncappedの未確認/条件変更は確認待ち、Protectedの安全費用不足は設定不足。Runningへは既存全gateを通す。usageなしでも上限なしRequestsの有効出力は精算して継続できる。Tokensでusage不足は旧Unknown保持・停止/復旧規則のまま。方針切替、試験成功、料金記録だけで再開しない。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## R24 観察者へのテーマ通知

管理操作の受理/保存後は観察者のチャット通知へ即時投影してよい。本人へのテーマ公開/経験化は既存の管理安全境界と次実ターンを維持する。通知はsimulation_eventsを先行生成せず、実行中のimmutable turn snapshotを書き換えない。拒否されたテーマを成功通知として扱わない。


## AODの確定境界案（未実装）

新行動は判断の非公開stagingに留め、正常な終端transactionで現在値・差分event・在席経験・turn結果を一緒にcommitする候補。失敗/中断/guard/CAS/保存失敗では旧確定値を保ち、技術状態から新しい動作を作らない。pause/stop/reopenでは新推論なし。再起動時は最後の確定値を表示し、稼働状態は[起動時ライフサイクル](../design/STARTUP_LIFECYCLE.md)に従う。情景の公開は既存Themeと同じ開始境界を候補とし、同turnの他者未確定行動とは区別する。[詳細](../design/AMBIENT_OBSERVATION_DESIGN.md)


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。

## 定義の訂正

WORLD・SOULの訂正は `Stopped` かつ実行中ターンがなく、nativeの排他リースを取得できる場合だけ保存できる。停止処理中・一時停止・休眠・実行中は編集確定を拒否する。訂正操作は状態を遷移させず、次回の新規推論から新しい本文を参照する。

## R43 観察停止時のOS通知（IMP-094）

発火点は Native の確定処理における `Running → Dormant / Paused / Stopped / Error`。既存の実行意図・admission・epoch を使い、手動停止、一時停止と終了の境界を維持する。休眠の継続と起動時復旧では停止通知を発火しない。明示 Start の成功または休眠後の正常ターン完了で観察が再開する。同じ原因のまま内部的に `Running` に戻って再度休眠しても、同一停止の通知は繰り返さない。通知の失敗を遷移結果や精算結果へ反映しない。[遷移別の条件](../design/OBSERVATION_STOP_NOTIFICATION.md)
