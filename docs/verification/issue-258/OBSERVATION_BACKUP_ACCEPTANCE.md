# Issue #258 第2段階 観察状態バックアップ受入・復元の入口確認

2026-12-26 22:02 JST 時点。受入・復元側の入口を限定検索で確認した。受入本体は未実装で、既存の入口は論理コンテナの読取・検証だけ。

## 確認した入口（1件）

- `observation_backup::read_backup`
  - パス: `crates/mederium-desktop/src/observation_backup.rs`
  - 版: `ac5be4f86880ba3241d0b37f85fa90316452b6afce0225a2feb1492ff07da0f7`
  - 行: 149-213（`pub fn read_backup(bytes: &[u8]) -> Result<(BackupManifest, BTreeMap<String, Vec<u8>>), Error>`）
  - 入力検証: 空・96 MiB 超（`MAX_BACKUP_BYTES` 29 行）を拒否。ZIP 項目は 1 以上 4097 以下（`MAX_ENTRIES` 34 行）。ディレクトリ・シンボリックリンク・Stored 以外の圧縮を拒否。正準相対パス（`is_canonical_path` 268 行。小文字英数と `_-.` のみ、`.`/`..`/空要素/先頭・末尾スラッシュを拒否）。大小文字を無視した重複を拒否。`manifest.json` 必須。manifest JSON は `deny_unknown_fields`。
  - manifest 検証（`validate_manifest` 215 行）: format/formatVersion/scope の一致、packageId が UUID、source が 1..1024 文字・committedAt が 1..64 文字で空でないこと、files が 1..=4096、manifest 名の shadow 禁止、パス一意、records が件別・合計とも 1,000,000 以下（`MAX_RECORDS` 31 行）、sha256 が 64 桁の小文字 hex、bytes 合計が 96 MiB 以下。
  - payload 検証: manifest 宣言数と ZIP 実項目数の一致、各ファイルの bytes・sha256・records の一致、未宣言項目なし。
  - 委譲先: なし。`BackupManifest` と `BTreeMap<String, Vec<u8>>` を返すだけ。DB を認識しない。モジュール冒頭 5 行に「確定観察の捕捉・受入・表示は別の責務とし、ここではファイル形式と検証だけを扱う」と明記。

## 参照した既存の捕捉側入口

- `Generation2Store::capture_observation_backup`
  - パス: `crates/mederium-desktop/src/generation2/observation_backup_capture.rs`
  - 版: `eafec23b72f4db7654c64291859ea179c2c52ac974face579752dea29be87e5e`
  - 行: 1154-1214。一つの読取トランザクションで停止境界を検証し、`observation_backup::manifest_for` と `build_backup` へ委譲する。ファイル選択・受入・UI は扱わない。

## 類似の既存受入（受入実装の参照元）

- `Generation2Store::accept_world_set`
  - パス: `crates/mederium-desktop/src/generation2/world_set_storage.rs`、版 `003dcd79813044fac75bd8ee016c6bececfe11225e8dc78aa239b1c61e43dbc7`、194 行から。
  - `BEGIN IMMEDIATE`、operation の receipt 再照合、`check_boundary`、`authorize()`、`first_receipt` による冪等、`fresh_id` 採番、受入 receipt の保存。
- `accept_definition_package` / `accept_remembered_package`
  - パス: `crates/mederium-desktop/src/generation2/resident_transfer.rs`、版 `fbbb6402b280a13a9792791bcd09ee84438f9e13370de6d5a2946b9a3de3aedd`、94 行 / 106 行。
  - 入力検証: operation_id・package_id が非 nil、版が >0、`WorldId` / `PlaceId` の解析。

## 未解決・次の作業

- 観測バックアップの受入関数（例: `accept_observation_backup`）は未実装で、呼出し元も存在しない。
- 受入 receipt と冪等性の保存先が未確定。`world_set_receipts` に倣う新規 schema migration が必要で、次番号は `resources_0071.sql` を想定。
- 受入時の全件照合（帰属・可視性・欠番・H1 容量と本人位置）、参考会計の復元と新予算の分離、再開 gate の確認が未実装。
- Native 入口・Tauri IPC・通常 UI の配線は未着手。
- 独立レビュー、負荷測定、実機確認は未実施。


## ターン履歴ブロックの確認（受入側が維持すべき項目・順序・終端結果）

2026-12-26 23:27 JST 時点。`capture_snapshot_in` のターン取得・変換ブロックだけを対象に確認した。

- 根拠コード: `crates/mederium-desktop/src/generation2/observation_backup_capture.rs`（版 `eafec23b72f4db7654c64291859ea179c2c52ac974face579752dea29be87e5e`）
  - 取得ブロック: 824-850 行。`observation/history-turns.jsonl` へ `TurnRecord` を書く。
  - レコード型: `TurnRecord`（161-169 行、`serde(rename_all = "camelCase", deny_unknown_fields)`）。列は `turnId`, `placeId`, `position`, `number`, `outcome`, `terminalReason: Option<String>`, `participants: Vec<String>`。
  - 抽出条件: `observation_turn_origins o JOIN simulation_turns t ON t.id=o.turn_id JOIN observation_turn_positions p ON p.turn_id=o.turn_id WHERE o.world_id=?1 AND t.outcome IS NOT NULL ORDER BY p.place_id,p.position`。つまり確定済み（`outcome` 非 NULL）のターンのみで、進行中ターンは含まれない（停止境界チェック 351-356 行で別途拒否）。
  - 順序: `(place_id, position)` の昇順。`position` は場ごとの 1 始まり連番（`resources_0061.sql` 版 `f1c227cae2e5c0ad5b989fae0c484b774d3d38da3cde8433cb5dd0e28aaf4041` 33-38 行: `position>0`、`UNIQUE(place_id,position)`、origin 挿入時に `max(position)+1` を自動採番）。設計文書 34-35 行は、受入時に新しいローカル ID を振りつつ場内の確定位置・順序・本人高水位を保つとしている。
  - `outcome`: `resources_0015.sql` 版 `327d785aa38c789725f1ffb8b91e1a032abcbc1e13468e8d6680703e8d9b8500` 61-62 行の CHECK により `spoken` / `silent` / `failed` / `interrupted` のいずれか。
  - `terminal_reason`: `terminal_result` の JSON から `reason` だけを抽出（`terminal_reason` 510-527 行）。`reason` は 1〜128 文字の文字列のとき採用し、欠落・NULL は `None`、それ以外の型・JSON 破損・129 文字超は `Error::Storage`。
  - DB 側の `terminal_result` は、通常確定では `{"proposalHash":…,"outcome":…}`（`turns.rs` 版 `1d1be1a3d3dbc368ac41961984c81f37e390f799e3f21ce5dda74f83d8239b8f` 1089 行）、起動復旧では `{"outcome":"interrupted","reason":"restart"}`（`recovery.rs` 版 `cfd738fdfa6284cee872ac5e40e460ce669326f2b59ca0e021de161bbc1c8382` 44-45 行）。
  - `participant_ids`: DB の TEXT（JSON 配列）を `Vec<String>` にパースし、JSON 配列の順序をそのまま保持（失敗は `Error::Storage`）。
  - `observation_turn_origins`: `turn_id` PK、`world_id`、`place_id`（`resources_0058.sql` 版 `a9dc230f751e1b72ac405ca5f83bdddb7bbbf7ba77b910852d27a244c3525245` 59-66 行）。

### 受入側で確認が必要な未確認点

- `simulation_turns.number` は `NOT NULL UNIQUE CHECK(number>0)`（`resources_0015.sql` 59 行）で全場横断の一意制約、一方で場内順序の正本は `position`。復元時に新しいローカル `number` をどう採番して一意性と場内順序を両立させるかは未確認（設計文書は「場内の確定位置・順序・本人高水位を保つ」とだけ記載）。
- `TurnRecord` に `snapshot` 列は含まれない。受入時に `simulation_turns.snapshot` をどう再構成するか（または空にできるか）は未確認。
- `proposalHash` と `terminal_result` 内の `outcome` は捕捉されない。`turns.rs` 1058-1072 行の再コミット照合を復元後に再利用する必要があるかは未確認（復元ターンは終端済みの想定）。
- `participant_ids` の各IDと、`simulation_events`・`experienced_turns`・`agent_experiences`・`memory_origins` の参照対応を新しいローカル ID へどう付け替えるかは、受入時の全件照合側で行う必要がある（未実装）。
- `terminal_result.reason` は 1〜128 文字の文字列のみ捕捉可能。将来 `reason` に別型・長文が入ると捕捉エラーになる。
- 捕捉クエリは `observation_turn_origins` と `observation_turn_positions` の存在を前提にしており、欠落は停止境界チェック（351-353 行）で拒否される。


