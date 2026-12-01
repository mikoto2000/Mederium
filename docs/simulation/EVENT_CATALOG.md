# イベントカタログ（論理案）

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。正常発話/沈黙/ActivityChangedは維持。Dormant/refill/careは技術・管理receiptであり住人が眠る/感謝する公開物語イベントにしない。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

H-08補足: 管理適用時のテーマ/入退出は管理安全境界で所属/設定へ反映し、公開内容をpublication_pendingへ積む。下表の公開event/本人経験は次の実turnで一回だけ確定する。管理適用だけのTurnStartedは作らない。参加直後退出など複数変更はFIFOで移送し、公開時の参加者/経験配布規則を同snapshotに固定する。

M-08補足: `DebtIssued/Assigned/Absorbed/Reversed/Refunded`はManagementの追記会計イベント。payloadはdebtId/executionId/accountId/originEvidenceRevision/allocationPeriodId/amount/operationKey、訂正時は元allocation参照を持つ。usage_entriesと同transaction・一意operationKeyで二重控除/還元を防ぐ。請求実績のUsageRecordedと債務予算控除を合算しない。公開履歴/LLMへ投影しない。

| イベント | 公開範囲 | 発生条件 |
|---|---|---|
| ThemeIntroduced | PLACE | 管理で受理・適用したテーマを次実turnで公開 |
| AgentJoined / AgentLeft | PLACE | 管理で確定した参加変更を次実turnで公開 |
| UtterancePublished | PLACE | 完成発話の確定 |
| SilenceRecorded | PLACE | 発話なしのターン（失敗と区別） |
| ActivitySkipped | 管理/DEV | 参加抽選不参加・予算不足 |
| SpeakingIntentDeclared | 本人/DEV | 検証済み判断結果 |
| SpeakingRightGranted / Denied | 本人/DEV | 抽選結果（本人分のみ） |
| MemoryCompacted | 管理/DEV | 要約・参照範囲確定 |
| TurnStarted / Completed / Failed | 管理 | ターン処理の状態変化 |
| BudgetReserved / UsageRecorded / UsageUnknown / BudgetReplenished | 管理 | 会計状態変化 |
| WorldPaused / Resumed / Stopped | 管理 | ライフサイクル変更 |
| SettingsChanged | 管理 | 設定リビジョン確定 |

## 共通 envelope（レビュー用提案）

`id:UUID, worldId:UUID?, placeId:UUID?, turnId:UUID?, sequence:u64, subjectAgentId:UUID?, visibility:Place|Self|Management, schemaVersion:1, payload:typed, recordedAt:UTC`。app会計はworldIdなし可、Placeはworld/place必須、SelfはsubjectAgentId必須。sequenceはDBが単調割当。記録時刻・内部ID・schemaは管理情報でLLMへは渡さず、順序と必要な経験内容だけ投影する。

| type | payload 必須フィールド（共通ID以外） | 制約/原子性 |
|---|---|---|
| ThemeIntroduced | commandId, text | publication_pending消費・公開・経験追加を同commit。管理適用済み設定は再変更しない |
| AgentJoined / AgentLeft | membershipId, displayName | publication_pending消費・公開・境界参加集合への経験配布を同commit。所属設定は管理安全境界で適用済み |
| UtterancePublished | speakerId, displayName, text, executionId | turnごと一意、完成検証後だけ公開 |
| SilenceRecorded | cause=NoParticipation/NoPositiveIntent | 正常沈黙。失敗原因・他者内面を公開しない |
| ActivitySkipped | cause=ParticipationLottery/Budget/Memory/Connection | Management、DEVの本人別診断のみ。通常は復旧metadata、LLM入力不可 |
| SpeakingIntentDeclared | wantsToSpeak:bool, speakingDesire:int0..100, reason:string | Self、検証済みJSONだけ |
| SpeakingRightGranted | ownDesire, ownEnergy, ownWeight | Self、他者の数値/名前/理由なし |
| SpeakingRightDenied | cause=NotCandidate/Lost/Unavailable, ownWeight | Self、他者の抽選情報なし |
| MemoryCompacted | previousSummaryId?, summaryId, range, revision | Management、head更新と同commit。本文はsummary参照 |
| TurnStarted | snapshotRevision, participantIds, publicCutoff | Management、snapshot保存時 |
| TurnCompleted | outcome=spoken/silent | Management、公開/経験と同commit |
| TurnFailed | stage, safeCode, outcome=failed/interrupted | Management、正常沈黙とは別 |
| BudgetReserved | executionId, reservationIds, priceRevision | Management、全口座予約と同commit |
| UsageRecorded | executionId, accountId, usageEntryId, evidenceRevision, certainty, settlementStatus | Management、当該口座の部分/訂正精算と同commit |
| UsageUnknown | executionId, accountIds, safeCode, heldReservationIds | Management、未解決口座だけhold継続、既精算口座は変更なし |
| BudgetReplenished | accountId, periodId, grantDelta, cause, commandId? | Management、補充と同commit |
| WorldPaused / Resumed / Stopped | cause, previousState, revision | Management、checkpointと同commit |
| SettingsChanged | ownerType, ownerId, previousRevision, revision, commandId | Management、秘密本文を含めない |

