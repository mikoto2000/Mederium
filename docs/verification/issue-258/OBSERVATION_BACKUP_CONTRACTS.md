# Issue #258 観測バックアップ 公開関数と契約（配線接続用）

2026-12-29、ブランチ `codex/issue-258-observation-backup`。捕捉・形式検証・受入の公開関数と、配線が依存する呼び出し契約だけを関数単位で確認した。ファイル版は確認時点の SHA-256 先頭 16 桁。

## 形式検証（`src/observation_backup.rs`、版 `929bc340d1e2fb5e`）

- 定数: `BACKUP_EXTENSION=".mederium-observation-backup.zip"`、`FORMAT="mederium-observation-backup"`、`FORMAT_VERSION=1`、`SCOPE="committed-observation"`、`MAX_BACKUP_BYTES=96MiB`、`MAX_RECORDS=1_000_000`（22-42 行）。
- `manifest_for(package_id, source, committed_at, &[(BackupKind, path, body)]) -> Result<BackupManifest, Error>`（92 行）。
- `build_backup(&BackupManifest, &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, Error>`（127 行）。Stored 圧縮のみ、空または上限超は `InvalidInput`。
- `read_backup(&[u8]) -> Result<(BackupManifest, BTreeMap<String, Vec<u8>>), Error>`（177 行）。空・上限超、ディレクトリ、シンボリックリンク、Stored 以外、大小文字を無視した重複名、未宣言項目、宣言なき項目、`manifest.json` 欠落を `InvalidInput`。
- `format_hint(&[u8]) -> Option<&'static str>`（258 行）。EOCD 署名があり、`manifest.json` が Stored・非暗号・512 KiB 以下で読めるときだけ種別を判定する。v1 として読める形なら `None`、`mederium-world-set` は `Some("ObservationBackupWorldSetFile")`、`mederium-resident` は `Some("ObservationBackupResidentFile")`、その他は `Some("UnsupportedObservationBackup")`。ZIP 破損や manifest 不在も `None` なので、呼び出し側はドメインエラーへ落とす。
- `validate_manifest`（300 行）: files は 1..=4096、正準小文字パス、`manifest.json` の shadow 禁止、sha256 は 64 桁小文字 hex、records/bytes の合計上限。

## 捕捉（`src/generation2/observation_backup_capture.rs`、版 `eafec23b72f4db76`）

- `Generation2Store::capture_observation_backup(&self, scope: &Scope, package_id: Uuid, committed_at: &str) -> Result<Capture, Error>`（1154 行）。単一の読取トランザクションで `check_boundary_in` を検証し、`resource_store_identity`（singleton=1）を `source` に、`manifest_for` と `build_backup` でコンテナを作る。元の停止・選択・在席は変更しない。
- `Capture { manifest, bytes, digest, revisions, preview }`。`preview` は `package_id`/`committed_at`/`world_name`/`place_names`/`resident_names`/`period_count` のみ。
- `digest`（470 行）は各ファイルの `path`+0+`body`+0 を捕捉順に SHA-256。形式検証の `fingerprint`（manifest の正準 JSON）とは別物。
- `add`（441 行）はレコードが空のファイルを書かない。

## 受入（`src/generation2/observation_backup_accept.rs`、版 `a6d29fe1577e2300`）

- `Generation2Store::accept_observation_backup(&self, manifest, payloads, operation: Uuid, scope: Option<&Scope>, name: Option<&str>, new_id: impl FnMut() -> Uuid + Send) -> Result<Receipt, Error>`（1634 行）。
  - 先頭の `verify_manifest_payloads`（1540 行）は既知 14 論理ファイルの固定 `BACKUP_FILES` 一覧だけを許し、bytes・sha256・records を再照合する。世界レコードはちょうど 1 件、場は 1 件以上を要求する。
  - `BEGIN IMMEDIATE` の単一トランザクション（1683 行）。失敗はトランザクション破棄で巻き戻る。
  - 既受入の再送・再取込は停止境界とスコープの検査より前に判定する（1691-1695 行）。受入済みの再送は `scope=None` でも既存 receipt を返す（通しテスト 2885 行付近）。
  - `Receipt { package_id, world_id, selected_place_id, world_name, deleted }`（31 行）。`deleted` は receipt 参照先の世界レコードが消えた場合 `true`（`receipt()` の LEFT JOIN）。