## 既存の復元書き込み関数の評価: `accept_world_set`

2026-12-27 00:00 JST 時点。観測バックアップ受入の参照として、既存の世界セット受入関数 `Generation2Store::accept_world_set` を確認した。

- 対象: `crates/mederium-desktop/src/generation2/world_set_storage.rs`
- 版: `003dcd79813044fac75bd8ee016c6bececfe11225e8dc78aa239b1c61e43dbc7`
- 位置: `accept_world_set` 194-331 行。補助根拠として `crates/mederium-desktop/schema/resources_0067.sql`（版 `054fb04a16d23b5900b5f274d47892396f9664470447c4bb748db81b343ccc27`、2-12 行と 49-53 行）および `resident_transfer.rs`（版 `fbbb6402b280a13a9792791bcd09ee84438f9e13370de6d5a2946b9a3de3aedd`、184-304 行の `accept_package_in`）を確認した。

### トランザクション境界

- 204 行で `BEGIN IMMEDIATE` を開始し、検証・採番・書き込み・receipt 保存を単一トランザクションで実行し、323 行で `commit()` する。早期 return 時はトランザクション破棄でロールバックされる（明示的な `ROLLBACK` はない）。
- 処理順: operation receipt 再照合（208-215 行）→ `check_boundary`（217 行）→ `authorize()`（218 行）→ `first_receipt` による既受入確認（220-225 行）→ ID 採番と書き込み（237-320 行）→ `authorize()` 再確認（322 行）→ commit（323 行）。
- 注意: operation の再照合は `check_boundary` より前にある。同じ operation の再送は停止境界が満たされていなくても既存 receipt を返す。

### 世界・場所のスコープ

- `check_boundary`（333-365 行、実装）は、`checkpoint` が `lifecycle='Stopped'` かつ `run_intent=0`、`simulation_turns` に `outcome IS NULL` がない、`pending_commands` に `status='Accepted'` がないことを要求する。
- 350-362 行で `selected_observation_place` の `(world.id, world.revision, place.id, place.revision)` を `Scope` の4値と完全一致させる。`scope: None` は選択中 world が無い場合のみ通る。不一致は `Error::Conflict`。
- 249 行で新 world を挿入し、276 行で `world_selected_places` を initial place に設定する。245-247 行のコメントどおり、受入後はレビューしたスコープ（空スコープを含む）に留まる。

### ID 対応

- `local_key`（367-371 行）は `Uuid::from_u128((0x4000 << 64) | (0x8000 << 48) | number)` でパッケージ内キーを作り、元 DB の ID を持ち込まない。
- 受入時は `fresh_id`（373-398 行）が `new_id` クロージャの UUID を `worlds` / `places` / `agents` / `retired_world_entities` の既存 ID と受入内の確保済み ID に照合し、最大8回試行して失敗時は `Error::Conflict` を返す。
- place はパッケージ内キーから新しい place_id への `HashMap` で対応付ける（`fresh_id` 呼出しは 258 行）。resident は `resident.place_key` から place_id を引いて `resident_placements` を更新する（`fresh_id` は 294 行、書込みは 310-314 行）。`world_set_receipts` に残すのは world_id と initial_place_id だけ（282-290 行）。
- 汎用の source→new 対応表は永続化されない。観測バックアップのように payload 間参照を張り替える場合は、受入内で対応を保持し、必要なら永続化する設計が必要。

### 再受入時の扱い

- operation 単位（208-215 行、`world_set_receipts` の operation_id PK）: package_id・fingerprint・additional_copy が前回と一致すれば既存 receipt を返す。不一致は `Error::Conflict`。
- package 単位（`first_receipt` 401-415 行）: `additional_copy=0` の receipt を `world_set_first_acceptance`（`resources_0067.sql` 11-12 行）で一意化する。fingerprint 不一致は `Error::Conflict`。
- `additional_copy=false` で既存があれば既存 `Receipt` を返し（223 行）、`additional_copy=true` で既存がなければ Conflict（224 行）。`additional_copy=true` で正しい既存がある場合は複製を作り、`additional_copy=1` の receipt を保存する。
- receipt は更新・削除不可（`resources_0067.sql` 49-53 行のトリガー `WorldSetReceiptImmutable`）。`receipt` は world が存在しない場合に `deleted: true` を返す（417-431 行）。

### 観測バックアップ受入への含意と未解決点

- `accept_world_set` は定義パッケージ用で、ターン・イベント・記憶参照・参考会計を扱わない。観測バックアップ受入は別関数が必要。
- 踏襲できる点: 単一トランザクション、二段の `authorize`、`check_boundary`、receipt による operation 単位と package 単位の冪等化、`additional_copy` による明示的な複製。
- 未解決点:
  - 既存 world/place を完全一致スコープで受けるか、空スコープに新規 world を作るかの設計判断。
  - 参照張替え（participant・turn・event など）のための永続的な source→local ID 対応と、再受入時の整合性確認。
  - `simulation_turns.number` の全場一意性と場内 `position` の両立（前節の未確認点）。
  - 失敗時の rollback はトランザクション破棄に依存しているため、大規模データや複数ファイルを扱う際の境界とメモリ・タイムアウトの扱い。
  - world が削除済みの場合の再受入扱い（`receipt` は `deleted: true` を返す）。
  - 同一バックアップの再取込を許すか、`additional_copy` 相当の明示指定を要求するか。


## 受入経路に最も近い既存テストの確認（復元後履歴・失敗時状態）

2026-12-27 00:52 JST 時点。観測バックアップの受入関数は未実装のため、受入経路で参照できる既存テストのうち最も近い1件を確認した。

- 対象: `world_set_tests.rs::world_acceptance_rechecks_cancellation_and_serializes_confirmations`
  - パス: `crates/mederium-desktop/src/world_set_tests.rs`
  - 版: `f5ffdf2df1bbca24a883f97ba0c66253d11f1be00c0cbbd67209e2bd5a23087c`
  - 行: 296-359（361 行から `#[cfg(windows)] mod interruption`）
  - 選定理由: 観測バックアップ受入に最も近い一括受入 `Generation2Store::accept_world_set` の失敗巻戻し・冪等・複製を直接検証している唯一の系統のテストだから。

### 実際に検証されている条件（根拠）

- 途中失敗（停止境界の取消し）で全書込みが巻き戻る:
  - 313-316 行: `if calls.fetch_add(1, Ordering::Relaxed) == 0` のとき2回目の呼出しで `Err(Error::GateClosed)` を返す。
  - 321 行: `Error::GateClosed` を返すことを検証。
  - 324 行: `.world_set_operation_receipt(operation)` が `is_none()`。
  - 329-331 行: `SELECT (SELECT count(*) FROM worlds),(SELECT count(*) FROM places),(SELECT count(*) FROM agents)` の結果が `(0, 0, 0)`。
  - つまり失敗時に receipt・world・place・agent が一切残らないことを確認している。
- 同一 operation の並行受入と冪等性: 332-339 行で `tokio::join!` により operation と `fixture_id(201)` の2件を並行実行し、両方成功して同一 `Receipt` になる（`assert_eq!(first, second.unwrap())`）ことを確認。
- 複製受入: 341-358 行で `additional_copy: true`・`name: Some("もう一つ")` を指定して別 world を作成し（`assert_ne!(first.world_id, copied.world_id)`）、最終的に `(2, 2, 2)` を確認する。

### 復元後の履歴について（未確認）

- 対象テストは `simulation_turns`・`observation_turn_origins`・`observation_turn_positions`・イベント・経験・記憶参照を扱わず、履歴の復元を検証していない。
- 兄弟テスト `world_acceptance_commits_once_without_selecting_or_creating_runtime_state`（46 行〜）は、受入後に `SELECT count(*) FROM simulation_turns`・`agent_experiences`・`memory_heads`・`resource_executions` がすべて 0 であることを確認しており（120-130 行、`assert_eq!(count, 0, "{query}")`）、`accept_world_set` が履歴を復元しないことの裏付けになっている。
- `accept_observation_backup` を名乗るシンボルは `crates` 内にまだ存在せず、観測バックアップ受入後の履歴・順序・終端結果・参照の張替えを検証する既存テストは見当たらない。よって「復元後の履歴」は未確認として扱う。

