# 基本設計: エラー・復旧

状態: 2026-11-28 外部レビュー修正版。関連R02/R05/R06/R08〜R10/R13。safe DTOはcode/safeMessage/requestId/executionId?/targetRevision/recoveryAction/口座別確度のみ。raw provider body/header/URL query/プロンプト/秘密を返さず、ログもallowlistに限定。

| 分類 | 会計 | 世界/本人状態と復旧 |
|---|---|---|
| Validation/Conflict | 未送信・新予約なし | 対象draft保持、対象revision再取得 |
| BudgetDenied | 事前判定不足で送信なし | 本人/全体待ち、補充/精算。普通の不足 |
| StaleBudgetSnapshot | 候補判定後の正当なperiod/価格/口座revision変化 | 当該turn interrupted/保留、再抽選なし、次安全境界で再計画 |
| InvariantViolation | 同じ予算snapshotなのに予約不能、二重解放等 | 世界Error、新規送信禁止、単なる発話失敗へ隠さない |
| TransportUnsent | 送信意図前または未送信が証明された分だけ解放 | 接続修正、本人保留 |
| ProviderRejected/TransportLost | 根拠がある口座だけ精算、残りUnknown保持 | 接続保留、無条件retryなし |
| OutputInvalid/ResultMissing | 本文採否と無関係に口座別精算 | 判断失敗/生成失敗。要約本文喪失は新ID復旧経路 |
| MemoryNoProgress/ConfigurationBlocked | 消費済み料金は保持 | 設定/モデル/分割上限を修正、active head維持 |
| StorageFatal | 既存hold/台帳保持 | 世界Error、送信禁止、保存できない成功を返さない |
| SecurityRejected | 新規送信なし | URL/ZIP/IPC操作拒否、既存データ維持 |
| Sleep/Interrupted | 取得済み口座は保持、未確定だけUnknown | Paused復元、埋合せ/未確定再送なし |

部分精算の正本は[BUDGET_ACCOUNTING](../simulation/BUDGET_ACCOUNTING.md)。課金不明を「請求なし」に変換しない。判断の一部失敗者は候補除外、全判断失敗はTurnFailed、正常な不参加/希望なしはSilenceRecorded。発話生成失敗は再抽選しない。

## 安全停止と時間制御

pause/stop/終了は新規送信を禁止し、送信済みを待つ間は進捗と設定deadlineを表示。「待って安全保存」か「送信済み処理を打切り」を利用者が選べる。打切りは追加送信せず、取得済み本文だけ検証、未完成発話非公開、未確定口座はUnknownとして保存する。timeout/cancelは課金取消でない。記憶stagingも保存する。

安全境界保存後にPaused/Stopped、保存失敗時はErrorで終了成功を返さない。pause/stopはcommandIdで冪等、Pausing中resumeはBusy、stop優先。強制終了では送信意図から課金不明に倒す。ターン180秒を超えても多重turnを開始しない。各timer候補は[LLM_INTEGRATION](LLM_INTEGRATION.md)を参照。

## 結果と課金の独立した復旧

排他→DB整合性/migration→transport/口座別状態の復元→未完turn中断→pending操作再検証→snapshot→Paused。既精算口座は変えず、送信意図があり通信が終端でないものはInterrupted、未解決口座だけUnknown。確定event/経験を二重配布しない。

usage/価格照会は旧executionへ根拠付き追記、既精算の差分訂正も二重計上しない。要約本文がない場合は[MEMORY_MANAGEMENT](../simulation/MEMORY_MANAGEMENT.md)の管理操作を提供する。同一executionの自動再送は不可だが、旧holdを保持して新ID/新予算予約/追加費用確認で失われた段階だけ実行できる。課金の解決と本文の復元は別の完了条件。

## Import復旧

不明課金を含む整合full archiveもPaused/復元確認待ちで取り込み、公開履歴と記憶を閲覧可能にする。未知実行を復元しただけで送信せず、会計解決/再認証/予算設定と明示再開まで開始を拒否する。同じ台帳originを重複計上/巻戻ししない。[EXPORT_FORMAT](EXPORT_FORMAT.md)が手順の正本。

将来Webのtab/Worker消滅、storage容量喪失はnative同等の通知保証としない。同期の自動再開・ブラウザ復旧実装はMVPに追加しない。

第2回レビュー補足: BudgetWaiting中も管理安全境界で補充/設定を反映し再評価するが、run_intent=falseやscope guardありでは自動再開しない。guardはPaused→Stopped→start/restart/接続テストでも存続する。非推論無課金照会と課金結果照会の扱いはSTATE_TRANSITIONSを正本とする。

## v0.6 の可視性と設定不足

M07/D10にはoperation/旧execution・残hold・結果Missing/費用Unknownの別・追加予約・根拠付き復旧操作を残す。開始後MEMORY本文/判断理由/抽選内部値は返さず、対象範囲ID/件数/失敗codeで復旧する。DEVではreadonly詳細可。

DEFAULT_LLM_MISSING/BUDGET_TEMPLATE_MISSING/INCOMPATIBLE_BUDGET/CONTEXT_TOO_SMALL/OBSERVATION_STALE/PRICE_REQUIRED/SAFE_BOUND_MISSINGを理由付き設定blockerとして区別する提案。draftは保存可、開始は拒否。保存で自動fallback/補充/再テストなし。trace書込失敗はDEVの完全性警告で、業務commitや会計失敗へ偽装しない。


