# Issue #258 残作業（入出力・UI 接続）進捗メモ

2026-12-29 時点、ブランチ `codex/issue-258-observation-backup`。

## 前提として確認した事実

- 受入本体 `Generation2Store::accept_observation_backup` は実装済み（`crates/mederium-desktop/src/generation2/observation_backup_accept.rs`、版 `3fef588390d799a327e84fcd65d9282061a3f4da22e5e5460fc4b85aac36b68c`、1574 行〜）。
- 捕捉本体 `capture_observation_backup` も実装済み（`observation_backup_capture.rs`）。
- 未着手だったのは Native 入口・Tauri IPC・通常 UI の配線（`docs/verification/issue-258/OBSERVATION_BACKUP_ACCEPTANCE.md` の残課題と一致）。
- 同種の既存配線は `world_set_files.rs` + `world_set/native.rs` + `resource_driver/operations/world_set.rs` + `ui/src/WorldSetFiles.tsx`。

## 今回の変更

### Rust（Native 入口）

- `observation_backup.rs`: `format_hint` を追加（別種別 ZIP の案内コードを先頭 manifest だけで判定）、`native` サブモジュール宣言。
- `observation_backup/native.rs`（新規）: `ObservationBackupFiles<C, D>`。
  - `preview_export` / `export` / `preview_import` / `accept` / `cancel`。
  - プレビューは単一有効 5 分、`world_set` と同じ `OperationContext`・`ExportGuard` の作法を踏襲。
  - 本文は通常 IPC へ返さず、名前・件数・保存時点だけを返す。
  - 選択パスの再読込で内容を差し替えず、プレビュー時の manifest と payload を保持して受入。
- `resource_driver/operations/observation_backup.rs`（新規）: `capture_observation_backup` / `inspect_observation_backup` / `accept_observation_backup` / `observation_backup_now_utc`。既存の `lease()`・`require_stopped`・`check_context` を再利用。
- `generation2/observation_backup_accept.rs`: `preview_contents`（本文を返さない範囲情報）、`observation_backup_operation_receipt`、`observation_backup_same_world_name` を追加。
- `resident_portability/dialogs.rs`: `Selection::OpenObservationBackup` / `SaveObservationBackup` を追加（拡張子 `.mederium-observation-backup.zip`、既定ファイル名に世界名を含めない）。

### Rust（IPC）

- `application/observation_backup_files.rs`（新規）: 5 コマンド。
  - `preview_observation_backup_export` / `export_observation_backup` / `preview_observation_backup_import` / `cancel_observation_backup_preview` / `accept_observation_backup`。
  - 公開エラーコード: `ObservationBackupPreviewExpired` / `ObservationBackupTooLarge` / `ObservationBackupWorldSetFile` / `ObservationBackupResidentFile` / `UnsupportedObservationBackup`。
- `application.rs`: `ApplicationService` に `observation_backups` を追加し、`with_commands` とスナップショット（`observation_backup_available`）へ接続。
- `build.rs`: Tauri のコマンド許可リストへ 5 コマンドを追加。
- `tauri.conf.json` / `scripts/check_product.py`: 対応する `allow-*` 権限 5 件を追加。
- `application/resource_registry_tests.rs`・`application/resident_files.rs`・`application/tray/windows_test.rs`・`windows_test/retry.rs`・`tests/support/startup_lifecycle.rs`: `ApplicationService` 初期化へ `observation_backups` を追加。

### UI

- `ui/src/resourceApplication.ts`: `ObservationBackupPreview` / `ObservationBackupReceipt` / `ObservationBackups`、`Snapshot.observationBackupAvailable`、`ResourceApplicationService.observationBackups`。
- `ui/src/platform/resourceTauri.ts`: `observation_backup_*` の RPC を追加し、`snapshot()` の可否フラグで有効化。
- `ui/src/ObservationBackupFiles.tsx`（新規）: `ObservationBackupExport` / `ObservationBackupImport`。保存・復元・取消・同名・復元済み receipt の表示、新世界名の入力。
- `ui/src/ResourceManagement.tsx`: 箱庭画面に復元パネル、世界詳細に書き出しパネルを追加。既存の `WorldSetImport` の開く処理は `openImportedWorld` に共通化。

## 未検証・次の作業

- Rust テストビルドの確認と、既存 `observation_backup` テスト（受入 30 件前後）の回帰。
- 新規 Native 入口のテスト（プレビュー期限・取消・スコープ変更・差し替え・再送）。
- UI の型チェック・ユニットテスト（`node --test`）と E2E フィクスチャ `world-sets` 相当の観察バックアップ場面追加。
- `scripts/check_docs.py` / `scripts/check_product.py` の実行と、検証記録の追記。

## 検証結果（2026-12-29）

- `cargo test -p mederium-desktop --lib observation_backup`: **36 passed / 0 failed**（コンテナ 9、捕捉 5、受入 16、Native 入口 2 — レポート上の内訳、実測 36 件）。
  - 追加 `native_flow_saves_captured_observation_and_restores_new_world_once`: 保存→ファイル→復元プレビュー→受入→再起動後の再送で既存 receipt。選択中世界が変わらないこと、プレビュー JSON に本文やパスが含まれないこと（`text` 無）を確認。
  - 追加 `native_preview_expires_cancels_and_rejects_other_file_kinds`: ワールドセット ZIP の案内コード `ObservationBackupWorldSetFile`、プレビュー期限切れ、取消しのいずれでも出力ファイルが作られず受入されないこと。