### 失敗時の状態についての不足

- receipt 書込み失敗時の巻戻しは `accept_world_set` のテストでは未確認。参考として `generation2/resident_transfer_tests.rs::accepting_definition_rolls_back_all_registration_writes_on_receipt_failure`（版 `8341c9edd80c71dac595d64bfaae7cf2340362f678d86ab1f4baa744c65a7074`、166-204 行）が、resident transfer では `resident_transfer_acceptances` への INSERT をトリガーで失敗させた場合に agents 数が 3 のまま（188 行）で巻き戻ることを確認し、再実行で 4 になる（203 行）ことを確認している。ただしこれは定義パッケージ受入のテストで、観測バックアップ受入には適用されない。
- 強制終了の検証は Windows 限定の `world_set::tests::interruption::forced_exit_preserves_source_and_distinguishes_uncommitted_from_committed_import`（428-479 行、`#[cfg(windows)]` は 361-362 行）が `accept_world_set` について `before-commit` で receipt なし・world 0、`after-commit` で receipt あり・world 1 を確認しているが、観測バックアップ受入での強制終了・再起動後の状態は未確認。
- 大容量データや複数ファイルにわたる失敗、タイムアウト、参照対応表の部分書込み時の巻戻しを検証するテストは見当たらない。

> 2026-12-30 追記（独立レビュー指摘への対応）: Windows 限定の `generation2::observation_backup_accept::tests::interruption::forced_exit_distinguishes_uncommitted_and_committed_observation_backup_acceptance` を追加し、受入のコミット前後で子プロセスを強制終了した場合の世界・受入 receipt の有無を確認した（`before-commit`: 世界 1 件・receipt 0 件、`after-commit`: 世界 2 件・receipt 1 件）。`export_fails_without_leaving_a_partial_file_when_the_destination_is_missing` は保存先ディレクトリ欠落時に `Error::Storage` となり部分ファイル・一時ファイルを残さないことを確認した。ディスク満杯などの障害注入と、既存 DB の移行途中の強制終了を再現する実測テストは未実施（移行は `ResourceLedger::initialize_schema` の単一トランザクションでロールバックされる実装をコードで確認）。詳細は `OBSERVATION_BACKUP_WIRING.md` の「独立レビュー指摘への対応（2026-12-30）」を参照。

### 結論（現在の検証範囲）

- 受入の途中失敗で receipt を残さず巻き戻すこと、同一 operation の冪等性、`additional_copy` による複製は、既存の `accept_world_set` テストで確認されている。
- 観測バックアップ受入の復元後履歴（ターン・イベント・記憶参照・順序・終端結果）と、receipt 書込み失敗・プロセス強制終了時の状態は、対応するテストが存在しないため未確認。
  - 2026-12-30 追記: プロセス強制終了は Windows 限定の追加テストで確認済み。復元後履歴は通しテスト `accept_observation_backup_restores_captured_world_and_replays_receipt` で確認済み。receipt 書込み失敗の巻戻しは引き続き未確認。詳細は `OBSERVATION_BACKUP_WIRING.md` の「独立レビュー指摘への対応（2026-12-30）」を参照。


## 受入側の最小実装単位: 受入 receipt と冪等照合（2026-12-27 01:30 JST）

保存した評価で次に必要とされた受入 receipt と冪等性の保存先を実装した。復元本体（世界・場・住人・履歴・記憶・参考会計の書込み）と受入関数 `accept_observation_backup` はまだ実装していない。

### 変更

- `crates/mederium-desktop/schema/resources_0071.sql`（新規）
  - `observation_backup_receipts(operation_id PK, package_id, source, fingerprint, world_id UNIQUE REFERENCES worlds(id), selected_place_id)` を追加。
  - `package_id` の一意インデックス `observation_backup_first_acceptance` で初回受入を1件に限定（初版は複製なし）。
  - 更新・削除を禁止するトリガー `observation_backup_receipt_no_update` / `observation_backup_receipt_no_delete`（`ObservationBackupReceiptImmutable`）。
  - `source` は 1..1024 文字、`fingerprint` は 64 桁小文字 hex の CHECK。
- `crates/mederium-desktop/src/resource_ledger.rs`
  - `SCHEMAS` を 71 件に更新し `resources_0071.sql` を追加。
- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`（新規、`#[cfg(any(test, all(windows, feature = "app-shell")))]`）
  - `fingerprint(manifest)`: 検証済み manifest の正準 JSON の SHA-256。
  - `Generation2Store::observation_backup_prior_acceptance(operation, manifest) -> Result<PriorAcceptance, Error>`
    - 同一 operation の再送: package ID・source・fingerprint が一致すれば既存 receipt、相違は `Error::Conflict`
    - 同一 package ID の再取込（別 operation）: source・fingerprint が一致すれば既存 receipt、相違は `Error::Conflict`
    - どちらも無ければ `PriorAcceptance::New`
  - `Receipt` は package_id / world_id / selected_place_id / world_name / deleted。`worlds` が墓標化された（`data->>'name'` が無い）場合は `deleted=true`。
- `crates/mederium-desktop/src/generation2/observation_backup_accept/tests.rs`（新規）

### 検証

- `cargo test -p mederium-desktop --lib observation_backup`: 17 passed（`observation_backup` 9、`observation_backup_capture` 5、`observation_backup_accept` 3）。
  - 追加 3 件: 初回受入の一意性と receipt の不変性、同一操作・同一 package の再送と内容差し替えの競合、削除済み世界の receipt が `deleted=true` を返すこと。
- 既存の captured 境界・コンテナのテストも同じ実行で成功（17 passed）。

### 残課題・未確認

- `accept_observation_backup` の復元本体（世界・場・住人・履歴・記憶・参考会計の書込み）は未実装。前提として未確認の設計判断が残る（`simulation_turns.number` の全場一意性と場内 `position` の両立、`snapshot` の再構成、participant ID の張替え、対象スコープの扱い）。
- 停止境界（`lifecycle='Stopped'`, `run_intent=0`, 進行中ターン・Accepted な pending command なし）の再照合は、受入本体を実装する際に `accept_world_set` の `check_boundary` 相当を別途用意する必要がある。
- 受入時の全件照合（帰属・可視性・欠番・H1 容量と本人位置）、参考会計の復元と新予算の分離、再開 gate、Native 入口・Tauri IPC・UI 配線、独立レビュー・負荷・実機確認は未実施。
- `fingerprint` は manifest の正準 JSON の SHA-256 と定義した。設計文書に具体式の記載はなく、この選択は実装上の決定として記録する。


## 受入境界の再照合に向けた確認（2026-12-27 03:05 JST 時点）

受入本体 `accept_observation_backup` の前提となる停止境界の再照合を次に実装するため、捕捉側の境界検査と既存 `accept_world_set` の境界検査を突き合わせた。

- 捕捉側 `check_boundary_in`（`observation_backup_capture.rs` 306 行〜、版 `eafec23b72f4db7654c64291859ea179c2c52ac974face579752dea29be87e5e`）は、対象世界について次を順に検査する。
  - world revision と選択場 revision の一致（捕捉側 `Scope`）と、`run_generation` の一致（`observation_runtime_details` を COALESCE 0）。
  - 対象世界の全場が Stopped/Paused かつ run_intent=0、単一世界時は checkpoint も Stopped/Paused かつ run_intent=0。
  - ターン・位置・公開待ち・経験の未整合が無いこと。
  - Accepted な pending command、未完了の care_queue、未完了の memory_jobs、稼働中の recovery run、評価中の resident、h1 reset 待ち、stop_reason 等在り・recovery_turn_id 等在りが無いこと。
  - 世界観察の保留・resource_clock の未確定が無いこと。
  - World スコープ実行の未精算が無いこと。
  - 失敗種別は、版・選択不一致が `Error::Conflict`、停止境界・未解決が `Error::GateClosed`、会計未確定が `Error::AccountingReviewRequired`。
