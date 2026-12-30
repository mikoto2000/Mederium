use super::ObservationBackupFiles;
use crate::{
    catalog::{PlaceDto, WorldDto},
    generation2::{world_set_storage::Scope, Generation2Store},
    observation_backup::{
        native::{FileError, PREVIEW_TTL_MS},
        read_backup, SCOPE,
    },
    resource_driver::ResourceDriver,
};
use mederium_domain::Error;
use mederium_engine::{Clock, RandomSource};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

#[derive(Clone, Default)]
struct FakeClock(Arc<AtomicU64>);

impl Clock for FakeClock {
    fn monotonic_millis(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1 + i64::try_from(self.monotonic_millis() / 1_000).unwrap())
    }
}

struct NoDraw(Arc<AtomicU64>);

impl RandomSource for NoDraw {
    fn next_u64(&mut self) -> Result<u64, Error> {
        self.0.fetch_add(1, Ordering::SeqCst);
        panic!("a stopped world must never draw for inference")
    }
}

type Driver = ResourceDriver<FakeClock, NoDraw>;

async fn driver_with_draws(
    store: Arc<Generation2Store>,
    clock: FakeClock,
) -> (Arc<Driver>, Arc<AtomicU64>) {
    let draws = Arc::new(AtomicU64::new(0));
    let driver = ResourceDriver::new(store, clock, NoDraw(draws.clone()))
        .await
        .unwrap();
    (driver, draws)
}

async fn driver(store: Arc<Generation2Store>, clock: FakeClock) -> Arc<Driver> {
    driver_with_draws(store, clock).await.0
}

async fn world(store: &Generation2Store) -> Scope {
    let world_id = uuid::Uuid::new_v4().to_string();
    let place_id = uuid::Uuid::new_v4().to_string();
    store
        .create_observation_world(
            WorldDto {
                id: world_id.clone(),
                name: "合成の世界".into(),
                markdown: "WORLD-BODY".into(),
                revision: 0,
                interval_seconds: 5,
            },
            PlaceDto {
                id: place_id.clone(),
                world_id: world_id.clone(),
                name: "広場".into(),
                markdown: "PLACE-BODY".into(),
                revision: 0,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    let world_revision: i64 = sqlx::query_scalar("SELECT revision FROM worlds WHERE id=?")
        .bind(&world_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let place_revision: i64 = sqlx::query_scalar("SELECT revision FROM places WHERE id=?")
        .bind(&place_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    Scope {
        world_id,
        world_revision,
        place_id,
        place_revision,
    }
}

async fn stop(store: &Generation2Store) {
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
}

fn select(path: &Path) -> impl std::future::Future<Output = Result<Option<PathBuf>, Error>> {
    std::future::ready(Ok(Some(path.to_path_buf())))
}

fn world_set_zip() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.start_file("manifest.json", options).unwrap();
        writer
            .write_all(b"{\"format\":\"mederium-world-set\",\"formatVersion\":1,\"scope\":\"definitions\"}")
            .unwrap();
        writer.finish().unwrap();
    }
    bytes
}

#[tokio::test]
async fn native_flow_saves_captured_observation_and_restores_new_world_once() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let scope = world(&store).await;
    let clock = FakeClock::default();
    let native_driver = driver(store.clone(), clock.clone()).await;
    let files = ObservationBackupFiles::new(native_driver.clone());
    let path = directory
        .path()
        .join("backup.mederium-observation-backup.zip");

    let preview = files
        .preview_export(scope.clone(), native_driver.operation_context())
        .await
        .unwrap();
    let json = serde_json::to_value(&preview).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["worldName"], "合成の世界");
    assert_eq!(json["placeNames"][0], "広場");
    assert!(json["committedAt"].as_str().unwrap().ends_with('Z'));

    assert!(files.export(preview.id, select(&path)).await.unwrap());
    let saved = std::fs::read(&path).unwrap();
    let (manifest, _) = read_backup(&saved).unwrap();
    assert_eq!(manifest.scope, SCOPE);

    // 保存したファイルから復元プレビューを作るには受入先の停止境界が必要。
    // 境界検査そのものは既存の受入テストで確認しているので、ここでは停止状態を整えて進める。
    stop(&store).await;
    let imported = files
        .preview_import(
            Some(scope.clone()),
            native_driver.operation_context(),
            select(&path),
        )
        .await
        .unwrap()
        .unwrap();
    let json = serde_json::to_value(&imported).unwrap();
    assert_eq!(json["worldName"], "合成の世界");
    assert_eq!(json["sameName"], true);
    assert!(json.get("existing").is_some_and(|value| value.is_null()));
    assert!(json.get("text").is_none());

    let receipt = files
        .accept(imported.id, Some("復元した世界"))
        .await
        .unwrap();
    assert_eq!(receipt.world_name.as_deref(), Some("復元した世界"));
    assert_ne!(receipt.world_id, scope.world_id);
    assert_ne!(receipt.selected_place_id, scope.place_id);
    assert!(!receipt.deleted);

    // 受入後も選択中世界は変わらない。
    let selected: Option<String> = sqlx::query_scalar("SELECT id FROM worlds WHERE singleton=1")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(selected.as_deref(), Some(scope.world_id.as_str()));

    drop(files);
    drop(native_driver);
    drop(store);

    // 再起動後の再送は既存 receipt を返す。
    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let native_driver = driver(store.clone(), clock).await;
    let files = ObservationBackupFiles::new(native_driver);
    let replay = files.accept(imported.id, None).await.unwrap();
    assert_eq!(replay, receipt);
}

