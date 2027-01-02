# 基本設計: データと原子性

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。G2専用DBへworld token periods、resource executions/usage facts/account別receipts、stamina/energy/kind/recovery/care/alert receipts。旧DB移行・削除なし、C3切替/C4旧schema撤去。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

## Phase 1の物理化

製品migrationは`crates/mederium-desktop/migrations/`へ追加。定義/接続/profileは型検証済みJSON本文とid/revision/FKの投影列を持ち、SQLite CHECKでJSONと列の一致を検証する。WORLD/PLACEはsingleton/UNIQUEで単一に制限する。秘密は本文にも列にも保存しない。migration適用は同一transactionで版と正本SQL全文を保存・照合し、将来版/不一致は起動拒否する（全文比較はchecksum一致より強い同一性確認）。公開portable形式はこの物理schemaに依存させない。

Phase 1のbudget_accountsは手動単期の予約/部分精算基盤。日次/月次period・債務・全scope設定の完成はPhase 3であり、現時点で実送信を有効にしない。口座/予約/settlement_revision/差分台帳はBEGIN IMMEDIATE内で読み取り更新し、別接続による競合を直列化する。実際の検証範囲は[Phase 1実行記録](../verification/phase-1/RUN_RESULTS.md)。

## Phase 3の期間投影（作業中）

追加migration7は`budget_periods`へoriginごとのB/G/C/HとUTC境界を保存し、`budget_account_periods`が現在のsequenceを指す。既存`budget_accounts`は現期間の互換投影として残し、更新triggerは同じtransaction内で現期間へ数量をコピーする。`reservation_periods`は予約のoriginとorigin coverageを保持する。既存の定義/モック履歴/予約はperiod1へbackfillし、適用済みmigration1〜6は変更しない。

`budget_period_entries`は初期数量と差分から期間投影を再構成するための台帳であり、`usage_entries`の請求実績へ合算しない。triggerの責務はコピーと差分記録で、元気・補充・期間遷移・精算の判断を実装しない。旧期間のHはその期間へ残し、現在のDを過去期間Hの合計から求める。旧予約の実績は旧Cへ計上し、現在Cへ移さない。旧Hが変わったときは現在のbudget revisionも更新し、古い予約計画を無効化する。

新期間の数量、current pointer、互換投影、差分台帳、period command receiptは一つの`BEGIN IMMEDIATE`で保存する。receiptはcommand ID・対象・期待revision・新期間・境界だけで、キーや秘密のhashを持たない。これは承認済み境界を保存する内部APIであり、任意の期間更新IPCや補充timerを公開しない。時計異常・timezone設定・全scope設定との統合は[Phase 3の記録](../verification/phase-3/RUN_RESULTS.md)に従って後続検証する。

追加migration8の`budget_debt_entries`はOpened/Evidence/Absorbedを追記し、`budget_debt_effects`は同じentryに対応する期間内の吸収/返金を持つ。effectのaccount/periodはentryから参照し、別accountへ重複指定しない。replayは純粋なCarriedDebtのrevision・target・allocationとeffectを照合する。`budget_origin_coverage_entries`は既にorigin Cで賄った超過の追記記録で、`reservation_periods.origin_coverage`が現在投影。Cの訂正・coverage・債務根拠・effect・usage・予約状態は同じtransactionで保存し、既知請求の正本は引き続きusage_entriesだけとする。期間を閉じる前に未払いoriginを債務へ保存し、旧期間から現在への二重控除を避ける。無料を含む新規予約は未吸収債務があれば拒否する。期間開始・精算・補充で既存債務をorigin/実行作成順に吸収し、holdを原資にしない。

追加migration9の`budget_account_definitions`は実用口座のscope/unit/refill/IANA timezone・所有者種別・world/agent参照・active/config revisionを持つ。本人活動と接続テストの所有者を区別し、app/worldの日/月を必須とする。agent/worldの複合FKとactiveなscope/ownerの一意性で対応を固定する。単位/所有者/scope/refillを既存履歴へ上書きせず、新口座への切替を管理操作として実装する。既存mock口座を実用残量へ流用しない。