- `cargo check -p mederium-desktop --features app-shell`: 成功（IPC アダプタが型検査を通る）。
- `npm test`（`tsc -p tsconfig.test.json` + `node --test ui/tests/*.test.mjs`）: **71 passed / 0 failed**。
  - 追加: `observation backup IPC carries the reviewed scope and no plaintext body`、`observation backup stays unavailable when the snapshot closes the entry`。
- `python -B scripts/check_product.py`: PASS（IPC 権限一覧と Tauri コマンド一覧の一致を確認）。
- `python -B scripts/check_docs.py`: PASS（Markdown 414 件）。
- Prettier: 新規ファイルと編集ファイルにかけて整形済み。

## 未確認・残り

- 通常 UI の E2E（Playwright）おける観察バックアップ場面は未追加。`ui/tests/fixtures/resource-ui.html` の `world-sets` 場面に相当する `observation-backups` 場面と `ui/tests/e2e/resource-app.spec.mjs` のシナリオが必要。
- Windows 実機での通常版 UI 操作（ファイル選択ダイアログ、鍵なしの平文 ZIP 仕様、同名・復元済み表示、取消し、容量超過直前・超過）は未実施。
- 独立レビューは未実施。
- 保存した観察バックアップを別環境へ持ち出す検証（AC2 の運搬・再開・送信 0）は Fake の範囲で既存受入テストが担当し、Native 入口経由の通しは上記 1 件のみ確認。

## 全体回帰の現状（2026-12-29、未解消の既知事項）

> 2026-12-30 に main をマージしたあと再実行して切り分け、この節のスタックオーバーフローは現状と合わなくなった。詳細は末尾の「main とのマージ後の再実行と記録の更新（2026-12-30）」を参照。以下の記述は当時の記録として残す。

- `cargo test -p mederium-desktop --lib` は実行途中で `local_evaluation::selected::multi::tests::comparison_does_not_handoff_a_valid_response_without_usage` がスタックオーバーフロー（exit code `0xc00000fd`）で終了し、全件の完走にはならなかった。
- 同テストは単体実行（`cargo test -p mederium-desktop --lib comparison_does_not_handoff_a_valid_response_without_usage`）でも同じ終了コードで落ちる。今回の変更は `local_evaluation` に一切触れておらず、`observation_backup` 関連の 36 件は同じビルドで全件成功している。
- この原因の調査・修正は今回の依頼範囲外かつ未着手だった。回帰確認としては、変更対象を含む `observation_backup` 36 件の成功と、`cargo check --features app-shell`・`npm test` 71 件・`check_product.py`・`check_docs.py` の成功を根拠とする。
- 関連して確認した警告: `cargo test` のビルドで `observation_backup_operation_receipt`・`observation_backup_same_world_name`・`preview_contents`・`BackupContents` などが `dead_code` 警告になる。これらは `app-shell` 有効時（`application/observation_backup_files.rs` と `observation_backup/native.rs`）から使われ、test ビルドには `application` が含まれないため。テストビルド時の警告として未解消。

## 配線の再検証とソース単位の評価（2026-12-29 追加）

配線コミット `09d9e19` 時点のツリーを改めて確認し、サービス配線・コマンド登録・権限・ビルド設定・初期化フィクスチャをソース単位で評価した。

| 対象 | 確認内容 | 評価 |
| --- | --- | --- |
| `crates/mederium-desktop/src/application/observation_backup_files.rs` | 5 コマンド（preview/export/import/cancel/accept）。`available()` が `resident_files_enabled` で閉じ、`ExportGuard` を preview/export で取得、`FileError` を公開コードへ変換。 | 接続済み |
| `crates/mederium-desktop/src/application.rs` | 47 行 `mod observation_backup_files;`、57 行フィールド、82/428 行スナップショット `observation_backup_available`、1417/1441/1555 行の 3 箇所で初期化、1659-1663 行で 5 コマンド登録。 | 接続済み |
| `crates/mederium-desktop/build.rs` | 104-108 行の Tauri コマンド許可一覧へ 5 コマンド。 | 接続済み |
| `crates/mederium-desktop/tauri.conf.json` | 75-79 行の `allow-*` 権限 5 件。 | 接続済み |
| `scripts/check_product.py` | 34-35 行の期待権限集合に 5 件。`cargo` 側の登録一覧および `tauri.conf.json` と一致。 | 一致（PASS） |
| 初期化フィクスチャ（8 箇所） | `application/resident_files.rs` 487、`application/resource_registry_tests.rs` 123/545/857/1033/1215、`application/tray/windows_test.rs` 206、`application/tray/windows_test/retry.rs` 95、`tests/support/startup_lifecycle.rs` 83。`ApplicationService {` の全 12 生成箇所に対応し、未更新箇所なし。 | 必要箇所のみ対応 |

### 再検証結果（2026-12-29）

- `cargo check -p mederium-desktop --features app-shell`: 成功。警告 1 件 `generation2/observation_backup_capture.rs:44` の `Capture.manifest` 未使用（app-shell ビルドでも読まれない）。
- `cargo test -p mederium-desktop --lib observation_backup`: **36 passed / 0 failed**。
- `npm test`: **71 passed / 0 failed**。
- `npm run build`: 成功（`dist` 生成）。
- `python -B scripts/check_product.py` / `scripts/check_docs.py`: ともに PASS。
- `cargo test -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tests --locked`: 8 件中 6 件成功。その後 `tokio-rt-worker` でスタックオーバーフロー（`0xc00000fd`）が発生。
  - 残り 2 件 `application::tests::comparison_ipc_rejects_stale_contract_and_route_and_stops_at_handoff` と `application::tests::selected_evaluation_ipc_requires_confirmation_and_runs_only_the_mock` はそれぞれ単体実行でも同じ終了コードで落ちる。既知の `local_evaluation` 系スタックオーバーフローと同じ挙動であり、配線起因ではない。
  - 2026-12-30 の main マージ後は `application::tests` が 5 件構成になり、上記 2 件も含めて再現は確認されていない（末尾の節を参照）。

