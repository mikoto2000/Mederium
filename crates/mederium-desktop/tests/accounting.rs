use mederium_desktop::storage::SqliteStore;
use mederium_domain::Error;

async fn store() -> SqliteStore {
    SqliteStore::memory().await.unwrap()
}

#[tokio::test]
async fn reservation_is_atomic_across_all_accounts_and_rejects_duplicate_ids() {
    let s = store().await;
    s.create_account("agent", 10).await.unwrap();
    s.create_account("app", 1).await.unwrap();
    assert_eq!(
        s.reserve("e1", &[("agent", 6), ("app", 2)]).await,
        Err(Error::BudgetInsufficient)
    );
    assert_eq!(s.balance("agent").await.unwrap(), (10, 0, 0));
    s.reserve("e1", &[("agent", 6), ("app", 1)]).await.unwrap();
    assert_eq!(s.reserve("e1", &[("agent", 1)]).await, Err(Error::Conflict));
    assert_eq!(s.balance("agent").await.unwrap(), (10, 0, 6));
}

#[tokio::test]
async fn partial_settlement_preserves_unknown_and_corrections_are_deltas() {
    let s = store().await;
    s.create_account("count", 10).await.unwrap();
    s.create_account("money", 100).await.unwrap();
    s.reserve("e", &[("count", 1), ("money", 20)])
        .await
        .unwrap();
    s.record_send_intent("e").await.unwrap();
    assert_eq!(s.record_send_intent("e").await, Err(Error::AlreadySent));
    s.recover().await.unwrap();
    s.settle("e", "count", 1, 1).await.unwrap();
    assert_eq!(s.reservation_state("e", "money").await.unwrap(), "Unknown");
    assert_eq!(s.balance("money").await.unwrap(), (100, 0, 20));
    s.settle("e", "money", 1, 12).await.unwrap();
    s.settle("e", "money", 1, 12).await.unwrap();
    assert_eq!(s.settle("e", "money", 1, 13).await, Err(Error::Conflict));
    s.settle("e", "money", 2, 15).await.unwrap();
    s.settle("e", "money", 3, 11).await.unwrap();
    assert_eq!(s.settle("e", "money", 2, 10).await, Err(Error::Conflict));
    assert_eq!(s.balance("money").await.unwrap(), (100, 11, 0));
    assert_eq!(s.ledger_total("money").await.unwrap(), 11);
}

#[tokio::test]
async fn concurrent_settlement_on_independent_connections_consumes_and_releases_once() {
    let path = std::env::temp_dir().join(format!("mederium-settlement-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let a = SqliteStore::open(&path).await.unwrap();
    let b = SqliteStore::open(&path).await.unwrap();
    a.create_account("a", 10).await.unwrap();
    a.reserve("e", &[("a", 8)]).await.unwrap();
    a.record_send_intent("e").await.unwrap();
    let (x, y) = tokio::join!(a.settle("e", "a", 1, 6), b.settle("e", "a", 1, 6));
    assert_eq!((x, y), (Ok(()), Ok(())));
    assert_eq!(a.balance("a").await.unwrap(), (10, 6, 0));
    assert_eq!(a.ledger_total("a").await.unwrap(), 6);
    let (x, y) = tokio::join!(a.settle("e", "a", 2, 7), b.settle("e", "a", 3, 5));
    assert!(y.is_ok());
    assert!(x.is_ok() || x == Err(Error::Conflict));
    assert_eq!(a.balance("a").await.unwrap(), (10, 5, 0));
    assert_eq!(a.ledger_total("a").await.unwrap(), 5);
    a.close().await;
    b.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn concurrent_reservations_cannot_overspend() {
    let s = store().await;
    s.create_account("a", 10).await.unwrap();
    let (a, b) = tokio::join!(s.reserve("a", &[("a", 6)]), s.reserve("b", &[("a", 6)]));
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert_eq!(s.balance("a").await.unwrap(), (10, 0, 6));
}

#[tokio::test]
async fn crash_releases_only_provably_unsent_and_never_clears_guards() {
    let s = store().await;
    s.create_account("a", 20).await.unwrap();
    s.reserve("unsent", &[("a", 4)]).await.unwrap();
    s.reserve("unknown", &[("a", 5)]).await.unwrap();
    s.record_send_intent("unknown").await.unwrap();
    s.set_guard("app", true).await.unwrap();
    s.recover().await.unwrap();
    s.recover().await.unwrap();
    assert_eq!(s.balance("a").await.unwrap(), (20, 0, 5));
    assert_eq!(
        s.reservation_state("unsent", "a").await.unwrap(),
        "Released"
    );
    assert_eq!(
        s.reservation_state("unknown", "a").await.unwrap(),
        "Unknown"
    );
    assert_eq!(
        s.reserve("blocked", &[("a", 0)]).await,
        Err(Error::AccountingReviewRequired)
    );
    assert_eq!(
        s.record_send_intent("unsent").await,
        Err(Error::AccountingReviewRequired)
    );
    assert_eq!(s.lifecycle().await.unwrap(), ("Paused".into(), false));
    s.settle("unknown", "a", 1, 3).await.unwrap();
    assert_eq!(
        s.reserve("still-blocked", &[("a", 0)]).await,
        Err(Error::AccountingReviewRequired)
    );
}

#[tokio::test]
async fn invalid_and_overflowing_values_leave_no_partial_projection() {
    let s = store().await;
    assert_eq!(s.create_account("bad", -1).await, Err(Error::InvalidInput));
    s.create_account("a", 10).await.unwrap();
    assert_eq!(s.reserve("e", &[("a", -1)]).await, Err(Error::InvalidInput));
    assert_eq!(
        s.reserve("e", &[("a", 1), ("a", 1)]).await,
        Err(Error::InvalidInput)
    );
    s.reserve("e", &[("a", 2)]).await.unwrap();
    assert_eq!(s.settle("e", "a", 1, 1).await, Err(Error::Conflict));
    s.record_send_intent("e").await.unwrap();
    assert_eq!(s.settle("e", "a", 0, 1).await, Err(Error::InvalidInput));
    assert_eq!(s.settle("e", "a", 1, -1).await, Err(Error::InvalidInput));
    assert_eq!(s.balance("a").await.unwrap(), (10, 0, 2));
}