- 冪等: 同一 operation は package_id・source・fingerprint が一致で既存 receipt、相違は `Conflict`。別 operation でも同一 package_id は source・fingerprint 一致で既存 receipt（初回受入は package_id で一意）。
- 停止境界 `world_set_storage::check_boundary`（版 `122a435161bb0120`、333 行）: `checkpoint`（singleton=1）が `lifecycle='Stopped'` かつ `run_intent=0`、`simulation_turns` に `outcome IS NULL` なし、`pending_commands` に `status='Accepted'` なし。スコープは選択中 world/place の id と revision の完全一致、選択中世界が無いときは `scope=None` のみ許可。不一致は `Conflict`、停止違反は `GateClosed`。
- 外部向け補助（同ファイル）: `preview_contents(&payloads) -> Result<BackupContents, Error>`（1584 行、名前と期間数だけ返す）、`observation_backup_operation_receipt(operation)`（89 行）、`observation_backup_same_world_name(name)`（100 行、退役世界を除く）、`observation_backup_acceptance_boundary(scope)`（116 行、読取専用）、`observation_backup_prior_acceptance(operation, manifest)`（66 行）。

## 空データの期待値（根拠付き）

- 捕捉側 `Files::add`（`observation_backup_capture.rs` 441-467 行）は `records.is_empty()` なら何も書かず、manifest にも項目を載せない。よって「0 件のファイル」はアーカイブ内に存在しない。
- 受入側 `decode_backup_file`（`observation_backup_accept.rs` 1612 行）は payloads に無い論理パスを空の Vec として返す。空データはここで吸収される。
- `verify_manifest_payloads`（1540 行）は manifest.files と payloads の件数一致、`BACKUP_FILES`（1522 行、14 種）に載る path/kind だけを許可。件数 0 のファイルを manifest に混ぜることはできない。
- 世界レコードはちょうど 1 件（それ以外は `InvalidInput`）、場は 1 件以上を必須。住人 0 件、ターン 0 件は拒否条件に含まれない（`accept_observation_backup` 内の decode 後チェック）。
- 記憶が空: 捕捉側 head は `head_present=false` で書かれ、受入側 `restore_resident_memory_in` は `memory_heads` 行を作らない。`resident_memory_cursors.high_water=0`、`observation_backup_remembered_memory.memory_snapshot` は `canonical=""`・`recent=[]`。テスト `restore_resident_memory_accepts_absent_head_without_memory_head_row`（`observation_backup_accept/tests.rs` 2027 行、版 `80d7a72b5196beaa`）が `active_memory` の summary 空・retained_turns 0・experiences 空を確認。
- 空の記憶の後、新ローカル経験はカーソル 0 から加算される（同テスト 2062 行）。
- 参考会計が空: `restore_reference_accounting_in`（853 行）は `settings` が空で periods・settlements も空なら `Ok(())`。一方 settings が空で periods または settlements があると `Conflict`。settings が 2 件以上も `Conflict`。

## 復元先の期待値（根拠付き）

- 受入は常に「新しい世界」を作る。`restore_definitions_in`（1107 行）は `INSERT INTO worlds(id,revision,singleton,data) VALUES(?,1,NULL,?)` で `singleton=NULL`（選択中世界にならない）。復元直後の `accept_observation_backup` は同じトランザクション内でその新世界 ID を外部キー先として `observation_backup_receipts` を挿入する。
- 元の選択中世界と `world_selected_places` は書き換えない。テスト `accept_observation_backup_restores_captured_world_and_replays_receipt`（2620 行）が、新世界の `singleton` が None、元世界は `singleton=1`、元の `world_selected_places.place_id` が不変であることを確認。
- 世界名は `name` 引数があればそれ、無ければ捕捉した名前。`catalog::normalize_world` で検証し、revision=1 で保存。
- 新規ローカル ID は `world_set_storage::fresh_id`（`world_set_storage.rs` 373 行）。既存の `worlds`・`places`・`agents`・`retired_world_entities` と受入内の確保済み ID に衝突せず、元の全 ID（世界・場・住人・退役話者）とも一致しない。最大 8 回試行で失敗は `Conflict`。
- 場はすべて新規作成し、`world_selected_places.place_id` を元の `selected_place_id` に対応する新 place に更新する（1197 行）。対応が取れない・更新行数が 1 でない場合は `InvariantViolation`。
- 住人は `agents` と `management::register_agent` で作成する。退役話者は agents にも `retired_world_entities` にも作成せず、ID 対応だけメモリに持つ（通しテストで agents 件数が 1 件であることを確認）。
- 受入先の停止境界は `world_set_storage::check_boundary` を共有する。`checkpoint`（singleton=1）が `lifecycle='Stopped'` かつ `run_intent=0`、未確定ターンなし、`status='Accepted'` な pending_commands なし。`scope` 指定時は選択中 world/place の id と revision の完全一致、選択中世界が無いときは `scope=None` のみ通る。停止違反は `GateClosed`、スコープ不一致は `Conflict`（`world_set_storage.rs` 333-365 行）。
- 既受入の再送・再取込は停止境界とスコープの判定より前に行い、`scope=None` でも既存 receipt を返す（`observation_backup_accept.rs` 1688-1696 行、通しテストの再送では `scope=None` を渡している）。