補助管理イベント: `UsageReconciled(executionId,entryId,evidenceRef)`、`ImportCompleted(archiveId,digest)`、`AgentDeleted(agentId,retainedScope)`。記憶/公開イベントへ投影しない。予約の解放はusage_entriesのreleaseと関連予約状態で追跡する。

配信の正本はDB commit、UI通知は再取得可能なsequence付き差分。重複event IDを拒否し、経験PKで二重配布を防ぐ。SelfとManagementは公開履歴検索から除外、Selfは本人経験以外へ混ぜない。failed/interrupted turnも本人が実際に経験した公開・本人イベントの範囲を保持する。公開イベントに存在しない管理失敗をLLMの出来事に捏造しない。

## 可搬イベントの境界

イベントはdomain型とschema versionを持ち、Tauri Eventそのものを永続化形式にしない。UUID/sequence/visibilityとpayloadをJSON recordへ写像し、SQLite rowid/OS path/credential参照を公開契約から除く。UI配送・DB保存・将来Worker配送でも意味と情報境界を共通にする。同期の競合順序・分散sequence・イベントmergeはMVPには追加しない（NFR01、Q27）。

LLM入力は保存visibilityから直接決めず、INFORMATION_BOUNDARIESの投影allowlistを使う。SpeakingRightGranted/DeniedのownWeight等も管理詳細に留め、本人へは当落だけ。管理イベント `MemoryRecoveryAuthorized(jobId,stepId,oldExecutionId,newExecutionId,generation)` と `PendingCommandResolved(commandId,target,acceptedRevision,appliedRevision?,status,safeCode?)` を追加し、課金/圧縮/保留操作を追跡する。どちらもManagementで世界内経験にしない。

## v0.6 投影と診断の分離

R14/R15: 既存の保存event/会計eventは保全するが通常購読は公開発話/公開テーマ/入退出/正常沈黙だけのallowlist。Decision/抽選/MemoryCompacted/STATE更新はDEV専用、技術失敗はD10の無害な運用通知へ。テーマのAccepted/Appliedは管理受付、既存ThemeIntroduced（意味としてThemePublished）は次実turnの公開で、同じ通知へ混同しない。

診断イベントはrun/turn/agent/execution/sequence/revisionで相関し、pending/committed/interruptedを明記。追加乱数を消費せず抽選の既存値を観測する。永続業務eventとtrace書込の成功は独立。traceから予算/記憶を復元しない。


## AODの新kind候補（製品未実装）

| 候補kind | 公開/確定時期 | 経験と制約 |
|---|---|---|
| PublicActivityChanged | 正常Spoken/Silentの終端transaction | 変更のある本人/在席者へPlace経験。Keep/同じtextでは追加しない。私的reasonや技術失敗から生成しない |
| SceneIntroduced | 保存後、次実turnの開始transaction | Themeとは別。開始時の在席者へ一度だけ。投入推論0、他者の行動/発話を強制しない |

既存kindの追加enum/CHECK/allowlist/migration/復旧/coverageの実装は別承認後。[設計案](../design/AMBIENT_OBSERVATION_DESIGN.md)。SilenceRecordedは引き続き現行の公開/本人経験/記憶入力へ含める。観察者への受け付け通知は実イベントの先行確定ではない。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。