## 2026-11-30: 料金不明と実行障害を区別

上限なしRequestsの料金/usage欠落は正常なUnknown料金。無効本文/拒否/認証/通信不明/セキュリティ拒否は既存失敗処理。Protectedの料金不足を黙って上限なしへ変えない。Tokensの必要usage欠落は保留を残し回数へ自動切替しない。旧Money活動はLegacyActivityBudget、同意不足はMoneyConsentMissing、安全料金不足はMoneyProtectionUnavailableとして具体的設定へ案内する。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。

## 2026-11-30: 応答失敗の固定分類を保存

IMP-034、R05/R06/R08/R09/R15。`inference_evidence.evidence_json` に任意の `resultFailure` を追加し、パーサーと用途検証で判定した固定分類だけを保存する。値は `PurposeContract / Missing / CredentialEcho / HttpStatus / Malformed / Truncated / ToolRequested / Refused / Empty / Unsupported`。成功時は項目なし。HTTP 200でも本文の打切り・空本文等を区別でき、既存の `result`、通信確度、usage、口座別精算とは独立する。

新規DB列やmigrationは不要。旧記録には分類を補完しない。同一execution/revisionの再記録では旧記録にない診断項目だけを比較から除外し、元の記録を保持する。既存分類や使用量等の不一致はConflict。認証echoを含む本文・内部推論・provider ID・任意エラー・header・秘密は保存しない。通常UI/IPCへの詳細追加、自動再送、自動再開、全DEV画面/JSONL出力は今回の範囲外。[検証記録](../verification/result-failure-diagnostics/RUN_RESULTS.md)を参照。



## 2026-12-03 G2の固定分類（IMP-034 / C4b-5）

上記2026-11-30の保存先・revision互換は旧Alphaの履歴。現在はG2の`resource_result_failures`へ同じ固定10分類だけを保存する。Native所有claimと既存Invalid/Missing factが必要で、同一分類の再実行だけを許し、異なる分類・成功factへの分類・UPDATE/DELETEを拒否する。旧DB移行や旧Invalidからの原因推測は行わない。

通信/primary result/usageの保存と口座精算は現在のG2契約を維持する。primary factを先に保存し、分類保存に失敗しても両口座・有限probeの精算/隔離を試み、Knownを消したりUnknownをゼロにしたりしない。本文/内部推論/任意provider field・URL・エラー・秘密を受け取らず、通常UI/IPCへ詳細を追加しない。新規HTTP/推論/再送許可を作らない。[Native内部writer](../../crates/mederium-desktop/src/resource_ledger/result_failure.rs)・[保存/障害回帰](../../crates/mederium-desktop/src/resource_ledger/result_failure/tests.rs)・[検証](../verification/resource-financial-core-retirement/RUN_RESULTS.md)。


## R23: 記憶整理の原因案内

MemoryProviderFailedを一律の接続失敗だけにせず、固定resultFailureから出力途中終了・本文なし・拒否・形式不適合等を通常向け固定文言へ投影する。認証/利用制限/提供元エラーは保存HTTP分類から案内する。旧記録や未知分類は原因不明として明示し、任意provider文字列を返さない。世代・jobをまたぐ別実行の理由は混ぜない。

目標サイズ未達だけではMemoryNoProgressを新規発生させない。出力枠/hash/計測根拠等の採用検証失敗はMemorySummaryValidationFailedと区別する。旧MemoryNoProgressは互換読取を維持する。処理回数・予算不足・中断・設定不足にはそれぞれ次の操作を案内する。再試行・保留解除・予算付与を通知で自動実行しない。


## AOD候補の失敗時処理

正常な本人判断がない場合は旧公開行動を維持する案。モデル不正/通信失敗/費用不足/未参加/中断/保存失敗から「読書を始めた」「疲れた」等を捏造しない。turn全体Failed/Interruptedは新行動を確定しない保守案で、正常に採用できた個人更新との境界は[設計](AMBIENT_OBSERVATION_DESIGN.md)とAOD-Q05に記録する。現在値の復元はlast observed、既存のUnknown/会計guard/明示再開を保護。DEV traceの欠損はGap/完全性falseとし、業務失敗や正常沈黙へ変換しない。


## R28: 確認時刻と変更項目別の再確認

料金・能力の資料期限による失効は[ADR0017](../adr/0017-fact-scoped-model-confirmation.md)で置換する。確認時刻をnativeで記録し、旧期限は互換読込だけ。変更factsに応じた能力/料金の確認と固定codeによる具体的修正案内を追加し、旧spec/receiptを保持する。予算時計/短い承認TTL/Unknown/会計ガードは変更しない。[検証](../verification/model-confirmation/RUN_RESULTS.md)。


## G2の既知超過を確認する通常導線

停止中の「利用実績と復旧」から超過を確認する。未確定usageや未精算の口座があれば先に実績を確認する。同一固定モデルの入出力上限を設定画面で改訂・再確認した後、Nativeが過去の要求と現在の契約/経路/資格情報のrevisionを照合して確認内容を作成する。rendererは上限や要求identityを送信できない。

表示された最大usageと訂正上限を明示承認しても、原usage・保留・世界上限を変更せず、外部送信や会話の再開を行わない。接続隔離がある場合は別の明示接続確認を必要とする。確認の期限切れ、Power/停止epoch/clock session、モデルや安全条件の変更時には再確認する。同じ実行IDの自動再送は行わない。[実装・検証](../verification/resource-overrun-review/RUN_RESULTS.md)。