## 復元後の状態の期待値（根拠付き）

- 場 checkpoint: `restore_place_states_in`（308 行）は `observation_runtime_details` に `run_generation`、`stop_reason=NULL`、`recovery_turn_id=NULL` を挿入し、`place_checkpoints` の `lifecycle` を `opened_once` なら `Paused`、そうでなければ `Stopped` に設定、`run_intent=0`。
- 場状態は全場について `last_turn_position` が復元済み `observation_turn_positions` の最大位置と一致し、`last_turn_id` が最大位置のターンに対応することを要求。不一致は `Conflict`。`places` に無い場や `Stopped/Paused` 以外の lifecycle、`run_intent=true` も `Conflict`。
- ターン: 元の `number` 昇順に新しいローカル `number`（全場一意）を割り当て、場内 `position` は連番であることを検証。`snapshot` は `{"worldId":<新世界>,"placeId":<新場>}` だけ、`participant_ids` は旧→新 ID へ置換、`terminal_result` には既知の outcome と（あれば）reason だけを保存し、`proposalHash` は作らない（通しテストで全ターンの snapshot が新世界・新選択場 ID であることを確認）。
- 公開イベント・公開待ちは新しい場・世界・住人へ対応付けられ、`management_receipt_scopes` の world/place も新世界のものになる。通しテストは `publication_places` が新選択場に紐づくことを確認。
- 参考会計は `observation_backup_reference_settings` / `_periods` / `_settlements` へ保存し、現行予算の `world_token_settings` と `world_token_periods` は新世界で 0 件のまま（通しテストの `(current_settings, current_periods) == (0, 0)`）。
- 受入単位は単一トランザクション。同一 operation の再送と別 operation の同一 package 再取込は既存 receipt を返し、世界も receipt も増やさない（世界 2 件・receipt 1 件を確認）。同じ package ID で内容が違えば `Conflict` で、receipt も世界も増えない。

## 未確認として残す点

- 住人 0 件・ターン 0 件の最小世界を capture から accept まで通す既存テストは確認できていない。空のファイルを書かない `add` と `decode_backup_file` の組み合わせから成立すると推定できるが、通しの実行根拠はない。
- 捕捉側の停止境界検査 `check_boundary_in`（観測側の `Scope`・run_generation・会計未確定）の詳細は今回は読み直しておらず、前記の要約に依拠している。
- Native・IPC 経由での空データと容量境界の挙動は Native 入口の既存 2 件の範囲外。


## world-set Native ファイル処理との突き合わせ（配線契約）

2026-12-29、ブランチ `codex/issue-258-observation-backup`（HEAD `35650bb`）。既存の world-set 配線と観察バックアップ配線を関数単位で並べ、契約の一致と差分を確認した。版は確認時点の SHA-256 先頭 16 桁。

### 対象ファイル

| 役割 | world-set | 観察バックアップ |
| --- | --- | --- |
| 形式判別 | `src/world_set.rs` `format_hint` 547 行（版 `245d568e200a1a35`） | `src/observation_backup.rs` `format_hint` 258 行（版 `929bc340d1e2fb5e`） |
| Native 入口 | `src/world_set/native.rs`（版 `f81cc2d9e20cfd0a`） | `src/observation_backup/native.rs`（版 `eb1b4a3ec8b6a310`） |
| ドライバ操作 | `src/resource_driver/operations/world_set.rs`（版 `089dde1b22005e7e`） | `src/resource_driver/operations/observation_backup.rs`（版 `b624007e96233df1`） |
| Tauri アダプタ | `src/application/world_set_files.rs`（版 `a7cebb927712348d`） | `src/application/observation_backup_files.rs`（版 `c461e5328f781493`） |
| ファイル選択 | `src/resident_portability/dialogs.rs`（版 `f8319c1abd7d5b78`） | 同左 |
| ファイル公開 | `src/resident_portability/files.rs`（版 `d585989b94598f24`） | 同左 |