#[tokio::test]
async fn native_preview_expires_cancels_and_rejects_other_file_kinds() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let scope = world(&store).await;
    let clock = FakeClock::default();
    let native_driver = driver(store.clone(), clock.clone()).await;
    let files = ObservationBackupFiles::new(native_driver.clone());
    let output = directory.path().join("must-not-publish.zip");
    let other = directory.path().join("world-set.mederium-world-set.zip");
    std::fs::write(&other, world_set_zip()).unwrap();

    // 別種別の ZIP は案内コードで拒否し、世界や台帳に触れない。
    assert!(matches!(
        files
            .preview_import(
                Some(scope.clone()),
                native_driver.operation_context(),
                select(&other)
            )
            .await,
        Err(FileError::Format("ObservationBackupWorldSetFile"))
    ));

    let expired = files
        .preview_export(scope.clone(), native_driver.operation_context())
        .await
        .unwrap();
    clock.0.store(PREVIEW_TTL_MS, Ordering::Relaxed);
    assert!(matches!(
        files.export(expired.id, select(&output)).await,
        Err(FileError::Expired)
    ));
    assert!(!output.exists());

    let cancelled = files
        .preview_export(scope.clone(), native_driver.operation_context())
        .await
        .unwrap();
    files.cancel(cancelled.id).await.unwrap();
    assert!(matches!(
        files.export(cancelled.id, select(&output)).await,
        Err(FileError::Expired)
    ));
    assert!(!output.exists());
}

#[tokio::test]
async fn cancel_is_rejected_after_export_starts_and_does_not_prevent_commit() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let scope = world(&store).await;
    let clock = FakeClock::default();
    let native_driver = driver(store.clone(), clock).await;
    let files = ObservationBackupFiles::new(native_driver.clone());
    let output = directory
        .path()
        .join("started.mederium-observation-backup.zip");

    let preview = files
        .preview_export(scope, native_driver.operation_context())
        .await
        .unwrap();
    let exported = files
        .export(preview.id, async {
            assert!(matches!(
                files.cancel(preview.id).await,
                Err(FileError::AlreadyStarted)
            ));
            Ok(Some(output.clone()))
        })
        .await
        .unwrap();
    assert!(exported);
    assert!(read_backup(&std::fs::read(&output).unwrap()).is_ok());
    // 完了後は対象のプレビューが無いので、取消は成功を返す。
    files.cancel(preview.id).await.unwrap();
}

#[tokio::test]
async fn cancel_is_rejected_while_accept_holds_the_started_preview() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let scope = world(&store).await;
    let clock = FakeClock::default();
    let native_driver = driver(store.clone(), clock).await;
    let files = ObservationBackupFiles::new(native_driver.clone());
    let backup = directory.path().join("backup.zip");
    let export = files
        .preview_export(scope.clone(), native_driver.operation_context())
        .await
        .unwrap();
    assert!(files.export(export.id, select(&backup)).await.unwrap());
    stop(&store).await;
    let imported = files
        .preview_import(
            Some(scope),
            native_driver.operation_context(),
            select(&backup),
        )
        .await
        .unwrap()
        .unwrap();

    // accept がプレビューを取得した直後と同じ状態にする。
    let _started = files.begin(imported.id).await.unwrap().unwrap();
    assert!(matches!(
        files.cancel(imported.id).await,
        Err(FileError::AlreadyStarted)
    ));
    files.finish(imported.id).await;
    files.cancel(imported.id).await.unwrap();
}

#[tokio::test]
async fn export_fails_without_leaving_a_partial_file_when_the_destination_is_missing() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(Generation2Store::open(directory.path()).await.unwrap());
    let scope = world(&store).await;
    let clock = FakeClock::default();
    let native_driver = driver(store.clone(), clock).await;
    let files = ObservationBackupFiles::new(native_driver.clone());
    let preview = files
        .preview_export(scope, native_driver.operation_context())
        .await
        .unwrap();
    let missing = directory.path().join("missing").join("backup.zip");

    assert!(matches!(
        files.export(preview.id, select(&missing)).await,
        Err(FileError::Domain(Error::Storage))
    ));
    assert!(!directory.path().join("missing").exists());
    let leftovers: Vec<_> = std::fs::read_dir(directory.path())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(leftovers.iter().all(|entry| !entry
        .file_name()
        .to_string_lossy()
        .starts_with(".mederium-resident-")));
}

