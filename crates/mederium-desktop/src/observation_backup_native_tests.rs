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

struct NoDraw;

impl RandomSource for NoDraw {
    fn next_u64(&mut self) -> Result<u64, Error> {
        panic!("a stopped world must never draw for inference")
    }
}

type Driver = ResourceDriver<FakeClock, NoDraw>;

async fn driver(store: Arc<Generation2Store>, clock: FakeClock) -> Arc<Driver> {
    ResourceDriver::new(store, clock, NoDraw).await.unwrap()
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
    files.cancel(cancelled.id).await;
    assert!(matches!(
        files.export(cancelled.id, select(&output)).await,
        Err(FileError::Expired)
    ));
    assert!(!output.exists());
}
