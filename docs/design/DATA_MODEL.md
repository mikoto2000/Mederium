# 基本設計: データと原子性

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
| app_settings | singleton PK CHECK=1, revision, timezone, ui_json |
| worlds / places | id PK, world_id FK（places）, singleton_slot UQ CHECK=1, name, markdown, active_revision |
| agents | id PK, world_id FK, name, description, soul, connection_id FK, model_revision, deleted_at |
| connections | id PK, provider, normalized_url, auth_mode, credential_ref（秘密でない参照）, revision, timeout_ms, concurrency |
| model_profiles | id PK, connection_id FK, model_id, capabilities_json, context_limit, output_limit, tokenizer_policy, verified_at |
| setting_revisions | id PK, owner_type/id, revision, validated_json, UQ(owner_type,id,revision) |
| pending_commands | command_id PK, payload_hash, expected_revision, target, validated_payload, status, applied_turn_id（秘密登録は対象外） |
| memberships | id PK, agent_id FK, place_id FK, joined_sequence, left_sequence; 現在所属は agent ごと1件 |
| turns | id PK, world_id FK, place_id FK, turn_no, status, outcome, snapshot_revision, public_cutoff, started_at, completed_at; UQ(world_id,turn_no) |
| turn_agents | (turn_id,agent_id) PK/FK, membership_id FK, revision, participation_energy, selected, desire, wants, weight_energy, weight, result, reason |
| events | id PK, world_id/place_id/turn_id FK（適用時）, sequence UQ, type, visibility, subject_agent_id FK, payload_version, payload_json, recorded_at |
| experiences | (agent_id,event_id) PK/FK, experienced_turn_no, kind; 公開は在席証拠、private は本人一致 |
| memory_heads | agent_id PK/FK, revision, summary_id FK nullable, compacted_through; 比較更新 |
| memory_summaries | id PK, agent_id FK, previous_id FK, text, input_range_json, prompt_version, model_revision, execution_id FK, revision |
| memory_jobs | id PK, agent_id FK, expected_head_revision, range_json, staging_summary, progress, status; 元経験を削除しない |
| budget_accounts | id PK, scope(app/world/agent), owner_id, unit, refill_mode, allowance, revision |
| budget_periods | id PK, account_id FK, starts_at, ends_at nullable, grant, consumed, held, UQ(account_id,starts_at) |
| executions | id PK, operation_id UQ, agent_id FK nullable, turn_id FK nullable, purpose, state, sent_at, provider_request_id, profile_revision, price_revision, prompt_version, prompt_hash, result_status |
| reservations | (execution_id,account_id) PK/FK, period_id FK, amount, state |
| usage_entries | id PK, execution_id FK, revision, kind, input_tokens/output_tokens nullable, money nullable, certainty, evidence_ref, recorded_at; UQ(execution_id,revision) |
| price_revisions | id PK, provider/model, currency, input/output/cached/reasoning rates, source, observed_at |
| import_receipts | archive_id PK, digest, source_installation, imported_at, id_map_json |
| runtime_checkpoint | singleton PK, lifecycle, active_turn_id FK nullable, generation, last_sequence |

名前・本文の履歴再現は setting revision または event 内の表示名スナップショットを参照し、現在値で過去を上書きしない。private payload と公開 payload は別型で読み出す。experience の公開範囲・所属検証は transaction 内の application 制約と回帰テストで保証する。

秘密登録のcommandIdは状態・結果だけを保持し、キー本文やキーのhashをpending/冪等記録に保存しない。URL設定revisionにもcredential参照以外の認証材料を含めない。memory_headsはagent作成時summary_id=nullで作り、最初のsummary確定後に参照するため循環FKの挿入順を解決できる。

部分一意 index: 世界ごと未完了 turn は1件、turn ごと `UtterancePublished` は1件、agent ごと終了していない membership は1件。その他 index は events(place_id,sequence)、experiences(agent_id,experienced_turn_no)、executions(state)、usage_entries(execution_id,revision)。FK は常時 ON、履歴 FK は RESTRICT、記憶削除は専用 transaction のみ。

