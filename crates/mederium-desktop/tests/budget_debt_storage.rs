use mederium_desktop::storage::SqliteStore;
use mederium_domain::{budget::PeriodWindow, Error};

async fn next(s: &SqliteStore, command: &str, start: i64) {
    let current = s.current_budget_period("a").await.unwrap();
    s.advance_budget_period(
        command,
        "a",
        current.revision,
        PeriodWindow::new(start, start + 100).unwrap(),
    )
    .await
    .unwrap();
}

async fn old_unknown() -> SqliteStore {
    let s = SqliteStore::memory().await.unwrap();
    s.create_account("a", 10).await.unwrap();
    s.reserve("old", &[("a", 3)]).await.unwrap();
    s.record_send_intent("old").await.unwrap();
    s.recover().await.unwrap();
    next(&s, "p2", 100).await;
    s
}

#[tokio::test]
async fn late_overage_absorbs_once_and_actual_usage_stays_in_origin() {
    let s = old_unknown().await;
    s.settle("old", "a", 1, 5).await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(8)
    );
    assert_eq!(s.budget_period("a", 1).await.unwrap().balance.consumed(), 5);
    assert_eq!(s.balance("a").await.unwrap(), (10, 0, 0));
    assert_eq!(s.ledger_total("a").await.unwrap(), 5);
    s.settle("old", "a", 1, 5).await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(8)
    );
    next(&s, "p3", 200).await;
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(10)
    );
}

#[tokio::test]
async fn unpaid_overage_carries_only_the_remainder_and_blocks_new_free_reservations() {
    let s = old_unknown().await;
    s.settle("old", "a", 1, 28).await.unwrap(); // reserved3, excess25
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(0)
    );
    assert_eq!(
        s.reserve("blocked", &[("a", 0)]).await,
        Err(Error::AccountingReviewRequired)
    );
    next(&s, "p3", 200).await;
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(0)
    );
    next(&s, "p4", 300).await;
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(5)
    );
    next(&s, "p5", 400).await;
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(10)
    );
    assert_eq!(s.ledger_total("a").await.unwrap(), 28);
}

#[tokio::test]
async fn corrections_reduce_unpaid_debt_before_refunding_actual_absorption() {
    let s = old_unknown().await;
    s.settle("old", "a", 1, 28).await.unwrap(); // paid10, unpaid15
    s.settle("old", "a", 2, 23).await.unwrap(); // unpaid10, refund0
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(0)
    );
    s.settle("old", "a", 3, 11).await.unwrap(); // target8, refund2
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(2)
    );
    s.settle("old", "a", 3, 11).await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(2)
    );
    assert_eq!(s.settle("old", "a", 2, 23).await, Err(Error::Conflict));
    next(&s, "p3", 200).await;
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(10)
    );
    assert_eq!(s.ledger_total("a").await.unwrap(), 11);
}

#[tokio::test]
async fn origin_funded_overage_is_not_reissued_and_later_increase_only_adds_the_difference() {
    let s = SqliteStore::memory().await.unwrap();
    s.create_account("a", 10).await.unwrap();
    s.reserve("old", &[("a", 3)]).await.unwrap();
    s.record_send_intent("old").await.unwrap();
    s.settle("old", "a", 1, 5).await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(5)
    );
    next(&s, "p2", 100).await;
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(10)
    );
    s.settle("old", "a", 2, 6).await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(9)
    );
    s.settle("old", "a", 3, 4).await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(10)
    );
    assert_eq!(s.ledger_total("a").await.unwrap(), 4);
}

#[tokio::test]
async fn an_unfunded_current_overage_is_preserved_when_its_period_closes() {
    let s = SqliteStore::memory().await.unwrap();
    s.create_account("a", 3).await.unwrap();
    s.reserve("old", &[("a", 3)]).await.unwrap();
    s.record_send_intent("old").await.unwrap();
    s.settle("old", "a", 1, 5).await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(-2)
    );
    next(&s, "p2", 100).await;
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(1)
    );
    next(&s, "p3", 200).await;
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(3)
    );
    assert_eq!(s.ledger_total("a").await.unwrap(), 5);
}