### 環境上の前提（コード欠陥ではない）

- `dist` が無い状態で `--features app-shell` のテストビルドを行うと、`tauri::generate_context!()` が `frontendDist` `../../dist` 未存在で proc macro panic する。`npm run build` 後は解消する。
- `tauri/test` フィーチャーが無い素のテストビルドでは `tauri::test` 未解決でコンパイルできない。正規手順は `scripts/local_ci.ps1` の `--features app-shell,custom-protocol,tauri/test`。

### 残る清掃候補

- `generation2/observation_backup_capture.rs:44` の `Capture.manifest` は app-shell ビルドでも参照されないため、削除または利用の要否を判断する。

## アダプター契約の突き合わせ（2026-12-29）

対象: `ui/src/platform/resourceTauri.ts`、`ui/src/resourceApplication.ts`、`ui/tests/resource-platform.test.mjs`。

### 型・引数・結果の一致

| UI 契約 | Native / IPC | 判定 |
| --- | --- | --- |
| `ObservationBackupPreview.id` | `Preview.id: Uuid`（`observation_backup/native.rs` 32 行） | 一致（文字列として受信） |
| `version` / `committedAt` / `worldName` / `placeNames` / `residentNames` / `periodCount` / `sameName` / `existing` | `Preview` の `serde(rename_all = "camelCase")` 列（31-41 行） | 一致 |
| `ObservationBackupReceipt.packageId` / `worldId` / `selectedPlaceId` / `worldName` / `deleted` | `observation_backup_accept::Receipt`（30-36 行、camelCase） | 一致 |
| `previewImport` の `null` 戻り | `preview_observation_backup_import -> Result<Option<Preview>, String>` | 一致（キャンセルは `null`） |
| `save` の真偽 | `export_observation_backup -> Result<bool, String>` | 一致 |
| 引数名 | `scope` / `operationContext` / `previewId` / `name`（`application/observation_backup_files.rs` の `Target` / `PreviewId` / `Accept`、`deny_unknown_fields`） | 一致。余計な項目なし |
| 可否フラグ | `snapshot.observationBackupAvailable` が false なら `observationBackups` は `undefined`（`resourceTauri.ts` 294-296 行） | world-set と同じ作法 |

### エラー変換

- 変換は行わず、Native の文字列コードをそのまま返す（`this.call` の素通し）。画面側は `ui/src/ObservationBackupFiles.tsx` の `errorMessage` が `ObservationBackupWorldSetFile` / `ObservationBackupResidentFile` / `UnsupportedObservationBackup` / `ObservationBackupTooLarge` / `ObservationBackupPreviewExpired` / `GateClosed` / `Conflict` / `AccountingReviewRequired` / `InvalidInput` を個別に訳し、既定へ落とす。
- 根拠となる生成元: `observation_backup_files.rs` の `public_error`（`Expired` → `ObservationBackupPreviewExpired`、`TooLarge` → `ObservationBackupTooLarge`、`Format(code)` → そのまま、ドメインは `application.rs` の `safe`）。`safe` は `AccountingReviewRequired` / `GateClosed` / `Conflict` / `InvalidInput` を返し、既定は `Storage`。
- `format_hint` の返す3コード（`observation_backup.rs` 255-257 行）は `Format(code)` 経由で文字列になるため、画面の分岐と名称が一致する。
- `ObservationBackupPreviewExpired` は Rust 側に同名の文字列があり、`Error` へは戻らない。よって画面の `GateClosed` 併記と同じ扱いで問題ない。
- ZIP 破損時は `format_hint` が `None` を返すため、ドメインエラー（多くは `InvalidInput`）へ落ちる。画面は `InvalidInput` の文言に落ちることを確認した。
- 例外は `accept` 失敗後に `Storage` だけ preview を残す分岐（`ObservationBackupFiles.tsx` の catch）。Native の既定エラー `Storage` と一致している。

### テスト

- 既存: 「observation backup IPC carries the reviewed scope and no plaintext body」「observation backup stays unavailable when the snapshot closes the entry」で5コマンドの引数と可否フラグを確認。
- 追加: 「observation backup keeps a cancelled import empty and returns native error codes unchanged」で `previewImport(null)` の `null` 結果、`accept` の `name: null`、`AccountingReviewRequired` の素通しを確認。
- 実行結果: `npm test`（`tsc -p tsconfig.test.json` + `node --test`）は **72 passed / 0 failed**。

### この工程で見つけた残課題

- 前回記録のまま: `Capture.manifest` の未使用警告、受入トランザクション内の期限・文脈再確認（認可閉包）、Playwright の `observation-backups` E2E 場面、Windows 実機のダイアログ操作、独立レビュー、`local_evaluation` 系のスタックオーバーフロー切り分け（2026-12-30 に現行構成の対象から外れた。原因解消の実測はない。末尾の節を参照）。
- 新規: なし。アダプター層の契約は Native と一致していて、追加修正は不要だった。

## 観察バックアップ E2E 場面の追加（2026-12-29）