- 既存受入側 `world_set_storage::check_boundary`（333-365 行、版 `003dcd79813044fac75bd8ee016c6bececfe11225e8dc78aa239b1c61e43dbc7`）は、受入先の全体 checkpoint が Stopped かつ run_intent=0、未確定ターンなし、Accepted な pending command なしを要求し、確認済みスコープ `Option<&Scope>` と現在の `selected_observation_place`（world/place の id と revision）を完全一致させる。scope None は選択中 world が無いときだけ通る。

### 採用した判断

- 観測バックアップ受入の停止境界は、既存の世界セット受入と同じ全体停止境界（`world_set_storage::check_boundary`）を共有する。受入は新しい世界を作るため、捕捉側の `Scope`（元世界・run_generation を含む）は使わず、プレビュー時に確認した受入先スコープ（`world_set_storage::Scope` と同型）の一致だけを再照合する。
- 受入先のスコープ外の世界（未選択・停止中の世界）は従来どおり書き換えない。

### 未確認のまま残した点

- `simulation_turns.snapshot` は NOT NULL だが捕捉されない。受入時の再構成値をどうするかは未決定。
- `simulation_turns.number` は全場横断の UNIQUE だが、捕捉側は number と場内 position を両方持つ。受入時の再採番方法は未決定。
- participant 等の ID 張替え表を永続化するかは未決定（現状は `accept_world_set` 同様、受入内のメモリ対応だけの案）。

### 停止境界の再照合の実装（2026-12-27 03:10 JST）

受入本体の前段として、受入先の停止境界と確認済みスコープを再照合する関数を追加した。

- `crates/mederium-desktop/src/generation2/world_set_storage.rs`
  - `check_boundary` を `pub(crate)` にして、観測バックアップ受入からも同じ停止境界検査を使えるようにした（ロジックは変更なし）。
- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`
  - `check_acceptance_boundary(tx, scope)` を追加し、`world_set_storage::check_boundary` に委譲。
  - `Generation2Store::observation_backup_acceptance_boundary(scope)` を追加。読み取りトランザクションで停止境界とスコープを確認する。
- `crates/mederium-desktop/src/generation2/observation_backup_accept/tests.rs`
  - `acceptance_boundary_rechecks_stopped_state_revisions_and_scope` を追加。
    - `create_observation_world` 直後の checkpoint は Paused のため `Error::GateClosed`。
    - `checkpoint` を Stopped・run_intent=0 にすると `Ok(())`。
    - 選択中 world があるのに `scope=None` は `Error::Conflict`。
    - world revision 不一致は `Error::Conflict`。
    - run_intent=1 で `Error::GateClosed`、戻すと Ok。
    - 未確定ターンがあると `Error::GateClosed`、削除で Ok。

### 検証結果（停止境界の再照合）

- `cargo test -p mederium-desktop --lib observation_backup`: **18 passed / 0 failed**（観測バックアップのコンテナ 9、捕捉 5、受入 4）。
  - 既存の捕捉側境界テスト `capture_revalidates_scope_and_stopped_boundary` も同じ実行で成功。
- 未確認のまま残る点は前節と同じ（`snapshot` の再構成、`simulation_turns.number` の再採番、ID 張替え表の永続化）。受入本体 `accept_observation_backup`（世界・場・住人・履歴・記憶・参考会計の書込み）はまだ未実装。


## ターン復元の snapshot・番号・ID 対応（2026-12-27 01:10 JST）

受入本体のターン復元に先立って、方針の3点を既存コードに照らして確認し、最初の復元ヘルパを追加した。

### snapshot の既存利用箇所

- `resources_0058.sql` の `record_observation_turn_origin` トリガーは `json_extract(NEW.snapshot,'$.worldId')` と `'$.placeId'` を使い、`observation_turn_origins` を作る。
- `resources_0058.sql` の部分一意インデックス `simulation_one_active_per_place` は `outcome IS NULL` の行だけ `json_extract(snapshot,'$.placeId')` を見る（復元対象のターンはすべて確定済みなので影響しない）。
- `resources_0061.sql` の移行検証は snapshot の `worldId`/`placeId` が `observation_turn_origins` と一致することを確認する。
- `resource_binding.rs` のテストが snapshot の `worldId`/`placeId` を読む。
- 上記以外に snapshot の内容を読む箇所は確認できなかった。`sourceHash` や `agents` は捕捉されず、復元にも不要なため新規に生成しない。

**採用:** 復元時の `simulation_turns.snapshot` は `{"worldId": <新しい世界ID>, "placeId": <新しい場ID>}` だけを保存する。

### ターン番号と場内位置

- `simulation_turns.number` は全場横断で UNIQUE のため、捕捉した `number` の昇順（元の観察順序）に並べ、`COALESCE(max(number),0)+1` から順に新しいローカル番号を割り当てる。
- `observation_turn_positions.position` は既存の最大値+1から連番になる前提なので、場ごとに元の `position` がその連番と一致するかを検証し、一致しない場合は書き込まずに `Error::Conflict` を返す。
- 新しいローカル `turn_id` を採番し、`participant_ids` は渡された旧ID→新IDのメモリ内対応表で順序を保ったまま置き換える。
- `terminal_result` は既知の `outcome` と、捕捉されていれば `reason` だけを保存する。捕捉されない `proposalHash` などは作らない。

### ID 張替え表

- 世界・場・住人・ターンの旧ID→新ID対応は復元トランザクション内の `HashMap` に限定する。
- 再試行のための永続化は `observation_backup_receipts`（operation/package/source/fingerprint/world/selected_place）だけで、エンティティごとの対応表は永続化しない。同一アーカイブの再試行は receipt で完結する。

### 実装と検証

- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`
  - `restore_turns_in(tx, turns, world_id, places, people, new_id)` を追加。上記の順序・位置・snapshot・participant 置換・terminal_result を行い、旧 turn_id → 新 turn_id の対応を返す。
- `crates/mederium-desktop/src/generation2/observation_backup_accept/tests.rs`
  - `restore_turns_keeps_order_positions_and_minimal_snapshot` を追加。
    - 元の `number` 順に新しいローカル番号 1,2 が割り当てられること
    - snapshot が `worldId` と `placeId` の2項目だけであること
    - participant が新IDへ置き換わること
    - `observation_turn_origins` と `observation_turn_positions` が新しい世界・場・位置で生成されること
    - `terminal_result` に既知の outcome/reason だけが入り proposalHash を含まないこと
  - `restore_turns_rejects_broken_order_or_missing_references_before_writing` を追加。
    - 場所内 position が number 順で連番でない場合に `Error::Conflict` となり、行が書かれないこと
    - 参照の無い participant が拒否されること
- `cargo test -p mederium-desktop --lib observation_backup`: **20 passed / 0 failed**（コンテナ 9、捕捉 5、受入 6）。

### 残課題

- 受入本体 `accept_observation_backup` からこのヘルパを呼ぶ全体配線はまだない。
- 世界・場・住人定義、住人状態、イベント・公開待ち、記憶、参考会計の復元は引き続き未実装。
- 停止境界・受入スコープ・receipt・冪等性は実装済み。


## 受入スライス: 世界・場・住人定義の復元（2026-12-27 04:35 JST）

バックアップの定義レコードから、独立した新しい世界・場・住人を作る最初の受入スライスを追加した。

### 実装

- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`
  - `restore_definitions_in(...)` を追加。
    - 元世界・場・住人・退役話者の ID が空でないこと、版が正であること、`worldId` が元世界と一致すること、同一種別内で ID が重複しないこと、選択場が場一覧に存在することを、書込み前に検証する。
    - 新しいローカル ID は `world_set_storage::fresh_id` を再利用して割り当てる。既存の世界・場・住人・退役エンティティ ID と衝突せず、かつ元の全 ID（世界・場・住人・退役話者）とも一致しないことを確認する。
    - 世界は `catalog::normalize_world` で検証し、`singleton=NULL`・版 1 で保存する。受入後の世界を勝手に選択しない。
    - 場は `catalog::normalize_place` と `Table::Place` の通常書込みで保存する。`initialize_place_observation` トリガーが選択場・場 checkpoint を初期化する。全場の保存後、選択場を元の `selectedPlaceId` に対応する新ローカル ID へ更新する。
    - 住人は `catalog::normalize_agent` で検証して `Table::Agent` に保存し、`management::register_agent` で Pending の `resource_residents` と membership（不参加・版 1）を初期化する。アイコンの PNG は data URL に変換し、既存の画像正規化経路で検証する。
    - 退役話者は `agents` に作成せず、履歴専用参照のためだけに新しいローカル ID を割り当ててメモリ内の対応表へ入れる。招待可能な住人にも送信記録にもしない。
    - 戻り値 `RestoredDefinitions` は新しい世界 ID・世界名・選択場 IDと、旧→新の場・住人・退役話者対応表（すべて処理内メモリ）を返す。対応表を永続化する追加テーブルは作らない。
  - `world_set_storage::fresh_id` を同一クレート内の再利用のため `pub(crate)` にした。

### テスト

- `restore_definitions_makes_new_local_ids_without_making_retired_speakers_agents`
  - 新しい世界が `singleton=NULL`・版 1・指定名で作られ、選択場が元の選択場へ対応すること
  - 場が 2 つ、住人が 1 人作られ、membership は不参加・版 1、`resource_residents` は Pending、初期配置が選択場になること
  - 退役話者はローカル ID を持つだけで `agents` 行が作られないこと
  - 元の世界・場・住人・退役話者 ID がローカル ID として再利用されないこと
  - 既存の選択中世界が勝手に差し替わらないこと
- `restore_definitions_rejects_invalid_references_and_id_reuse_before_writing`
  - 存在しない選択場を参照した場合に `Error::Conflict` となり、世界が増えないこと
  - 生成元が元の ID を返し続けた場合に `Error::Conflict` となり、世界が増えないこと

### 検証

- `cargo test -p mederium-desktop --lib observation_backup`: **22 passed / 0 failed**（コンテナ 9、捕捉 5、受入 8）。
- 受入本体の完全な `accept_observation_backup` はまだ未実装。停止境界・事前受入照合・定義復元・ターン復元の部品が揃った段階で、単一トランザクションにまとめて完全な receipt を保存する。


## 受入スライス: 場の停止状態・運転世代・最終確定位置の復元（2026-12-27 06:05 JST）

復元した場に、捕捉した停止境界の状態を戻すスライスを追加した。

### 実装

- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`
  - `restore_place_states_in(tx, states, places, turn_ids)` を追加。
    - 復元した全ての場にちょうど1件の状態レコードがあること、`placeId` が一意で復元先の場に対応することを検証する。
    - 捕捉元の `lifecycle` は `Stopped` / `Paused` のみ、`runIntent` は `false`、`runGeneration` と `lastTurnPosition` は 0 以上であることを書込み前に検証する。
    - `lastTurnId` がある場合は復元ターン対応表に存在すること、復元済みの `observation_turn_positions` の最大位置と最終ターン ID が `lastTurnPosition` / `lastTurnId` の対応値と一致することを検証する。不一致は書込み前に `Error::Conflict` とする。
    - `observation_runtime_details` に `runGeneration` を保存し、`stopReason` と `recoveryTurnId` は NULL にする。
    - 設計の停止規則に従い、`openedOnce` が真の場は `Paused`、未開始の場は `Stopped` とし、全場の `runIntent` を 0、`openedOnce` を捕捉値に設定する。トリガーが参照する運転世代を正しく記録するため、runtime details の保存後に checkpoint を更新する。

### テスト

- `restore_place_states_sets_paused_or_stopped_and_preserves_generation_and_last_turn`
  - 開いた場が `Paused`、未開始の場が `Stopped` になり、全場の `runIntent` が 0 であること
  - `runGeneration` が保存され、`stopReason` と `recoveryTurnId` が NULL であること
  - 最後の確定位置とターン ID が復元ターンの位置と一致すること
- `restore_place_states_rejects_wrong_last_turn_and_run_intent_before_writing`
  - 最終位置が不一致の状態を `Error::Conflict` で拒否し、runtime details も checkpoint の変更も残らないこと
  - `runIntent=true` の状態も書込み前に拒否されること

### 検証

- `cargo test -p mederium-desktop --lib observation_backup`: **24 passed / 0 failed**（コンテナ 9、捕捉 5、受入 10）。

### 残課題

- 住人状態（在席、配置、現在行動、資源状態、評価・記憶特性、元気）の復元
- 公開イベント・公開待ち・記憶・参考会計の復元
- 上記を単一トランザクションにまとめる `accept_observation_backup` 本体と receipt 保存


## 受入スライス: 住人状態・評価・記憶特性・元気の復元（2026-12-27 07:50 JST）

復元した住人に、在席・配置・現在行動・資源状態・評価・記憶特性・元気を戻すスライスを追加した。

### スキーマ追加

- `crates/mederium-desktop/schema/resources_0072.sql`
  - `observation_backup_profile_origins(agent_id, operation_id, world_id, soul_sha256, stamina_assessed, traits_assessed)` を追加し、`observation_backup_receipts(operation_id, world_id)` への外部キーで受入 operation に結び付ける。
  - `observation_backup_receipt_world_pair` 一意インデックスを追加して複合外部キーを可能にする。
  - `observation_backup_profile_origin_owner` トリガーで、同じ world の `resource_residents.soul_sha256` と一致しない origin を拒否する。
  - `observation_backup_profile_origin_no_update` で origin を不変にする。
  - 既存の `resident_transfer_stamina_requires_origin` と `resident_transfer_memory_traits_requires_origin` を再定義し、`observation_backup_profile_origins` の対応フラグ（記憶特性は soul_hash も一致）で評価行・記憶特性行を許可する。元の世界セット受入と住人転送の許可条件は維持する。
- `crates/mederium-desktop/src/resource_ledger.rs` の `SCHEMAS` 配列長を 72 に更新し、`resources_0072.sql` を登録した。

### 復元処理

- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`
  - `restore_resident_states_in(tx, states, residents, places, turn_ids, world_id, operation)` を追加。
    - 住人ごとにちょうど1件の状態レコードがあること、在席版と資源版が正であること、資源状態が `Pending` / `Assessed` であることを書込み前に検証する。
    - 現在行動の `turnId` が復元ターン対応表に存在すること、kind が `NORMAL` / `REST` / `MAINTENANCE` であること、本文が長さ・バイト上限内であることを検証する。
    - 評価は level 1〜5・容量正・policy version 1、元気は対応する評価が必要で、容量一致・held=0・revision 正・raw<=capacity を検証する。
    - 記憶特性は Provisional の NULL 条件、Assessed の level/basis 条件、soul_hash の形式と復元住人の `resource_residents.soul_sha256` 一致を検証する。
    - 書込みでは membership の present/revision と resident_placements を更新し、current_activities と current_activity_kinds を新ターン ID で作る。
    - 評価または Assessed 記憶特性があるときだけ、受入 receipt に結び付く `observation_backup_profile_origins` を作る。実行 ID・評価理由・送信記録は作らない。
    - `resident_assessments` と `resident_memory_traits` は `execution_id=NULL` で保存し、`resident_energy` と `resource_residents.state/revision` を復元する。

### テスト

- `restore_resident_states_restores_assessed_energy_memory_and_receipt_origin`
  - membership・配置・現在行動・資源状態・評価・負の元気・記憶特性が復元されること
  - profile origin が受入 operation/world/soul hash と対応し、stamina_assessed=1・traits_assessed=1 になること
  - execution_id、stop_reason、recovery など実行痕跡を作らないこと
- `restore_resident_states_accepts_pending_provisional_without_origin`
  - Pending の住人と Provisional 記憶特性を復元でき、評価・元気・profile origin を作らないこと

### 検証

- `cargo test -p mederium-desktop --lib observation_backup`: **26 passed / 0 failed**（コンテナ 9、捕捉 5、受入 12）。

### 残課題

- 公開イベント・公開待ち・記憶・参考会計の復元
- 上記すべてを単一トランザクションにまとめる `accept_observation_backup` 本体と receipt 保存


## 受入スライス: 公開イベント・公開待ちの復元（2026-12-27 13:20 JST）

復元したターンに属する公開イベントと、捕捉した適用済み公開待ちを復元するスライスを追加した。

### 実装

- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`
  - `mapped_acceptance_subject(...)` を追加。イベントや公開待ちの subject が現役住人なら新ローカル agent ID へ対応し、退役話者なら履歴専用参照として `None` にする。どちらにも存在しない ID は `Error::Conflict` とする。
  - `fresh_acceptance_id(...)` を追加。イベント ID・管理 receipt ID・公開待ち command ID について、処理内で重複せず、既存の `simulation_events`・`management_receipts`・`publication_pending` とも衝突しない新しいローカル ID を割り当てる。
  - `restore_public_events_in(...)` を追加。
    - イベント ID の非空・一意、`sequence` の正・一意、`position` の正、許可された kind、復元先の場とターン、ターンが同じ場に属し `position` が `observation_turn_positions` と一致することを書込み前に検証する。
    - `UtterancePublished` はターンごとに1件であることを検証する。
    - payload を文字列化し、既存の `memory::snapshot::project("Place", kind, payload)` で投影できることを検証する。
    - 捕捉順（場・位置・元 sequence）に並べ、新しいイベント ID と新しいターン ID へ対応付けて `simulation_events` に `visibility='Place'` で保存する。
    - 旧→新イベント ID 対応表を返す。
  - `restore_publications_in(...)` を追加。
    - `sequence` の正・一意、kind が `ThemeIntroduced` / `AgentJoined` / `AgentLeft` のいずれかであること、場と subject の対応、受入先 world の存在を検証する。
    - 捕捉順（場・元 sequence）に並べて新しいローカル command ID を割り当て、operation・world・kind・本文・復元先 place・subject を含む正準 JSON の SHA-256 を fingerprint として `management_receipts` に保存する。
    - 受入先 world と無関係な選択中世界のトリガーが付けた `management_receipt_scopes` を削除し、新しい world の scope に明示的に付け替える。
    - `publication_pending` を挿入したあと、トリガーが選択中世界基準で作った `publication_places` を削除し、捕捉先の場に対応する新ローカル place ID で1件だけ付け直す。
    - 旧→新 sequence 対応表を返す。実行・送信・再起動の記録は作らない。