#[tokio::test]
async fn separate_store_restore_restart_and_world_switch_never_draw_for_inference() {
    use crate::resource_driver::ResourceControl;

    // 元環境 A で保存する。
    let source_dir = tempfile::tempdir().unwrap();
    let source_store = Arc::new(Generation2Store::open(source_dir.path()).await.unwrap());
    let source_scope = world(&source_store).await;
    let source_clock = FakeClock::default();
    let source_driver = driver(source_store.clone(), source_clock).await;
    let source_files = ObservationBackupFiles::new(source_driver.clone());
    let backup = source_dir
        .path()
        .join("carried.mederium-observation-backup.zip");
    let preview = source_files
        .preview_export(source_scope, source_driver.operation_context())
        .await
        .unwrap();
    assert!(source_files
        .export(preview.id, select(&backup))
        .await
        .unwrap());

    // 別環境 B。独立したストアで、選択中世界はまだ無い。
    let target_dir = tempfile::tempdir().unwrap();
    let target_store = Arc::new(Generation2Store::open(target_dir.path()).await.unwrap());
    let target_clock = FakeClock::default();
    let (target_driver, draws) =
        driver_with_draws(target_store.clone(), target_clock.clone()).await;
    target_driver
        .control(ResourceControl::Stop, false)
        .await
        .unwrap();
    let target_files = ObservationBackupFiles::new(target_driver.clone());
    let imported = target_files
        .preview_import(None, target_driver.operation_context(), select(&backup))
        .await
        .unwrap()
        .unwrap();
    let receipt = target_files
        .accept(imported.id, Some("別環境の世界"))
        .await
        .unwrap();
    assert_eq!(draws.load(Ordering::SeqCst), 0);

    // 受入直後は新しい世界が選択されず、場は停止または一時停止で実行意図なし。
    let selected: Option<i64> = sqlx::query_scalar("SELECT singleton FROM worlds WHERE id=?")
        .bind(&receipt.world_id)
        .fetch_one(&target_store.resources().pool)
        .await
        .unwrap();
    assert!(selected.is_none());
    let (lifecycle, run_intent, opened_once): (String, i64, i64) = sqlx::query_as(
        "SELECT lifecycle,run_intent,opened_once FROM place_checkpoints WHERE place_id=?",
    )
    .bind(&receipt.selected_place_id)
    .fetch_one(&target_store.resources().pool)
    .await
    .unwrap();
    assert_eq!(run_intent, 0);
    assert_eq!(
        lifecycle,
        if opened_once != 0 {
            "Paused"
        } else {
            "Stopped"
        }
    );
    let budgets: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM world_token_settings), (SELECT count(*) FROM world_token_periods)",
    )
    .fetch_one(&target_store.resources().pool)
    .await
    .unwrap();
    assert_eq!(budgets, (0, 0));
    let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&target_store.resources().pool)
        .await
        .unwrap();
    assert_eq!(executions, 0);

    // 復元した世界へ切り替えても送信・課金は始まらない。
    let world_revision: i64 = sqlx::query_scalar("SELECT revision FROM worlds WHERE id=?")
        .bind(&receipt.world_id)
        .fetch_one(&target_store.resources().pool)
        .await
        .unwrap();
    let place_revision: i64 = sqlx::query_scalar("SELECT revision FROM places WHERE id=?")
        .bind(&receipt.selected_place_id)
        .fetch_one(&target_store.resources().pool)
        .await
        .unwrap();
    let destination = crate::resident_transfer::DestinationGuard {
        world_id: receipt.world_id.clone(),
        world_revision,
        place_id: receipt.selected_place_id.clone(),
        place_revision,
    };
    target_driver
        .select_observation_scope(&destination, &target_driver.operation_context())
        .await
        .unwrap();
    assert_eq!(draws.load(Ordering::SeqCst), 0);
    assert_eq!(
        target_store.catalog().await.unwrap().world.unwrap().id,
        receipt.world_id
    );

    // 再起動しても選択と実行意図ゼロの状態が残り、送信は起きない。
    drop(target_files);
    drop(target_driver);
    drop(target_store);
    let reopened = Arc::new(Generation2Store::open(target_dir.path()).await.unwrap());
    let (reopened_driver, reopened_draws) = driver_with_draws(reopened.clone(), target_clock).await;
    assert_eq!(
        reopened.catalog().await.unwrap().world.unwrap().id,
        receipt.world_id
    );
    let (lifecycle, run_intent): (String, i64) =
        sqlx::query_as("SELECT lifecycle,run_intent FROM place_checkpoints WHERE place_id=?")
            .bind(&receipt.selected_place_id)
            .fetch_one(&reopened.resources().pool)
            .await
            .unwrap();
    assert_eq!(run_intent, 0);
    assert!(lifecycle == "Stopped" || lifecycle == "Paused");
    assert_eq!(reopened_draws.load(Ordering::SeqCst), 0);
    let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&reopened.resources().pool)
        .await
        .unwrap();
    assert_eq!(executions, 0);
    drop(reopened_driver);
    drop(reopened);
}