`world-sets` の既存 E2E を写す形で、`observation-backups` 場面とシナリオを追加した。

### 変更

- `ui/tests/fixtures/resource-ui.html`
  - `scene === "observation-backups"` を追加: `snapshot.observationBackupAvailable = true`、`lifecycle = "Stopped"`、`runIntent = false`、`observationWorlds` に現在の世界を登録。
  - `window.observationBackupCalls`（呼び出し記録）と `window.observationBackupFixture`（`hold(command)` / `finish(command, fail)` のゲート。`garden-actions` の `gardenActions` と同じ形）を公開。
  - `nativeCall` に 6 コマンドを追加: `preview_observation_backup_export` / `preview_observation_backup_import`（`backup-preview-N` の id、`committedAt`・`worldName`・`placeNames`・`residentNames`・`periodCount: 2`・`sameName`・`existing`）、`cancel_observation_backup_preview`、`export_observation_backup`（`true`）、`accept_observation_backup`（`args.name` 必須、`restored-world-1` を `observationWorlds` へ追加し `packageId` 付き receipt を返す。2 回目以降は同じ receipt を返す）、`select_observation_scope`（選択先の世界・場を `snapshot.catalog` へ反映）。
  - 初回レンダー後の操作対象シーン一覧へ `observation-backups` を追加。
- `ui/tests/e2e/resource-app.spec.mjs`
  - `observation backup previews, shows busy and errors, and restores without switching the current scope` を追加。

### シナリオで確認した流れ

1. 箱庭画面の「観察状態をバックアップ」→「書き出す構成を確認」で `観察状態 v1`・`参考の利用期間: 2 件` が表示され、`export_observation_backup` も `preview_world_set_export` も未呼び出し。
2. 「保存先を選ぶ」でダイアログが閉じ、`export_observation_backup` が 1 回呼ばれる。
3. 「観察状態を復元する」→「ファイルを選ぶ」で同名注記が出て、閉じると `cancel_observation_backup_preview` が呼ばれ `accept_observation_backup` は 0 回。
4. 受入をゲートで止め、処理中は「新しい世界として復元する」と世界名入力が無効になることを確認。ゲートを `Conflict` で失敗させると、ダイアログに「競合しました」の alert が出て「ファイルを選ぶ」へ戻り、「「復元した世界」を開く」ボタンは出ない。
5. 再試行して受入成功。ダイアログが閉じ、世界選択の値は現在の世界のまま、`select_observation_scope` は未呼び出し。
6. 再度プレビューすると「復元済みです」と「復元済みの世界を開く」が出る。閉じたうえで「「復元した世界」を開く」を押すと世界選択が `restored-world-1` に変わり、`select_observation_scope` が 1 回だけ呼ばれる。
7. 外部オリジンへのリクエストが 0 件。

### 検証結果

- `npx prettier --write ui/tests/fixtures/resource-ui.html ui/tests/e2e/resource-app.spec.mjs`: 成功。
- フィクスチャの `<script type="module">` 本文を抽出して `node --check`: 構文エラーなし。
- `node --check ui/tests/e2e/resource-app.spec.mjs`: 構文エラーなし。
- `npm test`（`tsc -p tsconfig.test.json` + `node --test`）: **72 passed / 0 failed**（既存範囲は変化なし）。
- Playwright 実行: **成功**。`npm ci` で worktree に依存を入れ、プリインストール済みの Chrome を使う `MEDERIUM_PLAYWRIGHT_CHANNEL=chrome` で実行した。
  - `npx playwright test ui/tests/e2e/resource-app.spec.mjs -g "observation backup previews" --reporter=line`: **1 passed (3.5s)**。
  - `npx playwright test ui/tests/e2e/resource-app.spec.mjs --reporter=line`: **38 passed (46.2s)**。既存の `world-sets` 場面を含む回帰も全件成功。
  - 既定の chromium 実行は `chromium_headless_shell-1260` が未導入のため起動できず、環境側の制約。ブラウザ本体は追加ダウンロードしていない。

### 残課題（更新）

- `Capture.manifest` の未使用警告、受入トランザクション内の認可閉包、Windows 実機のダイアログ操作、独立レビュー、`local_evaluation` 系のスタックオーバーフロー切り分け（2026-12-30 に現行構成の対象から外れた。原因解消の実測はない。末尾の節を参照）。

## Native 往復・空データ・失敗時非反映の対象テスト確認（2026-12-29）

既存の合成世界フィクスチャと `observation_backup` 関連テストだけで往復・空データ・非反映を確認した。新規テストは追加していない。

### 合成世界フィクスチャ

- `generation2/observation_backup_accept/tests.rs:11-41` の `world()`：メモリ DB に世界「合成の世界」（`WORLD-BODY`、間隔 7）と場「広場」（`PLACE-BODY`）を1件ずつ作り、住人とターンは作らない。
- `observation_backup_native_tests.rs:49-88` の `world()`：ファイル DB に同じ構成（間隔 5）を作り、`worlds`・`places` の版を読んで `Scope` を返す。こちらも住人とターンを持たない。Native 入口の往復テストはこの最小世界をそのまま使うため、前回「既存テストが見当たらない」と記録した住人0件・ターン0件の capture から accept までの通しは、Native テストの実行で成立している。

### 書き出しから復元までの往復

