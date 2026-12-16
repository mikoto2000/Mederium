//! Runs the real product DB entry point without loading the app or its credentials.
#[path = "../src/experiment/research_format.rs"]
mod research_format;

use mederium_desktop::generation2::Generation2Store;
use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("mederium-b1-open-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove isolated synthetic fixture");
    }
}

fn files(path: &Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(path)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().to_string_lossy().into_owned(),
                fs::read(entry.path()).unwrap(),
            )
        })
        .collect()
}
async fn history(path: &Path) -> Vec<u8> {
    fs::create_dir_all(path.join("generation-2")).unwrap();
    let db = path.join("generation-2/mederium.db");
    let mut conn = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(&db)
            .create_if_missing(true),
    )
    .await
    .unwrap();
    sqlx::raw_sql(
        "CREATE TABLE resource_overrun_reviews(value TEXT NOT NULL);
                   INSERT INTO resource_overrun_reviews VALUES('synthetic');",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();
    fs::read(db).unwrap()
}
async fn verify_refusal(root: &Path, name: &str, bytes: &[u8], lock_first: bool) {
    let app = root.join(name);
    let generation = app.join("generation-2");
    fs::create_dir_all(&generation).unwrap();
    let db = generation.join("mederium.db");
    fs::write(&db, bytes).unwrap();
    let lock_path = generation.join("mederium.lock");
    if lock_first {
        fs::write(&lock_path, b"").unwrap();
    }
    let before = files(&generation);
    let opened = Generation2Store::open(&app).await;
    let accepted = match opened {
        Ok(store) => {
            store.close().await;
            true
        }
        Err(_) => false,
    };
    let mut after = files(&generation);
    assert!(
        after.contains_key("mederium.lock"),
        "{name}: expected ordinary owner lock"
    );
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock_path)
        .unwrap();
    lock.try_lock().expect("refusal releases ownership");
    drop(lock);
    let changed: Vec<_> = after
        .iter()
        .filter_map(|(k, v)| (before.get(k) != Some(v)).then_some(k.clone()))
        .collect();
    println!("{name}: accepted={accepted}; lock_before={lock_first}; lock_after=true; lock_released=true; changed={changed:?}");
    if !lock_first {
        after.remove("mederium.lock");
    }
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        after.keys().collect::<Vec<_>>(),
        "{name}: sidecar or archive created"
    );
    assert!(
        before == after,
        "{name}: DB bytes or persistent sidecars changed"
    );
    assert!(!accepted, "{name}: reached the product store");
}

#[tokio::test]
async fn research_container_rejects_before_any_history_archive() {
    let trial = Fixture::new();
    let original = trial.0.join("regular");
    let archiveable = history(&original).await;
    let wrapped = research_format::encode(&archiveable).unwrap();
    verify_refusal(&trial.0, "copied-and-renamed", &wrapped, false).await;
    verify_refusal(&trial.0, "existing-owner-file", &wrapped, true).await;
    assert!(wrapped.len() <= research_format::MAX_CONTAINER);
    assert_eq!(research_format::VERSION, "mederium-research-container-v1");
    let len = wrapped.len();
    let prefix = wrapped.iter().position(|b| *b == b'\n').unwrap() + 1;
    verify_refusal(&trial.0, "missing-marker", &wrapped[prefix..], false).await;
    let mut corrupted = wrapped.clone();
    corrupted[0] ^= 1;
    verify_refusal(&trial.0, "damaged-marker", &corrupted, false).await;
    let mut wrong_version = wrapped.clone();
    wrong_version[prefix - 2] = b'2';
    verify_refusal(&trial.0, "wrong-version", &wrong_version, false).await;
    assert!(research_format::decode(&wrong_version).is_err());
    verify_refusal(&trial.0, "interrupted-nonempty", &wrapped[..len / 2], false).await;
    verify_refusal(&trial.0, "first-byte-only", &wrapped[..1], false).await;
    assert_eq!(research_format::decode(&wrapped).unwrap(), archiveable);
    assert!(research_format::decode(&archiveable).is_err());
    assert!(research_format::decode(&corrupted).is_err());
    assert!(research_format::decode(&wrapped[..len / 2]).is_err());
    let control = trial.0.join("normal-created");
    Generation2Store::open(&control)
        .await
        .unwrap()
        .close()
        .await;
    Generation2Store::open(&control)
        .await
        .unwrap()
        .close()
        .await;
    assert!(Generation2Store::open(&original).await.is_err());
    let archived = fs::read_dir(original.join("generation-2"))
        .unwrap()
        .any(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("mederium.pre-imp048-")
        });
    assert!(archived, "raw normal control must exercise archive branch");
    println!("normal-control: accepted=true; raw history control: rejected after archiving=true");
}