### 一致している契約

- **単一有効プレビューと5分期限**: `remember`（観察 79 行 / world-set 129 行）が `world_set_now() + PREVIEW_TTL_MS` を1枠へ入れ、`tokio::spawn` の sleep で同じ id のときだけ `clear` する。`pending`（106 / 156 行）は id 一致のときだけ取り出し、期限切れは `FileError::Expired`、文脈不一致は `GateClosed`。`cancel`（119 / 169 行）は同じ `clear` を使う。
- **選択パスの再読込なし**: `preview_import`（観察 221 行 / world-set 244 行）で読み込んだ manifest と payload（world-set は `CheckedPackage`）を保持したまま `remember` し、`accept` は `pending` の内容だけを使う。同じ関数へ `select` コールバックを渡す形も同じ。
- **新規プレビュー前の破棄**: `preview_import` の冒頭で `check_world_set_context` の後に `*self.previews.lock().await = None` とし、前のプレビューを失効させる。
- **出力は既存ファイルを上書きしない**: `export`（観察 176 行 / world-set 202 行）は `spawn_blocking` 内で `files::publish_checked(Some(&path), &bytes, || …)` を呼び、閉包で再び期限（`world_set_now() >= expires`）と `check_world_set_context` を確認する。
- **受入後の再送**: `accept`（観察 283 行 / world-set 291 行）は pending が無いとき `observation_backup_operation_receipt(id)` / `world_set_operation_receipt(id)` を見て既存 receipt を返し、無ければ `FileError::Expired`。
- **形式判別の返し方**: 両方とも、自形式なら `None`、他形式は案内コードを `Some` で返し、`native` 側の `preview_import` が `format_hint(...).map_or(FileError::Domain(error), FileError::Format)` で振り分ける。観察の案内コードは `ObservationBackupWorldSetFile` / `ObservationBackupResidentFile` / `UnsupportedObservationBackup`（`observation_backup.rs` 283-291 行）、world-set は `WorldSetResidentFile` / `UnsupportedWorldSet`（`world_set.rs` 589-591 行）。
- **ファイル選択**: `dialogs.rs` の `Selection`（11-16 行）に `OpenObservationBackup` / `SaveObservationBackup` を追加し、`save` 判定（25 行）へ `SaveObservationBackup` を加えた。拡張子は `.mederium-observation-backup.zip`、保存既定名は `observation-backup.mederium-observation-backup.zip` で世界名を含まない（47-56 行）。開く側のフィルタにも他種別 `.zip` を残す（world-set と同じ作法）。
- **IPC と権限**: Tauri コマンドは 5 件で、`available()` が `resident_files_enabled` を見る点、`ExportGuard::acquire()` を export/import/accept に掛け、cancel には掛けない点、`arguments(&request)` の `deny_unknown_fields` 構造体を使う点が world-set と同じ（`observation_backup_files.rs` 31-138 行）。
- **再起動後の再送**: `ObservationBackupFiles::accept` はプロセス内のプレビューが消えていても operation receipt を引くため、`observation_backup_native_tests.rs` の再起動後再送が成立する（`native_flow_saves_captured_observation_and_restores_new_world_once` 末尾）。

### 意図した差分

- **複製なし**: world-set は `additional_copy` を受け `existing` と不一致なら `Conflict`（291-320 行）だが、観察は設計（`OBSERVATION_BACKUP.md`「同一バックアップからさらに複製する操作は初版に含めない」）に合わせて複製引数を持たない。
- **プレビュー項目**: 観察は `committedAt` / `worldName` / `placeNames` / `residentNames` / `periodCount` を返し、本文とパスを含めない（`observation_backup/native.rs` 25-35 行）。world-set は `name` と場・住人の入れ子を返す（`world_set/native.rs` 57-70 行）。
- **ドライバのスコープ**: 観察の捕捉だけが `ObservationScope::parse` で `run_generation` を足した `capture_scope` を組み立て直す（`operations/observation_backup.rs` 38-46 行）。受入系は world-set と同じ `world_set_storage::Scope` を使う。
- **周期チェック**: 観察の `capture_observation_backup` / `inspect_observation_backup` / `accept_observation_backup` は world-set の `capture_world_definitions` と違い `state.run.state() == RunState::Stopped` の追加検査を持たず、共通の `require_stopped`（`operations.rs` 22 行、`Stopped | Paused` を許す）だけを使う。受入先の厳密な停止境界は `world_set_storage::check_boundary`（`lifecycle='Stopped'` 必須）が受け持つ。