`observation_backup_native_tests.rs:119-193` の `native_flow_saves_captured_observation_and_restores_new_world_once` が、プレビューの版・世界名・場名・UTC 終端、`export` が返す真偽、保存ファイルの `read_backup` と `manifest.scope`、停止状態へ整えた後の `preview_import`（`sameName=true`、`existing=null`、本文 `text` なし）、`accept` が新しい世界 ID と選択場 ID を返すこと、選択中世界が元のままであること、再起動後の再送が同じ receipt を返すことまで確認している。

空データ側の契約は受入テストが担う。`observation_backup_capture.rs:443-450` の `Files::add` はレコード0件なら何も書かない。受入側では `restore_resident_memory_accepts_absent_head_without_memory_head_row`（`tests.rs:2027`）が記憶 head 不在で `memory_heads` 行を作らず `high_water=0` になることを、`restore_reference_accounting_keeps_history_owned_by_new_world`（`tests.rs:2184`）が参考会計を新世界の履歴へ写すことを確認している（詳細は前回記録のとおり）。

### 取消と失敗時の非反映

- `observation_backup_native_tests.rs:195-235` の `native_preview_expires_cancels_and_rejects_other_file_kinds`：ワールドセット形式の ZIP は `FileError::Format("ObservationBackupWorldSetFile")` で拒否し、期限切れ・取消し後の `export` は `FileError::Expired` になり、出力ファイルは作られない。
- `generation2/observation_backup_accept/tests.rs:2959-3093` の `accept_observation_backup_rejects_broken_archive_scope_and_boundary_without_writing`：payload の改変・欠落は `InvalidInput`、`Paused` の境界は `GateClosed`、版がずれたスコープは `Conflict` で、いずれも書込み前に拒否され、受入前の `worlds=1`・`observation_backup_receipts=0` を確認したうえで、境界とスコープが揃った1回だけが世界を2件目へ増やし receipt を1件にする。
- `tests.rs:239-321` の `acceptance_boundary_rechecks_stopped_state_revisions_and_scope`：`Paused` と `run_intent=1`、未確定ターンは `GateClosed`、選択中世界があるのにスコープ未指定は `Conflict`、版の不一致は `Conflict`、`Stopped` かつ `run_intent=0` で `Ok(())` になる。
- `resource_driver/operations/observation_backup.rs:79-103` の `accept_observation_backup` は、リース取得・状態ロック・`require_stopped`・`check_context`・期限判定を `store.accept_observation_backup` の呼び出し前に並べる。トランザクション内の再確認は無く、前回記録の認可閉包の指摘と一致する。

### 実行したコマンドと結果

| コマンド | 結果 |
| --- | --- |
| `git branch --show-current` / `git status --short` | `codex/issue-258-observation-backup`、作業ツリーに変更なし |
| `cargo test -p mederium-desktop --lib observation_backup --quiet` | **36 passed; 0 failed; 510 filtered out**（9.68s）、exit 0 |
| `python -B scripts/check_product.py` | PASS、exit 0 |

### 環境上の制約

PowerShell 5.1 で `cargo test ... 2>&1 | Out-File` に流すと、cargo の stderr（`Finished test profile` など）を `NativeCommandError` として終了コード 1 で返し、ログファイルも空になる。cargo はリダイレクトせず直接実行し、結果を標準出力で受ける必要がある。

## 主要操作と回帰の確認（2026-12-29）

観測バックアップの主要操作と既存操作の回帰を、同じ1回の Playwright 実行で確認し、変更箇所単位の差分も見直した。

### 実行した検証

| 検証 | 結果 |
| --- | --- |
| `git status --short` / `git branch --show-current` | `codex/issue-258-observation-backup`、作業ツリーに変更なし、HEAD は `c34d93d` |
| `npm test`（`tsc -p tsconfig.test.json` + `node --test`） | **72 passed / 0 failed** |
| `cargo test -p mederium-desktop --lib observation_backup --quiet` | **36 passed; 0 failed; 510 filtered out**（9.73s）、exit 0 |
| `MEDERIUM_PLAYWRIGHT_CHANNEL=chrome npx playwright test resource-app.spec.mjs --reporter=line` | **38 passed (47.0s)** |
| `python -B scripts/check_docs.py` | PASS（Markdown 415 件） |
| `python -B scripts/check_product.py` | PASS |

E2E の 38 件には、観測バックアップの新規シナリオ（反復番号 37 `observation backup previews, shows busy and errors, and restores without switching the current scope`）と、既存の world-set 場面（反復番号 36 `world set confirms export and new-world import without changing the current scope`）が同じ実行に含まれる。ほかに `resident files copy only after explicit registration and keep the source card`・`resident definition v1 still supports confirmation, cancellation, and receipt replay` も通過している。

### 変更箇所単位の最終差分

base `d6f25175aa2bc5dd73439a868dd577d55c0851ee` から HEAD までが 46 ファイル、追加 10390 行、削除 28 行。内訳は次のとおり。