### テスト

- `restore_public_events_maps_turns_subjects_and_preserves_place_order`
  - 入力順がばらけていても場・位置・元 sequence の順で復元されること
  - 新しいイベント ID・ターン ID へ対応付き、`visibility='Place'` になること
  - 現役住人の subject は新ローカル agent ID、退役話者の subject は `None` になること
  - projection を通過した payload が保持されること
- `restore_pending_publications_keeps_captured_place_and_world_owned_receipts`
  - 適用済み公開待ちが、捕捉先の場（選択中世界ではなく元の公開先）へ復元されること
  - subject が現役住人は新ローカル ID、退役話者は `None` になり、旧 subject へ紐づかないこと
  - 管理 receipt の fingerprint が 64 桁小文字 hex であること
  - `management_receipt_scopes` が新しい world にだけ結び付き、選択中世界の scope が残らないこと
  - `publication_places` が 1 sequence につき1件だけになること

### 検証

- `cargo test -p mederium-desktop --lib observation_backup`: **28 passed / 0 failed**（コンテナ 9、捕捉 5、受入 14）。

### 残課題

- 本人記憶（H1 本文・候補範囲・出典・カーソル・評価）の復元
- 参考会計の復元
- 全スライスを単一トランザクションにまとめる `accept_observation_backup` 本体と receipt 保存


## 受入スライス設計準備: 本人記憶の捕捉形状（2026-12-28 01:00 JST）

前スの公開イベント・公開待ちの復元までを確認したうえで、残課題のうち「本人記憶（H1 本文・候補範囲・出典・カーソル・評価）」の復元に着手するため、捕捉側の出力形状を実コードで確かめた。

### 捕捉側で確認したこと

- `crates/mederium-desktop/src/generation2/observation_backup_capture.rs` の記憶スライスは、各 resident state について
  `crate::memory::transfer_snapshot::capture_in(tx, &state.resident_id, &origin)` を呼び、`ResidentOrigin` に store / world / place / resident の各 UUID と `place_id: Some(place_id)` を入れている。
  - 併せて `snapshot.validate(capacity)` を呼び、容量は `state.memory_traits` の `long_capacity` から `MemoryUnits::new(...)`、特性が無ければ `MemoryUnits::new(u64::MAX / 4)` で求めている。つまり捕捉時点で H1 とブロック列の整合が検証済みという前提が置かれている。
  - `head_revision` は `memory_heads` に行が存在するかどうかとは別に `revisions` へ `memory:{resident_id}` 名で記録され、`MemoryHeadRecord.head_present` が `memory_heads` の有無を保持する。
- `MemoryHeadRecord` は
  `resident_id` / `head_present` / `head_revision` / `h1_revision` / `h1_selection` / `canonical` / `compacted_through` / `high_water` / `blocks` を持つ。
- `MemoryBlockRecord` は
  `position` / `id` / `range_start` / `range_end` / `checksum`（16進文字列）/ `origin`（`MemoryOriginRecord`）/ `events`（`Vec<MemoryEventOriginRecord>`）を持つ。
- `MemoryOriginRecord` は
  `store_id` / `world_id` / `place_id` / `resident_id` / `turn_id` をすべて UUID 型で持つ。受入では world・place・resident・turn を新しいローカル ID へ読み替える必要がある。
- `MemoryEventOriginRecord` は `event_id`（UUID）/ `sequence`（i64）/ `speaker: Option<String>` を持つ。`speaker` は現役住人・退役話者のどちらにも寄せられる表現なので、受入では `mapped_acceptance_subject` と同じ規則で読み替える必要がある。
- 経験側は `ExperienceRecord { resident_id, position, origin: MemoryOriginRecord, events: Vec<ExperienceEventRecord> }`、
  `ExperienceEventRecord { event_id, sequence, speaker, visibility: ExperienceVisibility, text }`。
  `visibility` は `ExperiencedPublic` / `SelfOnly` の2値で、捕捉時は `crate::resident_transfer::Projection` から写している。
- 捕捉は `memory/heads.jsonl` と `memory/experiences.jsonl` の2ファイルを `BackupKind::ResidentMemory` として書いている。

### 受入スライスで決めるべきこと（未実装）

- `memory_heads` 行の有無（`head_present`）を保ったまま、`head_revision` / `h1_revision` / `h1_selection` / `canonical` / `compacted_through` / `high_water` を復元するINSERTの形。
- ブロックごとの `position` の正・一意、`range_start`/`range_end` の大小、`checksum` が16進として妥当か、`origin` の ID 群が受入先の world / place / resident / turn に対応するかの事前検証。
- `events` 内の `event_id` 対応表（`restore_public_events_in` が返す旧→新 event ID）の引き当てと、`speaker` の読み替え。
- 経験の `position` の正・一意と、`visibility` の2値以外の拒否。
- カーソル（`resident_memory_cursors.high_water`）と `resident_memory_positions` の復元方法。


## 受入スライス実装準備: 捕捉済み本人記憶の受け入れ条件（2026-12-28 15:27 JST）

捕捉側が書き出す `MemoryHeadRecord` / `MemoryBlockRecord` を既存コードで受け入れる道筋を確認した。読み取りで確定した事実は次のとおり。

### 確定事実

- 受入後の候補列挙は `memory::h1::head_candidates` → `result_in` が行う。`result_in` は
  `memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id JOIN memory_jobs j ON j.id=s.job_id LEFT JOIN memory_h1_results r ON r.source_id=s.id`
  を引き、`j.context_json->>'prompt_revision'` が `REVISION`、`r.selection_version` が `SELECTION`、`hash(r.entries)==r.entries_sha256`、`hash(h.summary)==s.content_hash` を満たす行が揃ったときだけ `r.entries` から候補を復元する。
- その行が揃わない場合、`result_in` は `memory::transfer_snapshot::remembered_in`（`resident_remembered_transfers.memory_snapshot` に保存された `H1Snapshot`）へフォールバックし、`portable.canonical == head.summary` かつ `portable.compacted_through == head.compacted_through` を要求したうえで `blocks` から候補を組み立てる。どちらも無ければ `Error::Storage`、要約が空でないのに結果も無ければ `Error::GateClosed`。
- 既存の `install_remembered_in` は `resident_memory_cursors(agent, high_water)` と `memory_heads(agent_id, revision, compacted_through)`（revision=1）を挿入している。
- 「portable:」で始まる origin 付き候補は、`resident_remembered_transfers.memory_snapshot` 側の `blocks[].events[ordinal]` へ解決される（`transfer_snapshot::capture_in` の分岐）。

### 受入で満たすべき条件（設計判断・未実装）

