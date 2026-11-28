use mederium_desktop::storage::SqliteStore;
use mederium_domain::{budget::PeriodWindow, Error};

#[tokio::test]
async fn old_unknown_holds_are_carried_without_moving_origin_consumption() {
    let s = SqliteStore::memory().await.unwrap();
    s.create_account("a", 10).await.unwrap();
    s.reserve("old", &[("a", 3)]).await.unwrap();
    s.record_send_intent("old").await.unwrap();
    s.recover().await.unwrap();
    let prior = s.current_budget_period("a").await.unwrap();
    assert_eq!(prior.sequence, 1);
    let next = s
        .advance_budget_period(
            "open-2",
            "a",
            prior.revision,
            PeriodWindow::new(100, 200).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(next.sequence, 2);
    assert_eq!(next.balance.available(), Ok(7));
    assert_eq!(
        s.budget_period("a", 1).await.unwrap().balance.available(),
        Ok(7)
    );
    assert_eq!(s.balance("a").await.unwrap(), (10, 0, 0));
    s.settle("old", "a", 1, 2).await.unwrap();
    assert_eq!(s.budget_period("a", 1).await.unwrap().balance.consumed(), 2);
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(10)
    );
    assert_eq!(s.balance("a").await.unwrap(), (10, 0, 0));
    assert_eq!(s.ledger_total("a").await.unwrap(), 2);
    s.settle("old", "a", 1, 2).await.unwrap();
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
async fn repeated_period_commands_and_calendar_boundaries_cannot_grant_twice() {
    let s = SqliteStore::memory().await.unwrap();
    s.create_account("a", 10).await.unwrap();
    let prior = s.current_budget_period("a").await.unwrap();
    let window = PeriodWindow::new(100, 200).unwrap();
    let first = s
        .advance_budget_period("p2", "a", prior.revision, window)
        .await
        .unwrap();
    let repeat = s
        .advance_budget_period("p2", "a", prior.revision, window)
        .await
        .unwrap();
    assert_eq!(first, repeat);
    assert_eq!(
        s.advance_budget_period(
            "p2",
            "a",
            prior.revision,
            PeriodWindow::new(200, 300).unwrap()
        )
        .await,
        Err(Error::Conflict)
    );
    assert_eq!(
        s.advance_budget_period("other", "a", first.revision, window)
            .await,
        Err(Error::Conflict)
    );
    assert_eq!(
        s.advance_budget_period(
            "stale",
            "a",
            prior.revision,
            PeriodWindow::new(200, 300).unwrap()
        )
        .await,
        Err(Error::Conflict)
    );
    let third = s
        .advance_budget_period(
            "p3",
            "a",
            first.revision,
            PeriodWindow::new(200, 300).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(third.sequence, 3);
    assert_eq!(third.balance.granted(), 10);
    assert_eq!(
        s.advance_budget_period(
            "back",
            "a",
            third.revision,
            PeriodWindow::new(0, 100).unwrap()
        )
        .await,
        Err(Error::Conflict)
    );
}

#[tokio::test]
async fn current_reservations_include_carried_holds_and_recovery_releases_only_unsent_origin_holds()
{
    let s = SqliteStore::memory().await.unwrap();
    s.create_account("a", 10).await.unwrap();
    s.reserve("intent", &[("a", 3)]).await.unwrap();
    s.record_send_intent("intent").await.unwrap();
    s.reserve("unsent", &[("a", 2)]).await.unwrap();
    let prior = s.current_budget_period("a").await.unwrap();
    s.advance_budget_period(
        "p2",
        "a",
        prior.revision,
        PeriodWindow::new(100, 200).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        s.reserve("too-much", &[("a", 6)]).await,
        Err(Error::BudgetInsufficient)
    );
    s.reserve("current", &[("a", 4)]).await.unwrap();
    s.record_send_intent("current").await.unwrap();
    s.recover().await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(3)
    );
    assert_eq!(
        s.reservation_state("unsent", "a").await.unwrap(),
        "Released"
    );
    assert_eq!(s.reservation_state("intent", "a").await.unwrap(), "Unknown");
    assert_eq!(
        s.reservation_state("current", "a").await.unwrap(),
        "Unknown"
    );
    s.recover().await.unwrap();
    assert_eq!(
        s.current_budget_period("a")
            .await
            .unwrap()
            .balance
            .available(),
        Ok(3)
    );
}
