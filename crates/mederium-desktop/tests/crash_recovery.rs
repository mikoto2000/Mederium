use mederium_desktop::storage::SqliteStore;
use mederium_domain::Error;
use std::process::Command;

#[test]
fn crash_worker() {
    let Some(path) = std::env::var_os("MEDERIUM_CRASH_DB") else {
        return;
    };
    let stage = std::env::var("MEDERIUM_CRASH_STAGE").unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let s = SqliteStore::open(std::path::Path::new(&path))
            .await
            .unwrap();
        s.reserve("interrupted", &[("count", 4), ("money", 8)])
            .await
            .unwrap();
        if stage != "reserved" {
            s.record_send_intent("interrupted").await.unwrap();
        }
        if stage == "partial" {
            s.settle("interrupted", "count", 1, 1).await.unwrap();
        }
        s.set_guard("app", true).await.unwrap();
        // Deliberately skip every Rust destructor, pool close and checkpoint.
        std::process::exit(71);
    });
}

#[test]
fn abrupt_process_exit_preserves_commits_unknown_partial_settlement_and_guard() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    for stage in ["reserved", "intent", "partial"] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-databases")
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("crash.db");
        runtime.block_on(async {
            let s = SqliteStore::open(&path).await.unwrap();
            s.recover().await.unwrap();
            s.create_account("count", 20).await.unwrap();
            s.create_account("money", 100).await.unwrap();
            s.close().await;
        });
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "crash_worker"])
            .env("MEDERIUM_CRASH_DB", &path)
            .env("MEDERIUM_CRASH_STAGE", stage)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(71));
        runtime.block_on(async {
            let s = SqliteStore::open(&path).await.unwrap();
            s.recover().await.unwrap();
            assert_eq!(s.lifecycle().await.unwrap(), ("Paused".into(), false));
            let expected = match stage {
                "reserved" => (20, 0, 0),
                "partial" => (20, 1, 0),
                _ => (20, 0, 4),
            };
            assert_eq!(s.balance("count").await.unwrap(), expected);
            assert_eq!(
                s.balance("money").await.unwrap(),
                if stage == "reserved" {
                    (100, 0, 0)
                } else {
                    (100, 0, 8)
                }
            );
            if stage != "reserved" {
                assert_eq!(
                    s.reservation_state("interrupted", "money").await.unwrap(),
                    "Unknown"
                );
            }
            assert_eq!(
                s.reserve("new", &[("count", 1)]).await,
                Err(Error::AccountingReviewRequired)
            );
            s.close().await;
        });
        for suffix in ["crash.db", "crash.db-wal", "crash.db-shm"] {
            let file = dir.join(suffix);
            if file.exists() {
                std::fs::remove_file(file).unwrap();
            }
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