追加migration10/11の`budget_global_settings`/`budget_activity_settings`は管理target revisionに対応する適用済み設定を持つ。全体4scopeの更新・リンク設定・現在期間への明示差分、活動新口座の初回付与/旧口座のinactive化をcommand receiptと同じtransactionへ保存する。設定失敗で旧口座の状態も戻す。旧口座の残高・実績・保留は移動しない。画面の金額・累積数量は十進文字列であり、最大整数付近や負残量もJS numberへ変換しない。予算overviewは設定と口座数量を一つの読取transactionで取得し、モック枠や4制約の合算請求を返さない。

追加migration12の`budget_calendar_state`は会計UTC高水位・確認理由・revisionだけを持つ。単調時計の固定anchorはactor session内で保持し、再起動では新anchorへ切り替える前に未観測期間を検査する。確認状態は復旧しても残す。日月の複数口座の更新/各period receiptと高水位を一括commitし、確認要求のguard/Pausedも同じ保存境界へ置く。時計承認によるguardの限定解除は次節の専用receiptで検証し、timezone変更は後続工程とする。汎用guard解除IPCは設けない。

追加migration13の`budget_calendar_approvals`は時計確認のcommand receiptを保存する。現在時刻はnative clock portが供給し、承認snapshotとの時間差/期待revisionを検査する。承認した飛越だけ一回の現在期を作り、旧hold/実績/債務を保持する。限定した時計guard解除・全口座・高水位・receiptを同じtransactionへ保存する。別guardを消さず、承認で自動再開しない。driver/専用IPCへ接続し、注入時計による実command registryで確認した。timezone次境界変更と実WebView操作は後続工程として残す。

追加migration14は`budget_calendar_state.proposal`へcanonical JSONを持ち、確認画面のrevisionを実際に表示した口座/設定revision・付与量・期間へ結び付ける。確認中に内容が変わればclock/対応guardのrevisionも進め、適用時にlive proposalと一致しない承認を拒否する。任意のUI本文を保存せずnativeの管理metadataだけで構成する。receiptの再送はReplayedとして返し、driverが停止操作まで再適用しない。

追加migration15はAPPLICATION共通の`budget_timezone_settings`、口座ごとの次境界予定`budget_timezone_transitions`、期間別IANA snapshot `budget_period_calendars`を持つ。設定targetと当期の境界計算に使うactive zoneを区別し、旧期の時刻/資金/保留を変更しない。予定の上書きでも付与しない。旧境界でtimezone・期間・新付与・予定解除・IANA snapshotを一括commitし、古いsnapshotは残す。手動口座はzone metadataだけを変更する。口座設定revisionは管理targetと独立に単調増加し、timezone変更で凍結予算を無効化する。

実用口座の作成は世界がRunningでなく未完了turnもない場合に限る内部API。新規付与・period・定義は同じtransactionで保存し、定義失敗時の初回付与もrollbackする。保存した定義から5scope snapshotを読み、凍結予約時にもscope/owner/activeを再検証する。実用口座はlegacy/mock予約経路を拒否する。未登録agentの接続テストは別の活動口座と同じapp/world4口座を使う。画面からの管理receipt・リンク設定・停止中の単位切替は最小IPCへ接続済み。timezone変更の次境界適用・実接続目的とのbindingは後続工程であり、汎用設定IPCは公開していない。

追加migration10の`budget_global_settings`はworldと4口座のFK・リンク状態・設定revision・検証済みDTOを保持する。`Change::GlobalBudget`は既存の管理queue/receiptを使い、4scopeの更新とリンク状態・適用revisionを同じtransactionへ保存する。金額はDTO/JSONでも十進文字列。リンク中のworld基本容量はdomainでappに揃え、独立後のworld値はapp編集で勝手に上書きしない。既存Gは原則保持し、現在期間にも適用する明示指定がある場合だけ基本容量の変更差分をGへ加減する。C/H/旧D/債務を消さず、過去の追加付与も保つ。時計はactorからUTC入力を受け、初期期間作成を時計なし/仮の0時刻で実行しない。公開IPC/最小画面・活動口座切替は接続済み。timezone切替と実LLMへの経路統合は引き続き後続工程とする。