- **UI の型とアダプター**: `ui/src/resourceApplication.ts` に `ObservationBackupReceipt`・`ObservationBackupPreview`・`ObservationBackups` と `Snapshot.observationBackupAvailable` を追加。`ui/src/platform/resourceTauri.ts` の `TauriResourceAdapter` は5コマンドを `this.call` で呼び、`observationBackupAvailable` が false のとき `observationBackups` を `undefined` にする。world-set と同じ作法。
- **UI の画面**: `ui/src/ObservationBackupFiles.tsx` を新規追加。`ui/src/ResourceManagement.tsx` は world-set の `openWorld` を `openImportedWorld` として切り出し、観測バックアップの書き出しと取込みを `worldSetDisabled` と同じ判定で差し込む。
- **Rust の配線**: `application/observation_backup_files.rs` を新規追加し、`application.rs` のコマンド登録に5コマンドを追加。`build.rs` の許可一覧、`tauri.conf.json` の権限、`scripts/check_product.py` の期待集合も5件ずつ揃う。
- **Native 層**: `observation_backup.rs`、`observation_backup/native.rs`、`resource_driver/operations/observation_backup.rs`、`generation2/observation_backup_capture.rs`、`generation2/observation_backup_accept.rs` を中心に実装。`resident_portability/dialogs.rs` に `OpenObservationBackup` / `SaveObservationBackup` を追加。
- **テスト**: `observation_backup_accept/tests.rs`・`observation_backup_capture/tests.rs`・`observation_backup_native_tests.rs`・`ui/tests/resource-platform.test.mjs`・`ui/tests/e2e/resource-app.spec.mjs`・`ui/tests/fixtures/resource-ui.html`。
- **記録**: `docs/design/OBSERVATION_BACKUP.md`、`docs/verification/issue-258/` の各文書、`docs/design/EXPORT_FORMAT.md`、`docs/product/OPEN_ISSUES.md`、`docs/README.md`。

### 未解決点

1. ~~`generation2/observation_backup_capture.rs:44` の `Capture.manifest` は未使用警告のまま~~ → 解消（下記「残 3 件の対応」）。
2. ~~受入トランザクション内の期限・文脈再確認（認可閉包）が未対応~~ → 解消（同）。
3. ~~形式ヒントの厳密さが world-set と非対称~~ → 解消（同）。
4. Windows 実機でのダイアログ操作と鍵まわりの実操作は未確認。
5. 独立レビューは未実施。
6. ~~`local_evaluation` 系のスタックオーバーフローは切り分け未完了。~~ → 現行構成の対象から外れた（2026-12-30 の main マージで評価コマンドが削除され、旧テストは `--lib` から外れた。原因解消の実測はない。末尾の節を参照）。

## 残 3 件の対応（2026-12-29）

### 1. 受入トランザクション内の認可閉包

- `Generation2Store::accept_observation_backup` に `authorize: impl Fn() -> Result<(), Error> + Send` を追加し、`BEGIN IMMEDIATE` の内部で `check_acceptance_boundary` の直後と `tx.commit()` の直前に 2 回呼ぶようにした（world-set の `accept_world_set` と同じ作法）。
- 既受入の再送・再取込の判定は従来どおり `check_acceptance_boundary` と `authorize` より前にあるため、受入済みの再送は期限切れ後でも既存 receipt を返す挙動を保つ。
- `resource_driver/operations/observation_backup.rs` の `accept_observation_backup` は、これまでトランザクション開始前に並べていた期限判定（`world_set_now() >= expires`）と `check_context(context, &lease)` を閉包として渡すようにした。事前の `require_stopped`・`check_context`・期限判定は残している。
- 追加テスト `accept_observation_backup_authorize_runs_before_writes_and_before_commit`（`observation_backup_accept/tests.rs`）: 1 回目は通し 2 回目で `GateClosed` を返す閉包を渡すと、呼び出し回数が 2 で `GateClosed` になり、`worlds=1`・`observation_backup_receipts=0` のまま巻き戻ることを確認。続けて受入済みにした後の再送では、常に `Err(GateClosed)` を返す閉包でも既存 receipt が返ることも確認した。

### 2. `Capture.manifest` の未使用警告

- `generation2/observation_backup_capture.rs` の `Capture` から `manifest` フィールドと未使用の `BackupManifest` import を削除した。`manifest` は `build_backup` に渡すためだけに使われており、外へ返す必要がなかった。
- `observation_backup_capture/tests.rs` は `capture.manifest` を読まず、`read_backup(&capture.bytes)` の結果で `format`・`scope`・`source` を確認する形へ変更した。
- `cargo check -p mederium-desktop --features app-shell` は警告 0 件で成功。

### 3. 形式ヒントの厳密さ

- `observation_backup.rs` の `format_hint` に、world-set の `format_hint` と同じ事前検査を追加した: 22 バイト以上の EOCD、`PK\x05\x06\0\0\0\0` 署名、件数 1..=4097、中央ディレクトリ長 `<= count * (46 + MAX_PATH)`、`central_offset + central_size + 22 == bytes.len()`、`bytes.len() <= MAX_BACKUP_BYTES`。いずれかに反すれば `None`（案内コードを返さずドメインエラーへ落とす）。
- 追加テスト `format_hint_checks_end_records_and_classifies_other_kinds`（`observation_backup.rs` の `mod tests`）: 正常な観察バックアップは `None`、EOCD の件数・中央ディレクトリ長・オフセットを壊した ZIP と切り詰め・上限超過は `None`、world-set / resident / 未知形式はそれぞれの案内コードを返すことを確認。

### 実行した検証（残 3 件の対応後）

| 検証 | 結果 |
| --- | --- |
| `cargo check -p mederium-desktop --features app-shell` | 成功（警告 0 件） |
| `cargo test -p mederium-desktop --lib observation_backup` | **38 passed / 0 failed**（既存 36 + 追加 2） |
| `npm test` | **72 passed / 0 failed** |
| `python scripts/check_product.py` | PASS |
| `python scripts/check_docs.py` | PASS |

PowerShell 5.1 では `cargo ... 2>&1 | Select-Object` のように stderr をパイプへ流すと `NativeCommandError` で終了コード 1 になるため、cargo は直接実行して標準出力で受けた。