## Transaction 境界

SQLite は WAL + synchronous=FULL を候補とし、1 writer と短い `BEGIN IMMEDIATE` を使う。SQLite は同時 writer が一つのため、予約を読取→別 transaction で更新しない。[公式 transaction 仕様](https://www.sqlite.org/lang_transaction.html)（2026-11-28）。

1. 境界適用: pending command、revision、入退出/テーマの公開 event、在席者 experience、turn snapshot を同一 commit。入退出は退出者を外し加入者を加えた境界参加集合に配る。加入者へ過去イベントは与えない。
2. 予約: agent の選択単位、world 日次/月次、app 日次/月次を一度に検証し、execution=Reserved、全 reservation、BudgetReserved を commit。上限一つでも不足なら全部 rollback。並列上限は app/world/connection の最小を適用。
3. 送信前: execution を Sent に durable commit してから HTTP 送信。この直後の crash は未送信でも Unknown と扱う。ネットワークとの exactly-once は保証せず、安全側に倒す。
4. 精算: execution state 比較更新、usage entry、全 account の消費・予約解放を同一 commit。重複応答/精算は同じ operation_id で二重加算しない。不明なら held を維持。
5. 要約: LLM成功後、memory_heads.revision 一致時だけ summary と参照範囲を同時更新。料金は生成結果の採否とは独立に精算。競合した結果の料金も消さない。
6. 公開: 完成発話または正常な SilenceRecorded、本人結果、在席者 experience、turn 終了、checkpoint を一つで commit。その後 UI 通知。生成失敗なら outcome=failed、公開沈黙に偽装しない。境界で既に公開したテーマは失敗でも保持する。

## 会計期間・補充

業務規則の正本は [BUDGET_ACCOUNTING](../simulation/BUDGET_ACCOUNTING.md)。Storeはそこに定義した期間・横断hold・補充・訂正の計画を原子的に適用する。

## 復旧・削除・migration

起動時にアプリ単一起動と保存先単位 OS lock を取得し、schema と integrity を確認。Reserved かつ送信意図未記録は release、Sent は Unknown、未完了 turn は Interrupted で閉じる。確定済み event は再配布せず、次の明示再開で新 turn。記憶 job は確定 head を保持し、未知の送信は再送しない。自動実行を再開しない。

削除は境界で退席、agent tombstone 化、SOUL/個別記憶・private 内容を削除する案。公開発話と課金・識別最小情報は保持。未解決推論がある間は削除を拒否。connection も参照/実行中なら削除不可。初期化・インポートでも app の会計と unresolved hold は残す。

migration は forward-only、version/checksum 付き。停止・バックアップ・容量確認→transaction→FK/integrity 検証。未来版は読取りも開始せず拒否。失敗時は元 DB を保ち、安全な復元を提示。WAL のある DB ファイル単純コピーを避け、SQLite backup API または整合 snapshot を使う。保存先変更も停止・排他・検証後に切替。電源断耐性・Linux ファイルシステム差は未検証。

## 将来のデータ共有との境界

portable recordは版付きUUID/論理revision/明示参照を持つ。OS credential_ref・保存先path・DB lock・推論中socketは世界データでない。checkpointの確定turn/イベント位置と「実行中の送信を別端末で再開すること」を区別し、MVPの取込はPausedへ復元する。将来の進行状態共有でも送信済み推論を自動再送しない方針を出発点とする。

sourceInstallationIdとexecution originはZIP重複防止の手掛かりであり、分散排他/改ざん防止/全端末予算合算の証明にはしない。クラウドへの保存/同期は任意の将来機能で、worldデータとAPI/OAuth/storage秘密のライフサイクルを分離する。同期用table/lease/競合解決schemaは未採用（Q27/Q28）。