状態: レビュー用提案。関連 R01/R04〜R10、AC01/04〜10。実行可能 migration は今回作成しない。

## 型・所属

ID は UUID v4 文字列（domain では別 newtype）。順序は ID で推定せず `turn_no` / `sequence` を使う。管理時刻は UTC、補充期間は設定済み IANA timezone と境界 UTC を保存。UUID と乱数は差替え可能。削除 AGENT は tombstone と名前スナップショットで公開履歴の参照を保つ。

金銭は USD の 10^-9 単位を signed 64-bit 整数として保持する案（Q06）。料金は100万 token あたりの単位額で持ち、予約は切上げ。全演算は中間拡張整数と overflow 検証を使う。トークン・回数は非負整数。利用可能残量だけは超過時に負を許容。

## SQLite 論理スキーマ

ここはMVP用の物理永続化案。WORLD/PLACE/AGENT、event、experience、budget、executionの意味と不変条件はdomainに置き、SQLx row型をengineへ公開しない。可搬形式は [EXPORT_FORMAT](EXPORT_FORMAT.md) を正本とし、SQL schema versionとarchive versionを独立管理する。

表記: PK 主キー、FK 外部キー、UQ 一意。全表に必要な schema version を付ける。列の JSON は型別 schema で検証し、SQL 制約の代用にしない。

| テーブル | 主な列・制約 |
|---|---|
| schema_migrations | version PK, checksum, applied_at |
| app_settings | singleton PK CHECK=1, revision, timezone, global_budget_link, ui_json |
| worlds / places | id PK, world_id FK（places）, singleton_slot UQ CHECK=1, name, markdown, active_revision |
| agents | id PK, world_id FK, name, description, soul, connection_id FK, model_revision, deleted_at |
| connections | id PK, provider, normalized_url, auth_mode, credential_ref（秘密でない参照）, revision, network_policy_revision, timeout_profile_json, concurrency |
| model_profiles | id PK, connection_id FK, model_id, capabilities_json, context_limit, output_limit, tokenizer_policy, billing_class, sources_json, confirmed_at |
| setting_revisions | id PK, owner_type/id, target_key, revision, validated_json, UQ(owner_type,id,revision) |
| pending_commands | command_id PK, payload_hash, target_keys_json, expected_target_revisions, accepted_target_revisions, accept_sequence UQ, validated_payload, status, applied_revisions, applied_turn_id, safe_error（秘密登録は対象外） |
| memberships | id PK, agent_id FK, place_id FK, joined_sequence, left_sequence; 現在所属は agent ごと1件 |
| turns | id PK, world_id FK, place_id FK, turn_no, status, outcome, snapshot_revision, public_cutoff, started_at, completed_at; UQ(world_id,turn_no) |
| turn_agents | (turn_id,agent_id) PK/FK, membership_id FK, revision, participation_energy, selected, desire, wants, weight_energy, weight, result, reason |
| events | id PK, world_id/place_id/turn_id FK（適用時）, sequence UQ, type, visibility, subject_agent_id FK, payload_version, payload_json, recorded_at |
| experiences | (agent_id,event_id) PK/FK, experienced_turn_no, kind; 公開は在席証拠、private は本人一致 |
| memory_heads | agent_id PK/FK, revision, summary_id FK nullable, compacted_through; 比較更新 |
| memory_summaries | id PK, agent_id FK, previous_id FK, text, input_range_json, prompt_version, model_revision, execution_id FK, revision, lifecycle=staging/committed |
| memory_jobs | id PK, agent_id FK, expected_head_revision, generation, source_snapshot_hash, model_prompt_revision, range_json, target_tokens, max_depth, max_steps, progress, status; 元経験を削除しない |
| memory_steps | id PK, job_id FK, step_no, generation, source_ranges_json（source ID/UTF-8 byte半開区間/hash）, input_hash, parent_step_ids, accepted_execution_id FK nullable, output_summary_id FK nullable, status; UQ(job_id,step_no) |
| budget_accounts | id PK, scope(app/world/agent), owner_id, unit, refill_mode, base_capacity, revision |
| budget_periods | id PK, account_id FK, starts_at, ends_at nullable, grant, consumed, held, UQ(account_id,starts_at) |
| executions | id PK, operation_id UQ, agent_id FK nullable, turn_id FK nullable, purpose, transport_status, result_status, usage_status, send_intent_at, provider_request_id, profile_revision, price_revision, prompt_version, prompt_hash, replaces_execution_id FK nullable, job_step_generation nullable |
| reservations | (execution_id,account_id) PK/FK, period_id FK, reserved_amount, held_remaining, accounted_total, state=Held/Unknown/Settled/Released, settlement_revision |
| usage_entries | id PK, execution_id FK, account_id FK nullable, revision, kind=Evidence/Settlement/Correction/CarryDebt, input_tokens/output_tokens nullable, money nullable, amount_delta, target_period_id FK nullable, certainty, evidence_key, recorded_at; evidence/口座ごと一意 |
| price_revisions | id PK, provider/model, currency, input/output/cached/reasoning rates, source, observed_at |
| import_receipts | archive_id PK, digest, source_installation, imported_at, id_map_json |
| runtime_checkpoint | singleton PK, lifecycle, active_turn_id FK nullable, generation, last_sequence, guards_json（AccountingReviewRequired等） |