## main とのマージ後の再実行と記録の更新（2026-12-30）

`origin/main` をマージしたコミット `c5d6f96` の後、落ちていたテストを再実行して切り分けた。上の各節にあるスタックオーバーフロー関連の記述は、この時点の現状と合わなくなっている。

### 再実行の結果

```powershell
cargo test --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tests -- --test-threads=1
```

- 結果: **5 passed; 0 failed**（`finished in 0.74s`、exit 0）。

### 落ちていたテストと原因

- 落ちていたのは `application::tests::actual_registry_uses_resource_context_and_closes_retired_and_remote_commands`（`src/application/resource_registry_tests.rs`）。
- 期待は「削除済みコマンド `local_evaluation_status` が拒否されること」だったが、実際は `local_evaluation_status not allowed. Permissions associated with this command: allow-local-evaluation-status` が返っていた。「コマンドが無い」ではなく「権限が足りない」という別のメッセージになっていた状態。
- 原因は、git 管理外の Tauri 自動生成フォルダ `crates/mederium-desktop/permissions/autogenerated/` に、main 側で削除された評価系コマンドの権限ファイルが前のビルドから残っていたこと。`.gitignore` の19行目で無視されているため `git status` には出ない。
- 対処は同フォルダを削除し、ビルド時に自動で作り直させる形にした。削除後の再実行で 5 件すべて成功し、ソースコードの変更は無い。`git status --short` はクリーンのまま。

### 以前のスタックオーバーフロー記述の扱い

- main のマージで評価コマンド自体が削除された影響で、以前の `application::tests::comparison_ipc_rejects_stale_contract_and_route_and_stops_at_handoff` と `application::tests::selected_evaluation_ipc_requires_confirmation_and_runs_only_the_mock` は現在の `application::tests`（5 件構成）に含まれていない。この 2 件の再現は未確認。
- `local_evaluation::selected::multi::tests::comparison_does_not_handoff_a_valid_response_without_usage` も `--lib` の対象には残っていない（同名の関数が `crates/mederium-desktop/tests/support/multi_fresh.rs` に統合テスト側で残るのみ）。`--lib` 全体の完走はこの記録では再確認していない。
- 以前の節や未解決点にある「解消」は、原因を解消した実測ではなく、現行構成で対象外になったことを指す。旧失敗 2 件と旧 `--lib` テスト 1 件の原因解消は未確認のままである。

## 独立レビュー指摘への対応（2026-12-30）

PR #300 の独立レビュー（HEAD `132cb9cdd624a459bf04a818013c884f7041abf4`、main `67877adfd1f2ebe38054b60f57ea46167054dd9e` の公開差分）の指摘に対する対応をまとめる。

### 高: 保存先と中断時の機密性

- 保存画面（`ui/src/ObservationBackupFiles.tsx`）に、保存の操作を始める前に次を表示するようにした。
  - このバックアップファイルは暗号化されないこと。パスワードや鍵を付けないため、ファイルを読める人は保存した本文を読めること。
  - アクセスを制限したローカルのフォルダへ保存し、共有・同期・クラウドのフォルダを避けること。
  - 保存中にアプリが強制終了すると、保存先と同じフォルダに「.mederium-resident-」で始まり「.tmp」で終わる一時ファイルが、暗号化されない内容のまま残ることがあること。残っていれば削除し、同じフォルダへ次に保存したときに 1 時間より古い一時ファイルは自動で削除されること。
- `resident_portability/files.rs` に `cleanup_stale_staging` を追加し、`publish_checked` が保存のたびに同じディレクトリの `.mederium-resident-*.tmp` のうち 1 時間より古いものだけを削除するようにした。公開済みファイルと新しい一時ファイルは削除しない。
  - 追加テスト `resident_portability::tests::stale_staging_residue_is_removed_without_touching_fresh_or_published_files`: 古い一時ファイルだけが消え、新しい一時ファイルと既存ファイルは残ることを確認。
  - Windows の強制終了テスト（`tests/support/resident_file_interruption.rs`）に、子プロセス停止後に残った一時ファイルが `cleanup_stale_staging` で消え、既存ファイルが変わらないことの確認を追加。
- 保存先のファイル権限は、アプリが ACL を設定するのではなく、OS のフォルダ権限を利用者が管理する前提。画面では「アクセスを制限したローカルのフォルダ」を明示するに留める。設計 `docs/design/OBSERVATION_BACKUP.md` に「初版の保護状態と保存先」を追加し、初版は暗号化しないこと、保存先のアクセス制御は利用者管理、ページング・クラッシュダンプ・侵害済み端末は運用上の別境界であることを記録した。

### 中: 取消と確定の競合

- `observation_backup/native.rs` の `PreviewsState` を `pending` と `running` に分け、`begin` がプレビューを取り出して開始した ID を記録し、`finish` が解除するようにした。
- `cancel` は処理開始後（`running` が同じ ID）なら `FileError::AlreadyStarted` を返す。開始前・完了後は成功する（開始前は保留枠を消し、完了後は対象が無いため何もせず成功する）。
- `preview_import` は処理中（`running` あり）なら `AlreadyStarted` を返す。
- `application/observation_backup_files.rs` は `AlreadyStarted` を `ObservationBackupPreviewAlreadyStarted` に変換し、`ui/src/ObservationBackupFiles.tsx` は「このプレビューは処理を開始済みのため取り消せません。完了を待ってください。」と表示する。
- `world_set::native::FileError` に `AlreadyStarted` を追加し、`application/world_set_files.rs` の網羅マッチを `WorldSetPreviewAlreadyStarted` に対応させた（world-set の取消処理そのものは変更していない）。
- 追加テスト:
  - `observation_backup::native::native_tests::cancel_is_rejected_after_export_starts_and_does_not_prevent_commit`: 保存先選択中の `cancel` が `AlreadyStarted` を返し、そのまま確定が成功し、完了後の `cancel` は成功することを確認。保存結果が `read_backup` で読めることも確認。
  - `observation_backup::native::native_tests::cancel_is_rejected_while_accept_holds_the_started_preview`: 受入がプレビューを取得した状態で `cancel` が `AlreadyStarted` を返し、`finish` 後は成功することを確認。
  - 開始前取消の既存テスト `native_preview_expires_cancels_and_rejects_other_file_kinds` は従来どおり成功。