### 差分として残す点（未対応・要判断）

- **受入トランザクション内での期限・文脈の再確認がない**: world-set は `store.accept_world_set(package, acceptance, new_id, authorize)` に閉包を渡し、`accept_world_set` が `BEGIN IMMEDIATE` の内部で書込み後に `authorize()` を再実行し、その中で期限（`world_set_now() >= expires`）と `check_context(context, &lease)` を確認してから commit する（`world_set_storage.rs` 322 行付近、`operations/world_set.rs` 56-74 行の渡し方）。一方 `src/resource_driver/operations/observation_backup.rs` の `accept_observation_backup` は `require_stopped`・`check_context`・期限判定をトランザクション開始の前に一度だけ行い、`Generation2Store::accept_observation_backup` には認可用の閉包引数がない（`observation_backup_accept.rs` 1634-1642 行）。観察バックアップの受入は履歴・記憶・会計を伴い world-set より長い処理になり得るため、処理中にプレビュー期限が切れた場合または運転世代が進んだ場合でも、事前確認を通過していれば commit される余地が残る。今回は既存コードの挙動を変えない範囲で差分として記録し、修正は行っていない（判断待ち）。
- **形式ヒントの厳密さ**: world-set の `format_hint` は EOCD の件数・中央ディレクトリ長・オフセット整合と 128 MiB 上限まで検査する（`world_set.rs` 550-561 行）が、観察側は EOCD 署名の存在と `manifest.json` の格納条件（512 KiB・Stored・非暗号）だけを見る（`observation_backup.rs` 259-271 行）。観察側の方が案内コードを返す条件が緩く、`read_backup` の厳密検証は別途通るため危険は小さいが、非対称である点は残る。
- **Issue の残課題（既記録のまま）**: Playwright の E2E 場面（`observation-backups` フィクスチャとシナリオ）、Windows 実機でのダイアログ操作、独立レビューは未実施。

### 既存 world-set の挙動が変わっていないことの根拠

- `world_set.rs`・`world_set/native.rs`・`application/world_set_files.rs` は履歴上 `6929ce6` 以降変更がない（`git log --oneline -- <3 files>` が `6929ce6` / `e14cfc7` / `e66b8bb` のみ）。
- 今回のコミット `09d9e19` が world-set 側へ入れた変更は、`resident_portability/dialogs.rs` への `Selection` 2 件追加と `save` 判定への追加、`application.rs` の初期化箇所・コマンド登録、`application/resident_files.rs` ほかの `ApplicationService` 初期化への `observation_backups` 追加だけ（`git show --stat 09d9e19` と差分で確認）。world-set のコマンド・プレビュー・受入ロジックには触れていない。


## 取消と確定の競合の契約変更（2026-12-30）

独立レビュー指摘（取消と確定の競合）への対応で、`ObservationBackupFiles` のプレビュー状態と取消の契約を次のように変えた。上の確認時点の記述（`cancel` は同じ `clear` を使い成功を返す）は 2026-12-29 時点の記録として残す。

- `observation_backup/native.rs` の `PreviewsState` は `pending: Option<Pending>` と `running: Option<Uuid>` を持つ。`begin` が対象の `pending` を取り出して `running = Some(id)` を記録し、`finish(id)` が解除する。
- `cancel(id)` は `running == Some(id)` の間 `FileError::AlreadyStarted` を返す。開始前は保留枠を消して `Ok(())`、完了後は対象が無いので `Ok(())`。
- `preview_import` は `running.is_some()` の間 `FileError::AlreadyStarted` を返し、新しいプレビューを作らない。
- `application/observation_backup_files.rs` の `cancel_observation_backup_preview` は `cancel` の結果を `public_error` で変換し、`AlreadyStarted` は IPC コード `ObservationBackupPreviewAlreadyStarted` になる。UI は「このプレビューは処理を開始済みのため取り消せません。完了を待ってください。」と表示する。
- `world_set::native::FileError` にも `AlreadyStarted` を追加し、`application/world_set_files.rs` は `WorldSetPreviewAlreadyStarted` に変換する（world-set の取消処理の挙動は従来どおり）。
- 追加テストは `cancel_is_rejected_after_export_starts_and_does_not_prevent_commit` と `cancel_is_rejected_while_accept_holds_the_started_preview`（`observation_backup_native_tests.rs`）。