名前・本文の履歴再現は setting revision または event 内の表示名スナップショットを参照し、現在値で過去を上書きしない。private payload と公開 payload は別型で読み出す。experience の公開範囲・所属検証は transaction 内の application 制約と回帰テストで保証する。

秘密登録のcommandIdは状態・結果だけを保持し、キー本文やキーのhashをpending/冪等記録に保存しない。URL設定revisionにもcredential参照以外の認証材料を含めない。memory_headsはagent作成時summary_id=nullで作り、最初のsummary確定後に参照するため循環FKの挿入順を解決できる。

部分一意 index: 世界ごと未完了 turn は1件、turn ごと `UtterancePublished` は1件、agent ごと終了していない membership は1件。その他 index は events(place_id,sequence)、experiences(agent_id,experienced_turn_no)、executions(transport_status)、usage_entries(execution_id,revision)。FK は常時 ON、履歴 FK は RESTRICT、記憶削除は専用 transaction のみ。

## Transaction 境界

SQLite は WAL + synchronous=FULL を候補とし、1 writer と短い `BEGIN IMMEDIATE` を使う。SQLite は同時 writer が一つのため、予約を読取→別 transaction で更新しない。[公式 transaction 仕様](https://www.sqlite.org/lang_transaction.html)（2026-11-28）。

1. 境界適用: pending command、revision、入退出/テーマの公開 event、在席者 experience、turn snapshot を同一 commit。入退出は退出者を外し加入者を加えた境界参加集合に配る。加入者へ過去イベントは与えない。
2. 予約: agent の選択単位、world 日次/月次、app 日次/月次を一度に検証し、transport_status=NotSentのexecution、全 reservation、BudgetReserved を commit。上限一つでも不足なら全部 rollback。並列上限は app/world/connection の最小を適用。
3. 送信前: execution.transport_statusをSendIntentRecordedにdurable commit してから HTTP 送信。この直後のcrashは送信有無不明としてtransport=Interrupted、未確定口座=Unknownと扱う。ネットワークとの exactly-once は保証せず、安全側に倒す。
4. 精算: 証拠revisionと当該reservationsのsettlement_revisionを比較更新し、usage entry・口座projection・hold解放を同一commit。確定可能な口座だけ精算し、他口座のUnknownを維持。transport/result/usageの更新を精算完了と同一視しない。
5. 要約: LLM成功後、memory_heads.revision 一致時だけ summary と参照範囲を同時更新。料金は生成結果の採否とは独立に精算。競合した結果の料金も消さない。
6. 公開: 完成発話または正常な SilenceRecorded、本人結果、在席者 experience、turn 終了、checkpoint を一つで commit。その後 UI 通知。生成失敗なら outcome=failed、公開沈黙に偽装しない。境界で既に公開したテーマは失敗でも保持する。

## 会計期間・補充

業務規則の正本は [BUDGET_ACCOUNTING](../simulation/BUDGET_ACCOUNTING.md)。Storeはそこに定義した期間・横断hold・補充・訂正の計画を原子的に適用する。

## 復旧・削除・migration

起動時にアプリ単一起動と保存先単位 OS lock を取得し、schema と integrity を確認。送信意図未記録のNotSentは予約解放、送信意図あり非終端はInterruptedとし未確定口座だけUnknown、未完了 turn は Interrupted で閉じる。確定済み event は再配布せず、次の明示再開で新 turn。記憶 job は確定 head を保持し、同じexecutionの未知送信は自動再送せず、承認新IDの復旧は別操作とする。自動実行を再開しない。

削除は境界で退席、agent tombstone 化、SOUL/個別記憶・private 内容を削除する案。公開発話と課金・識別最小情報は保持。未解決推論がある間は削除を拒否。connection も参照/実行中なら削除不可。初期化・インポートでも app の会計と unresolved hold は残す。

migration は forward-only、version/checksum 付き。停止・バックアップ・容量確認→transaction→FK/integrity 検証。未来版は読取りも開始せず拒否。失敗時は元 DB を保ち、安全な復元を提示。WAL のある DB ファイル単純コピーを避け、SQLite backup API または整合 snapshot を使う。保存先変更も停止・排他・検証後に切替。電源断耐性・Linux ファイルシステム差は未検証。

## 将来のデータ共有との境界

portable recordは版付きUUID/論理revision/明示参照を持つ。OS credential_ref・保存先path・DB lock・推論中socketは世界データでない。checkpointの確定turn/イベント位置と「実行中の送信を別端末で再開すること」を区別し、MVPの取込はPausedへ復元する。将来の進行状態共有でも送信済み推論を自動再送しない方針を出発点とする。

sourceInstallationIdとexecution originはZIP重複防止の手掛かりであり、分散排他/改ざん防止/全端末予算合算の証明にはしない。クラウドへの保存/同期は任意の将来機能で、worldデータとAPI/OAuth/storage秘密のライフサイクルを分離する。同期用table/lease/競合解決schemaは未採用（Q27/Q28）。

## 口座別精算と要約attemptの制約

reservationsが既存のexecution/account対応と精算stateの正本。Execution全体のSettled/Unknownは集約表示のみ、永続stateを増やさない。raw usage証拠はaccountなしEvidence行、口座への反映はaccount付きSettlement/Correction行に分ける。`(execution,account,evidence_key,revision,kind)`を一意にし、unknownからの遅延精算/訂正ではaccounted_totalとの差分のみ適用する。hold_remainingは非負でreleaseは残hold以下、消費targetは非負、価格失敗でtoken/回数精算をrollbackしない。過去期間のhold/超過振替はBUDGET_ACCOUNTINGに従う。

memory_stepsは分割/再開に必要な最小の段階表。本文fragmentを重複保存せず原source+offset/hash参照、成功した中間本文はmemory_summariesをstagingとして参照する。新attempt受理はstep generation更新+新execution/全予算予約+RecoveryAuthorizedを同transaction。遅延旧結果は料金だけ記録、採用するexecutionはCASで一つ。全coverage成功時にhead+範囲+job状態を一括更新する。

## 保留コマンドと対象revision（M-02）

revisionの正本は対象key（world.rules/place.members/agent.<id>.soul/agent.<id>.llm/agent.<id>.budget等）ごとのapplied/accepted revision。UI全体のsnapshotRevisionは通知再取得用で、無関係な編集の競合判定に使わない。

受理はexpectedTargetRevisionと現在のacceptedRevisionを比較し、pending previewへ適用した新acceptedRevisionとaccept_sequenceをdurable保存。適用時は対応する直前applied revision/依存を検証する。UIは現在の有効値、pending投影値、両revisionを返す。同じ対象へ続ける編集は最新pending revisionから作り、古い値ならConflict。テーマはappend commandのため設定revision競合なし、commandIdだけで重複排除する。

FIFOで境界適用、関連targetの先行pendingに依存する。複数target操作（連動全体予算等）はexpected mapをまとめて検証し一括適用。個別commandの失敗はそのcommand全体rollbackでRejected、同targetの後続はDependencyFailedで保留/再編集を促し、無関係なcommandは続行。適用時には所属/削除/モデル等の制約を再検証する。最終statusとapplied revisions/eventを同commit、DB破損等は世界Error。

commandId再送は保存結果/statusを返し、異なるpayloadなら拒否。秘密本文/hashは保存せずsecret登録には再表示なしの別冪等結果だけ残す。クラッシュ後はAppliedを再適用せず、受理済みpendingとaccepted projectionを再構成、Pausedで一覧を提示して管理安全境界で適用する。推論再開は明示操作が必要。rejected以後の対象だけ再baseし、全世界を巻き戻さない。

同targetの先行失敗時は後続のaccepted履歴を消さずDependencyFailedで終端化し、pending previewを最後の有効applied値へ戻す。次の修正commandは最新accepted revisionと現在applied revisionを明示し、失敗chainを継承しない新しいbaseとして受理する。revision番号は再使用しない。これにより失敗commandがtargetを永久に塞がない。

口座精算中の証拠行はpayload allowlistのみで認証材料を含めない。SQLのNULL一意性に頼らず、accountなしEvidenceの一意keyとaccount付きSettlement/Correctionの一意keyを分けて保証する。

## 第2回レビューの永続化補足

runtime_checkpointへrun_intent、publication_pendingへ管理適用済み公開待ちを保存する（実turn IDなし）。保留FIFOの適用と対象applied revisionを同commit、復旧時run_intent=false。実turn開始時に公開待ちの移送/経験化を一回だけcommitする。

execution_guards(id,scope_type,scope_id,blocker_refs,revision,status)を最小永続表とし、lifecycleやworld置換から独立に保全。plan/予約/送信意図の各業務transactionはguard revisionを照合し、送信直前もnative driverが検査する。解除は照合済み根拠と必要条件を満たすCASだけ。stop/start/restartやworld削除でapp guardを削除しない。

usage_entriesへdebt_id、allocation_period_id、evidence_revisionを加え、DebtIssued/Assigned/Absorbed/Reversed/Refundedを追記。origin請求/吸収/未吸収/refundを分離したprojectionを再構成可能にする。詳細計算はBUDGET_ACCOUNTINGが正本。

## v0.6 の移行候補（実行可能migrationは追加しない）

app singleton: default profile/parameter/revisionとnew-agent budget template/revision。agent: llm binding mode/custom profile/parameter、template由来revisionは監査metadataのみ。旧model_profile_idをCustomへ写し、nullは未設定draft。既存B/口座/period/実績/holdは触らない。turn/executionに実効binding/default/profile/price/parameter revisionの不変参照を追加。

connection/model observation: 接続/adapter/model/output/認証条件の非秘密revision、日時/用途、usage/costの取得状態/根拠、方式判定のreason。credential値/キーhashは保存禁止。既存model contract/evidenceと重複する属性は参照を使い二重正本なし。採用時の物理table/番号はP3/P4 merge後に確定する。

初期記憶候補: activity_startedの単調lock、seedのsource/revision、既存memory headへの参照。状態候補: bounded text/revisionとturn CAS。移行はbackup→旧schema検証→単一transaction→不変条件/再読込→Paused。未知版/失敗は旧DBを保持して拒否、推論/付与を移行で開始しない。

DEV traceは別ファイルで、通常DB schemaへdebug専用cacheを増やさない。traceと業務transactionは独立。通常版の非公開化は既存記憶/判断行の削除や再計算を要求しない。

## Phase 4 の追加migration

既存1〜29を変更せず、30: memory_heads/jobs/job_turns/immutable sources、31: steps/attempts/staging coverage/command receipts、32: immutable received candidates、33: durable frontierと段階別output bound、34: model-bound measurement intents/cache、35: job generation/immutable finite recovery receiptsを追加した。適用済み1〜35は変更しない。head/CASと範囲採用はtransaction内で更新し、候補本文は出力検証前にdurable保存する。実行結果採否と口座別精算を分離し、元経験・旧staging・Unknownを保持する。[Phase 4](../verification/phase-4/RUN_RESULTS.md)。


## 2026-11-30: schema36 活動・金銭分離

migration0036はmoney_policies、uncapped_consents、idempotent receipts、fee_facts、money_policy_catchups、connection_method_evidenceを追加。既存global設定はProtected、過去料金は既存凍結証跡から移し新単価で再算出しない。旧口座/定義/記憶を変更しない。fee amountはnullable nanoUSD整数、根拠は固定分類、履歴はexecution/revision単位。catchupは原実行へ金銭制約を追加し既存settle/debt処理を使う。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## R23の努力目標と通知

新規schemaは追加しない。新しい工程では既存memory_steps.input_tokensへ生成前の対象量を凍結し、50%目標をimmutable要求本文へ含める。Prepared/送信済み要求は当初の目標を保持し、旧NULL記録へ目標を推測追記しない。結果採用時の元/後の計測・hash・key・coverage・head CASは維持する。

正常版のMemoryNoticeへ固定reasonのみ投影する。現在job/generationのattemptに対応するresultFailure/HTTP分類だけを読む。旧記録のInvalidと出力量だけからTruncatedを作らない。新規DB/ログ/IPCへ本文や鍵を追加しない。


## R24/R26 テーマ通知と装飾画像

テーマ通知はpending_commandsのAccepted Themeとpublication_pendingを読取専用で投影し、新しいschemaや通知用の実イベントを追加しない。公開一覧と同一read transactionで読み、公開時に通知から消す。

AgentDtoのoptional iconDataUrl（未指定はNone）にnativeで画素のみ再符号化したPNG data URLを保存する。既存agents.dataのJSONへ追加しschema36を変更しない。従来の管理command/revision CAS/安全境界を通す。名前・人格・記憶・予算は変更しない。公開AgentViewに画像を投影し、発話eventの既存subject_agent_idをspeakerIdとして公開する。画像をTurnSnapshot/AgentContextへコピーしない。元画像のパス・ファイル名・EXIF等は保存しない。


## AOD候補の状態・event・版（未実装）

agent_public_activities(agent_id/place_id/text/revision/committed_turn_id)の独立した確定状態と、PlaceのPublicActivityChangedを候補とする。初期行なし、Keep/同じ正規化textは差分なし。公開state・event・経験参照・turn結果を1transactionで更新し、既存receiptの不変性/冪等性/元記憶/会計を維持する。

新kindを使うpublication_pending CHECK変更や新tableのmigration番号は、採用・実装直前の最新schemaで採番する。既存schema36を今回変更したとは扱わない。旧3key本文/旧terminal_resultを新しい形式で書換えず、新要求の契約をbindingへ凍結する。詳細は[設計](AMBIENT_OBSERVATION_DESIGN.md)とAOD-Q03〜05。現行のiconDataUrlは既実装の別情報で、私的内面STATEへ行動を混ぜない。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。


## R28: 確認時刻と変更項目別の再確認

料金・能力の資料期限による失効は[ADR0017](../adr/0017-fact-scoped-model-confirmation.md)で置換する。確認時刻をnativeで記録し、旧期限は互換読込だけ。変更factsに応じた能力/料金の確認と固定codeによる具体的修正案内を追加し、旧spec/receiptを保持する。予算時計/短い承認TTL/Unknown/会計ガードは変更しない。[検証](../verification/model-confirmation/RUN_RESULTS.md)。


## migration0039: WORLD/SOUL本文固定

[契約](IMMUTABLE_DEFINITIONS.md)。worlds/agentsのJSON markdownは登録後不変。同一IDのUPDATE/INSERT(REPLACE含む)と初回accepted previewとの差替えをtriggerで拒否。共通保存/queueでもdomain規則を適用する。設定revisionはメタ情報更新用として継続し、固定本文のversionと混同しない。既存本文・経験・記憶・行動・会計のデータ変換はしない。

## 登録済み本文の訂正（IMP-049）

0036はWORLD・SOUL本文のUPDATE/INSERTを拒否する4 triggerを撤去する。0037は住人リソースのagent_id・world_idの保護を維持し、新たに明示承認された持続力評価の開始時だけ、当該評価に用いるSOULのdigest・空判定を更新できるようにする。本文訂正自体は住人リソースを更新しない。訂正専用のテーブルやカラムは追加しない。

## 廃止した公開履歴しおりの互換保全

#341 では、SQLite の `observation_bookmarks(event_sequence, place_id)` と索引を元の DB に保持する。公開済み移行 `resources_0073.sql` とスキーマ登録順を保つ。起動時は記録済みの版と SQL 全文を照合する。0072 以前の DB と新規 DB では既存移行により空の互換テーブルを作る。

しおりはイベントと場への参照で、本文は引き続き公開イベントにある。アプリの専用読取り・書込みは廃止した。起動、場の切替、通常閲覧、ワールドセットの書き出しで旧参照を保全する。ワールドセットにはしおりを含めない。既存の世界削除で親イベントまたは場が削除されたときは、その参照に従来どおり外部キーの CASCADE が働く。[#341 の互換検証](../verification/issue-341/RUN_RESULTS.md)


## #352 住人の所属と生存期間

schema 79 は旧 migration を保持して追記する。住人IDが定義・元気・評価・記憶の所有キーとなる。`agents.world_id` は現所属でNULLを許容し、`resource_residents` の現所属を同じトランザクションで合わせる。場配置 `resident_placements` と在席 `memberships.present` は別記録。新規登録・最初の場の作成による自動配置を廃止し、ストア全体の住人一覧は観察先を参照しない。

Native の管理操作で現役の住人・世界・場と各版を照合する。SQLite は異世界の場への配置、未配置で在席する更新、在席のままの配置解除、削除済み世界への再所属を拒否する。移行は旧所有者・配置・在席の矛盾を検査し、外部キー整合性を確かめて確定する。

本人の経験・H1・初期記憶は本人IDと当時の出典のまま保持する。移動前の本人位置を残し、移動後の経験は本人の高水位から追記する。削除された場を公開履歴から外す際は場の公開位置を除去し、本人経験と実行監査が参照する内部のターン・イベント・元世界/場IDを保持する。確定済みの受入票・通信・実績・精算・利用承認の帰属は変更しない。[削除契約](WORLD_DELETION.md)

## #376 世界非所属の接続確認

schema 82 は、明示的な API 形式確認・モデル応答確認の記録を世界に所属させないよう、`resource_executions`・`resource_probe_reviews`・`resource_probe_scope_reviews`・`resource_metadata_context` の `world_id` を `ConnectionTest` に限って NULL 許容にする。`scope='World'` の実行行は引き続き `world_id` と `period_id` が必須で、`ConnectionTest` の実行行は `period_id` を持たない。既存行、不変トリガー、`resource_usage_world_time`・`resource_executions_world_period` 索引は再構築後も保持する。世界別の利用量照会には含めず、世界を指定しない履歴・CSV・未確定明細の照会は `world_id IS NULL` の記録だけを返す。[#376 の世界非依存対応](../verification/issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md)

## #380 所属・配置の一括変更と配置による参加

schema 83 は、既存の配置済み・未参加（旧招待待ち）の住人を配置済み＝参加へ整合するデータ移行である。配置（`resident_placements`）があり、退職・削除・保留中の管理操作がない `memberships.present=0` の行を `present=1` にし、membership の版と管理対象の表示を更新する。配置・住人ID・記憶・履歴は保持し、観察の開始・再開・評価・外部送信は行わない。Native は別世界の場への配置を、世界中の所属と場への配置を1トランザクションで確定し、配置時に参加状態と AgentJoined、退出時に AgentLeft を記録する。[所属・配置の検証記録](../verification/issue-380/RUN_RESULTS.md)

## #356 住人単体の削除

schema 81 は、明示削除した本人を `resident_deletions` の不変記録と、ID・版だけを保存した `agents` に残す。住人管理と単体ファイルの受入照会は削除記録を参照する。発話と自然回復の元気監査は住人IDを、評価試行・お手入れの旧記録は `resident_resource_identities` の参照キーを保持し、現在の元気と評価行を除去できるようにする。対象住人の本文を取り除く際は、記憶整理の実行・復旧台帳に必要なジョブとステップのIDを保持する。作成済みの外部キー、監査行と既存の削除制約は追加移行中に照合する。schema 80 の #353 の世界・場削除制約は維持する。[削除契約](RESIDENT_DELETION.md)