- 受入後に候補列挙が成功する形は2択。
  1. `memory_h1_results` 行（`selection_version`, `entries`, `entries_sha256`）と、それを指す `memory_sources` / `memory_jobs` 行を捕捉値どおりに作る。
  2. `resident_remembered_transfers` に捕捉済みの `H1Snapshot` を書き、`memory_heads.summary` / `compacted_through` を捕捉値と厳密に一致させる。
- `memory_heads.revision` には捕捉側の `revisions['memory:{resident}']` 由来の `head_revision` を入れる（既存の transfer 経路は 1 固定なので、そのまま流用しない）。
- 捕捉側 `MemoryHeadRecord` は `head_present` を持ち、`memory_heads` 行が無い住人を表現できる。`head_present=false` のときは `memory_heads` 行を作らず、`resident_memory_cursors.high_water` だけを再現する経路が要る。
- `MemoryBlockRecord.events[].event_id` は `restore_public_events_in` が返す旧→新の対応表で引き当て、`speaker` は既存の `mapped_acceptance_subject` と同じ規則で住人・退役話者へ読み替える。
- 未確認: ブロック本体と経験の永続化先テーブル（`memory_h1_results` 以外の `resident_memory_*` の列構成）と、捕捉側 `MemoryHeadRecord.blocks` が実際にどのテーブルへ対応するか。


## 受入SQL・型の確定（2026-12-28 15:30 JST）

既存コードの SQL と型を検索で確認した。確定した事実は次のとおり。

- `generation2/resident_remembered.rs` の既存ヘルパーは `INSERT INTO resident_memory_cursors VALUES(?,?)`（agent, high_water）と `INSERT INTO memory_heads(agent_id,revision,compacted_through) VALUES(?,1,?)` を使っている。
- `memory_heads` の列は `agent_id, revision, summary_source_id, compacted_through`（`generation2/memory_position_tests.rs` の INSERT で確認）。
- `memory::transfer_snapshot::remembered_in(tx, agent) -> Option<H1Snapshot>` は `SELECT memory_snapshot FROM resident_remembered_transfers WHERE agent_id=?` の JSON を `H1Snapshot` に復元する。
- `memory::transfer_snapshot::capture_in(tx, agent, origin) -> (i64, H1Snapshot)` は `snapshot::head_in` と `h1::head_candidates` から `H1Snapshot` を組み立てる。
- `H1Snapshot` は `src/resident_transfer/h1.rs` に定義され、`revision` / `selection` を公開フィールドとして持つ。

### この証拠からの設計判断

1. 候補列挙 `h1::result_in` は `memory_h1_results` 行が揃わないとき `remembered_in` へフォールバックする。受入では `memory_h1_results` / `memory_sources` / `memory_jobs` 行を再構成せず、`resident_remembered_transfers.memory_snapshot` へ捕捉済み `H1Snapshot` を書き戻す経路を採る。
2. `memory_heads` は捕捉した `head_present` が true のときだけ挿入し、`revision` には捕捉の `head_revision`、`compacted_through` には捕捉値をそのまま入れる（既存ヘルパーの `revision=1` 固定は流用しない）。
3. `resident_memory_cursors` へは捕捉 `high_water` を復元する。

### 未確認（次工程で必要）

- `H1Snapshot` の残りのフィールド構成と、`remembered_in` が読む JSON の形（`blocks` / `events` など）。
- `resident_remembered_transfers` の NOT NULL 制約と `trait_origin` など他の列の扱い。
- `resident_memory_positions` の列と、記憶ブロック・経験を捕捉値どおりに保存する先。


## 記憶復元の復元先テーブル確定（2026-12-28 22:30 JST）

`resident_remembered_transfers` の FK 制約と既存コードの読み口を確認した結果、確定した事実は次のとおり。

- `resident_remembered_transfers` は `acceptance_id TEXT NOT NULL UNIQUE REFERENCES resident_transfer_acceptances(id)` を持ち、単純な INSERT には受入テーブル側の行が必要（`resources_0056.sql` 3〜10行目）。
- `resident_transfer_acceptances` は `source_store_id` / `package_id` / `payload_fingerprint` / `source_world_id` / `source_resident_id` / `world_id` / `place_id` / `resident_id UNIQUE` を持ち、`resident_transfer_first_acceptance` の一意索引がある（`resources_0054.sql`）。住人転送専用の受入履歴テーブルなので、観測バックアップ受入の記憶復元先として流用するのは筋が悪い。
- `memory_heads` の列は `agent_id, revision, summary_source_id, compacted_through`。`snapshot::head_in` は `memory_heads h LEFT JOIN memory_sources s ON s.id=h.summary_source_id LEFT JOIN resident_remembered_transfers m ON m.agent_id=h.agent_id AND h.summary_source_id IS NULL` で要約を引き、`COALESCE(s.text, json_extract(m.memory_snapshot,'$.canonical'))` を使う（`memory/snapshot.rs`）。
- `h1::result_in` は `memory_heads`→`memory_sources`→`memory_jobs` の結合行が揃わないとき、`remembered_in(tx, agent)` にフォールバックして `portable.canonical == head.summary && portable.compacted_through == head.compacted_through` を確認し、`portable.blocks` から候補を組み立てる（`memory/h1.rs`）。
- `resident_memory_cursors` は `BEFORE INSERT` トリガーで `experienced_turns` が既にあると挿入できない（`resources_0055.sql`）。また `experienced_turns` へ行を入れると、カーソルがある場合は `AFTER INSERT` トリガーが `high_water` を +1 し、`resident_memory_positions` を挿入する。
- `resident_memory_positions` は `(agent_id,turn_id)` を主キー、`(agent_id,position)` を一意制約とし、`experienced_turns(agent_id,turn_id)` への FK を持つ（`resources_0055.sql`）。
- `simulation_events` は `visibility IN ('Place','Self','Management')` で、`place` の公開イベントだけでなく Self 可視性のイベントも同じ表に存在する（`resources_0015.sql`）。一方、捕捉側の公開イベント取込 `restore_public_events_in` は `visibility='Place'` の kind だけを扱う。
- 捕捉した `MemoryHeadRecord` は `head_present` を持ち、`memory_heads` 行が無い住人を表現できる（`observation_backup_capture.rs` 233行〜）。

### 確定した設計（最終）

1. 観測バックアップ受入専用に `observation_backup_remembered_memory(agent_id PK, operation_id, world_id, memory_snapshot, FK(operation_id, world_id)→observation_backup_receipts)` を追加する（`resources_0073.sql`）。`resident_remembered_transfers` / `resident_transfer_acceptances` には書かない。
2. `resources_0073.sql` で `resident_memory_turns` / `resident_memory_events` ビューを作り直し、`observation_backup_remembered_memory.memory_snapshot.recent` も `portable:` 行として UNION に加える。
3. `memory/snapshot.rs::head_in`、`memory/transfer_snapshot.rs::remembered_in`、`generation2.rs::has_resource_memory_source` は `observation_backup_remembered_memory` を既存の `resident_remembered_transfers` と同じ読み口でフォールバックする。
4. `restore_resident_memory_in` は捕捉した `MemoryHeadRecord` + `ExperienceRecord` から `H1Snapshot` を組み立て、`H1Snapshot::validate` で検証したうえで `memory_snapshot` を保存する。`resident_memory_cursors` へ捕捉 `high_water` を入れ、`head_present=true` のときだけ `memory_heads`（`revision=head_revision`, `summary_source_id=NULL`, `compacted_through`）を作る。
5. 経験は `recent` として `memory_snapshot` に保持し、ビューの portable 行で既存のメモリ・経験経路へ見えるようにする（DB の `experienced_turns`/`agent_experiences` には入れず、Self 可視性イベントの再構成もしない）。

### 実装と検証（記憶復元スライス完了）

- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`
  - `restore_resident_memory_in(tx, heads, experiences, residents, world_id, operation)` を追加。捕捉した `MemoryHeadRecord` と `ExperienceRecord` から `H1Snapshot` を組み立て、`H1Snapshot::validate` で検証してから `observation_backup_remembered_memory` に保存する。`resident_memory_cursors` に捕捉の `high_water` を入れ、`head_present=true` のときだけ `memory_heads`（`revision=head_revision`, `summary_source_id=NULL`, `compacted_through`）を作る。検証は全件書込み前に行い、住人ごとの件数不一致・未知の住人・不正な checksum・`head_present=false` なのに値が入っているケースを拒否する。
  - `decode_checksum` を追加（64 桁の小文字 hex だけ許可）。
- `crates/mederium-desktop/src/memory/snapshot.rs` / `memory/transfer_snapshot.rs` / `generation2.rs`
  - `observation_backup_remembered_memory` を `resident_remembered_transfers` と同じ読み口でフォールバック。
  - `read` 側は `remembered_in` を `COALESCE(resident_remembered_transfers, observation_backup_remembered_memory)` にして `fetch_one` 化。
- `crates/mederium-desktop/src/resource_ledger.rs`
  - `SCHEMAS` を 73 件に更新し `resources_0073.sql` を追加。

### テスト

- `restore_resident_memory_keeps_summary_recent_experiences_and_cursor`
  - `memory_snapshot` に正準本文と `recent` 位置が保存されること
  - `resident_memory_cursors.high_water` と `memory_heads`（revision 7, summary_source_id NULL, compacted_through 1）が復元されること
  - `active_memory` が要約・経験・保持ターンを返し、`has_resource_memory_source` が真になること
- `restore_resident_memory_accepts_absent_head_without_memory_head_row`
  - `head_present=false` では `memory_heads` 行を作らず、カーソル 0・空の snapshot を保存し、`active_memory` が空の要約を返すこと
- `restore_resident_memory_advances_new_local_experience_after_cursor`
  - 受入後に有効なカーソルがあるため新規 `experienced_turns` が `high_water` を +1 し、`resident_memory_positions` と `resident_memory_turns` の `position` が 1 になること

### 検証

- `cargo test -p mederium-desktop --lib observation_backup`: **31 passed / 0 failed**（コンテナ 9、捕捉 5、受入 17）。
- ビルド修正: `SCHEMAS` の配列長（72→73）と、テスト内の変数名不一致（`canonical` → `snapshot`）。作業ディレクトリに紛れていた未追跡ファイル ` +`（cargo の引数エラー文字列を内容とするゴミファイル）を削除した。

### 残課題

- 参考会計（`accounting/settings.jsonl`・`periods.jsonl`・`settlements.jsonl`）の復元先となる専用テーブルと読取専用グラフ経路は未実装。現在の `world_token_settings` / `world_token_periods` は現行予算の正本で外部キーも多く、参考履歴の置き場所には使えない。
- 全スライスを単一トランザクションにまとめる `accept_observation_backup` 本体と、manifest からのレコード復号・全体照合（帰属・可視性・欠番・H1 容量と本人位置）は未実装。


## 受入本体 `accept_observation_backup` の実装と通し検証（2026-12-29 04:00 JST）

全スライスを単一トランザクションにまとめる受入本体を実装し、捕捉から受入までの通しテストを追加した。

### 実装

- `crates/mederium-desktop/src/generation2/observation_backup_accept.rs`
  - `BACKUP_FILES`: 捕捉側が書き出す 14 個の論理ファイルと `BackupKind` の閉じた一覧（`definition/*`・`observation/*`・`memory/*`・`accounting/*`）。
  - `verify_manifest_payloads(manifest, payloads)`: manifest の宣言と payload の件数一致、既知パス・種別の一致、各ファイルの bytes・sha256・非空行件数（records）の一致を確認し、違反は `Error::InvalidInput`。
  - `decode_backup_file<T>(payloads, path)`: JSON 行を型付きレコードへ復号する。捕捉側は空のファイルを書き出さないため、存在しないファイルは空の列として扱う。
  - `Generation2Store::accept_observation_backup(&self, manifest, payloads, operation, scope, name, new_id) -> Result<Receipt, Error>`:
    - manifest・payload を検証・復号したあと、単一の `BEGIN IMMEDIATE` トランザクションで次を順に実行する。
      1. 既受入の照合（`observation_backup_prior_acceptance_in`）。同一 operation の再送、同一 package ID の再取込は既存 receipt を返して終了し、内容・元ストアの不一致は `Error::Conflict`。
      2. 停止境界と確認済みスコープの再照合（`check_acceptance_boundary` → `world_set_storage::check_boundary`）。
      3. 定義の復元（`restore_definitions_in`）→ 受入 receipt の INSERT（profile origin・記憶・参考会計の外部キー先）→ ターン → 場状態 → 住人状態 → 公開イベント → 公開待ち → 本人記憶 → 参考会計の順に復元。
      4. commit 後に `Receipt`（package_id・world_id・selected_place_id・world_name・deleted）を返す。
    - 途中失敗はトランザクション破棄で全変更を巻き戻し、receipt も世界も残さない。
    - 既受入の再送・再取込は、境界やスコープが満たされていなくても既存 receipt を返す（`accept_world_set` と同じ扱い）。
  - 記憶の `origin`（元 store/world/place/resident/turn の UUID と event の UUID）は、設計の「元ストア・元履歴の出典は不透明な記録として保持し、新しい送信枠や既存台帳の外部キーにしない」に従い、捕捉値のまま不透明な出典として保存する。イベントの新ローカル ID への張替えは行わないため、`restore_public_events_in` が返す旧→新イベント ID 対応表は現時点で使っていない（将来の張替え要否はレビュー論点）。

### テスト

- `accept_observation_backup_restores_captured_world_and_replays_receipt`
  - 合成世界（2 場・現役住人 1・退役話者 1・Provisional 記憶特性・4 ターン（spoken/silent/interrupted/silent）・Place 公開イベント 2・適用済み公開待ち 1・参考会計 1 期間 1 精算）を `capture_observation_backup` で捕捉し、`read_backup` を経て `accept_observation_backup` へ渡す通し確認。
  - 新しい世界・場・住人が別ローカル ID で作られ、退役話者は `agents` に作られない。新世界は `singleton=NULL` で、元の選択中世界・選択場は変わらない。
  - ターン 4 件は場内位置 1〜4・昇順の新しいローカル番号で元の観察順を保ち、`snapshot` は `worldId` と `placeId` の 2 項目だけ、`participant_ids` は新住人 ID のみ、`terminal_result` は `restart` を含み `proposalHash` を含まない。
  - 公開イベント 2 件は新しいターン・住人へ対応し、`visibility='Place'`。公開待ち 1 件は新しい選択場へ 1 件だけ結び付き、`management_receipt_scopes` は新しい世界にだけ結び付く。
  - 本人記憶は `observation_backup_remembered_memory` に新住人で 1 件保存され、`resident_memory_cursors.high_water=4`、`memory_heads` なし（`head_present=false`）を保つ。
  - 参考会計は新世界に settings/periods/settlements が 1 件ずつ保存され、現行の `world_token_settings` / `world_token_periods` は新世界に作られない。
  - 同一 operation の再送（scope・name なしでも）と別 operation の同一ファイル再取込は既存 receipt を返し、世界も receipt も増やさない。
  - 同じ package ID で `committedAt` だけ変えた捕捉は、新 operation でも同一 operation でも `Error::Conflict` となり、receipt・世界を増やさない。
- `accept_observation_backup_rejects_broken_archive_scope_and_boundary_without_writing`
  - payload の改変（sha256 不一致）と欠落（件数不一致）は `Error::InvalidInput`。
  - checkpoint が `Paused` のままだと `Error::GateClosed`。版が古いスコープは `Error::Conflict`。いずれも世界・receipt を増やさない。
  - `Stopped` かつ整合するスコープで受入でき、`name` 未指定なら捕捉した世界名「合成の世界」を使う。

### 検証

- `cargo test -p mederium-desktop --lib observation_backup`: **34 passed / 0 failed**（コンテナ 9、捕捉 5、受入 20）。
  - 追加 2 件を含む実行で、未コミットだった `accept_observation_backup` と補助関数の dead_code 警告は解消した。

### 残課題

- Native 入口・Tauri IPC・通常 UI の配線は引き続きこの責務に含まれない（未着手）。
- 受入後の新予算の作成、明示再開 gate の確認、新ターンの開始は既存機能側の責務で未検証。
- 記憶出典 UUID をそのまま保持する方針の妥当性（イベント・ターン・場の新ローカル ID への張替えが本人投影や将来の観察仲間参照で問題にならないか）は独立レビューの論点として残す。
- 独立レビュー、負荷測定、実機確認、#227 統合後の合同回帰は未実施。
