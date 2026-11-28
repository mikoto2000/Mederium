use mederium_desktop::storage::SqliteStore;
use mederium_domain::{
    budget::{
        plan_inference, AccountSnapshot, BillingClass, BudgetScope, BudgetUnit, InferenceEstimate,
        MoneyBound, PlannedReservation,
    },
    Error,
};

const IDS: [&str; 5] = [
    "activity",
    "app-day",
    "app-month",
    "world-day",
    "world-month",
];

async fn fixture() -> SqliteStore {
    let s = SqliteStore::memory().await.unwrap();
    for id in IDS {
        s.create_account(id, 10).await.unwrap();
    }
    s
}

async fn freeze(s: &SqliteStore) -> Vec<PlannedReservation> {
    let scopes = [
        BudgetScope::Activity,
        BudgetScope::AppDaily,
        BudgetScope::AppMonthly,
        BudgetScope::WorldDaily,
        BudgetScope::WorldMonthly,
    ];
    let mut accounts = Vec::new();
    for (index, id) in IDS.into_iter().enumerate() {
        let p = s.current_budget_period(id).await.unwrap();
        accounts.push(AccountSnapshot {
            id: id.into(),
            scope: scopes[index],
            unit: if index == 0 {
                BudgetUnit::Requests
            } else {
                BudgetUnit::MoneyNanoUsd
            },
            period: p.sequence as u64,
            revision: p.revision,
            balance: p.balance,
            unabsorbed_debt: 0,
        });
    }
    plan_inference(
        &accounts,
        &InferenceEstimate {
            input_tokens: 1,
            max_output_tokens: 1,
            context_limit: 10,
            token_bound_guaranteed: true,
            billing: BillingClass::Paid,
            max_money_nano_usd: Some(MoneyBound::Tokens(2)),
        },
        false,
    )
    .unwrap()
}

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
    s.reserve("competing", &[(IDS[4], 1)]).await.unwrap();
    assert_eq!(
        s.reserve_budget_plan("stale", &plan).await,
        Err(Error::StaleBudgetSnapshot)
    );
    for id in &IDS[..4] {
        assert_eq!(s.balance(id).await.unwrap(), (10, 0, 0));
    }
    assert_eq!(s.balance(IDS[4]).await.unwrap(), (10, 0, 1));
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