### 中: 既存 DB と原本の障害時保全

- 追加テスト `generation2::observation_backup_accept::tests::interruption::forced_exit_distinguishes_uncommitted_and_committed_observation_backup_acceptance`（Windows 限定、`#[cfg(windows)]`）: 子プロセスで受入を実行し、`before-commit`（認可閉包の 2 回目の呼出し）で停止した場合は世界 1 件・受入 receipt 0 件、`after-commit` で停止した場合は世界 2 件・受入 receipt 1 件になることを、親が子を強制終了して DB を再オープンして確認。
- 追加テスト `observation_backup::native::native_tests::export_fails_without_leaving_a_partial_file_when_the_destination_is_missing`: 保存先ディレクトリが無い場合に `Error::Storage` となり、部分ファイルも一時ファイルも残さないことを確認。
- 既存 DB の移行は `ResourceLedger::initialize_schema`（`resource_ledger.rs` 526 行〜）が未適用スキーマを単一の `BEGIN IMMEDIATE` トランザクションで順に適用し、末尾の `tx.commit()` で確定する実装であることをコードで確認した。途中失敗・中断は SQLite のトランザクション破棄でロールバックされる。移行途中の強制終了を再現する実測テストは追加しておらず未検証。
- ディスク満杯などの障害注入も未実施。今回確認したのは、保存先ディレクトリ欠落時の失敗と、受入のコミット前後 2 点での強制終了。
- `OBSERVATION_BACKUP_ACCEPTANCE.md` の「強制終了・receipt 書込み失敗は未確認」の記述に、追加テストの結果と残る未確認（ディスク障害・移行中断）を追記した。

### 中: 別環境搬送のゼロ送信

- 追加テスト `observation_backup::native::native_tests::separate_store_restore_restart_and_world_switch_never_draw_for_inference`: 独立した 2 つのストアで、A で保存 → B で取込・受入 → 世界切替（`select_observation_scope`）→ ストア再オープン（再起動相当）までを実行。乱数が呼ばれた回数を数える `NoDraw` を `ResourceDriver` に渡し、draw 0 回、`resource_executions` 0 件、`world_token_settings` / `world_token_periods` 0 件、受入直後の `worlds.singleton` は NULL、場は `Stopped` または `Paused` で `run_intent=0` を確認。
- 確認できた範囲は同一プロセス内の独立ストアと Fake 時計・合成データ。別マシン・別 OS への実搬送、実モデル設定下での明示再開、実 UI からの現地承認は未確認。

### 検証記録の旧評価系の表現修正

- `OBSERVATION_BACKUP_WIRING.md` の `local_evaluation` 系スタックオーバーフローに関する「解消」の表現を「現行構成の対象から外れた（評価コマンドが main のマージで削除され、旧テストは `--lib` から外れた。原因解消の実測はない）」に改めた。以前の節の「解消」が原因解消の実測を指さないことも末尾に注記した。

### 実行した検証

| 検証 | 結果 |
| --- | --- |
| `cargo test --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test observation_backup` | **43 passed / 0 failed / 1 ignored**（15.40s） |
| `cargo test --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test resident_portability` | **21 passed / 0 failed / 1 ignored**（1.29s） |
| `npm test` | **75 passed / 0 failed** |
| `cargo fmt --all -- --check` | 成功（変更ファイルを `cargo fmt --all` で整形後） |
| `npm run format:check` | 成功（`ui/src/ObservationBackupFiles.tsx` を Prettier で整形後） |
| `npm run build` | 成功（`tsc --noEmit && vite build`） |
| `npx playwright test -g "observation backup previews"` | **1 passed**（保護状態の文言の可視確認を追加した E2E 場面） |
| `python -B scripts/check_docs.py` | PASS（Markdown 438 件） |
| `python -B scripts/check_product.py` | PASS |
| `cargo test --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test world_set::native` | **4 passed / 1 failed**（`native_definition_round_trip_omits_local_state_and_stays_stopped` が v67 巻き戻し後の `Generation2Store::open` で `Storage`） |
| `npm run test:resources-ui` | `reasoning` 場面で失敗（「The browser did not return a layout result.」）。`navigation`〜`models` の 20 場面は成功。 |

`npm run test:resources-ui` の `reasoning` 場面の失敗は、今回変更したファイル（`ui/src/ObservationBackupFiles.tsx` と E2E 仕様）と無関係な、`origin/main` と同一の `reasoning` 場面・`ResourceConnections.tsx`・`scripts/test_resource_ui.mjs` で、ローカル Chrome 159 で 2 回再現した。保存が `ModelReasoningUnavailable` で拒否された後の警告表示を待つところで停止しており、DOM には `[role=alert]` が出ていない。
