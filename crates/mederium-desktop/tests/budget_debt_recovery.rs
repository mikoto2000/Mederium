use mederium_desktop::storage::SqliteStore;
use mederium_domain::{budget::PeriodWindow, Error};
use std::path::{Path, PathBuf};

fn fixture() -> (PathBuf, PathBuf) {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-databases")
        .join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&directory).unwrap();
    (directory.clone(), directory.join("debt.db"))
}

fn cleanup(directory: PathBuf) {
    for name in ["debt.db", "debt.db-wal", "debt.db-shm"] {
        let path = directory.join(name);
        if path.exists() {
            std::fs::remove_file(path).unwrap();
        }
    }
    std::fs::remove_dir(directory).unwrap();
}

async fn prepare(s: &SqliteStore) {
    s.create_account("a", 10).await.unwrap();
    s.reserve("old", &[("a", 3)]).await.unwrap();
    s.record_send_intent("old").await.unwrap();
    s.recover().await.unwrap();
    let p = s.current_budget_period("a").await.unwrap();
    s.advance_budget_period("p2", "a", p.revision, PeriodWindow::new(100, 200).unwrap())
        .await
        .unwrap();
}

#[tokio::test]
async fn independent_connections_do_not_double_absorb_or_refund_concurrent_revisions() {
    let (directory, path) = fixture();
    let a = SqliteStore::open(&path).await.unwrap();
    prepare(&a).await;
    let b = SqliteStore::open(&path).await.unwrap();
    let (x, y) = tokio::join!(a.settle("old", "a", 1, 5), b.settle("old", "a", 1, 5));
    assert_eq!((x, y), (Ok(()), Ok(())));
    assert_eq!(
        a.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(8)
    );
    let (x, y) = tokio::join!(a.settle("old", "a", 2, 6), b.settle("old", "a", 3, 4));
    assert!(x.is_ok() || x == Err(Error::Conflict));
    assert_eq!(y, Ok(()));
    assert_eq!(
        a.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(9)
    );
    assert_eq!(a.ledger_total("a").await.unwrap(), 4);
    a.close().await;
    b.close().await;
    let s = SqliteStore::open(&path).await.unwrap();
    s.recover().await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(9)
    );
    s.close().await;
    cleanup(directory);
}

#[test]
fn debt_crash_worker() {
    let Some(path) = std::env::var_os("MEDERIUM_DEBT_CRASH_DB") else {
        return;
    };
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let s = SqliteStore::open(Path::new(&path)).await.unwrap();
        s.settle("old", "a", 1, 5).await.unwrap();
        std::process::exit(71); // Skip pool close and all destructors after commit.
    });
}

#[test]
fn committed_debt_evidence_and_effects_survive_abrupt_process_exit() {
    let (directory, path) = fixture();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let s = SqliteStore::open(&path).await.unwrap();
        prepare(&s).await;
        s.close().await;
    });
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "debt_crash_worker"])
        .env("MEDERIUM_DEBT_CRASH_DB", &path)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(71));
    runtime.block_on(async {
        let s = SqliteStore::open(&path).await.unwrap();
        s.recover().await.unwrap();
        assert_eq!(
            s.current_budget_period("a")
                .await
                .unwrap()
                .balance
                .available(),
            Ok(8)
        );
        assert_eq!(s.budget_period("a", 1).await.unwrap().balance.consumed(), 5);
        assert_eq!(s.ledger_total("a").await.unwrap(), 5);
        assert_eq!(s.lifecycle().await.unwrap(), ("Paused".into(), false));
        s.settle("old", "a", 1, 5).await.unwrap();
        assert_eq!(
            s.current_budget_period("a")
                .await
                .unwrap()
                .balance
                .available(),
            Ok(8)
        );
        s.close().await;
    });
    cleanup(directory);
}
