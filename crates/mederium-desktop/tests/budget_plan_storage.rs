include!("support/budget_plan.rs");
use mederium_desktop::budget_calendar::calendar_window;

#[tokio::test]
async fn frozen_five_scope_reservation_is_atomic_and_never_reuses_an_execution() {
    let s = fixture().await;
    let plan = freeze(&s).await;
    s.reserve_budget_plan("e", &plan).await.unwrap();
    assert_eq!(s.balance(IDS[0]).await.unwrap(), (10, 0, 1));
    for id in &IDS[1..] {
        assert_eq!(s.balance(id).await.unwrap(), (10, 0, 2));
    }
    assert_eq!(
        s.reserve_budget_plan("e", &plan).await,
        Err(Error::Conflict)
    );
    assert_eq!(
        s.reserve_budget_plan("fresh", &plan).await,
        Err(Error::StaleBudgetSnapshot)
    );
}

#[tokio::test]
async fn a_legitimate_change_in_the_last_scope_rolls_back_every_earlier_hold() {
    let s = fixture().await;
    let plan = freeze(&s).await;
    let old = s.current_budget_period(IDS[4]).await.unwrap();
    let following =
        calendar_window(RefillKind::Monthly, "UTC", old.window.unwrap().end_ms()).unwrap();
    s.advance_budget_period("legitimate-month-boundary", IDS[4], old.revision, following)
        .await
        .unwrap();
    assert_eq!(
        s.reserve_budget_plan("stale", &plan).await,
        Err(Error::StaleBudgetSnapshot)
    );
    for id in &IDS[..4] {
        assert_eq!(s.balance(id).await.unwrap(), (10, 0, 0));
    }
    assert_eq!(s.balance(IDS[4]).await.unwrap(), (10, 0, 0));
    let current = freeze(&s).await;
    s.reserve_budget_plan("stale", &current).await.unwrap(); // No row survived the failed transaction.
}

#[tokio::test]
async fn same_snapshot_shortage_is_an_invariant_failure_not_an_automatic_reroll() {
    let s = fixture().await;
    let mut plan = freeze(&s).await;
    plan[4].amount = 11;
    assert_eq!(
        s.reserve_budget_plan("bad-plan", &plan).await,
        Err(Error::InvariantViolation)
    );
    for id in IDS {
        assert_eq!(s.balance(id).await.unwrap(), (10, 0, 0));
    }
}

#[tokio::test]
async fn missing_duplicate_or_guarded_scopes_cannot_bypass_the_common_entry() {
    let s = fixture().await;
    let plan = freeze(&s).await;
    assert_eq!(
        s.reserve_budget_plan("missing", &plan[..4]).await,
        Err(Error::InvalidInput)
    );
    let mut duplicate = plan.clone();
    duplicate[4].scope = BudgetScope::AppDaily;
    assert_eq!(
        s.reserve_budget_plan("duplicate", &duplicate).await,
        Err(Error::InvalidInput)
    );
    s.set_guard("app", true).await.unwrap();
    assert_eq!(
        s.reserve_budget_plan("guarded", &plan).await,
        Err(Error::AccountingReviewRequired)
    );
    for id in IDS {
        assert_eq!(s.balance(id).await.unwrap(), (10, 0, 0));
    }
}
