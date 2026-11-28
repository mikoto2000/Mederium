use mederium_desktop::{
    budget_calendar::calendar_window, budget_definitions::BudgetDefinition, storage::SqliteStore,
};
use mederium_domain::{
    budget::{
        plan_inference, BillingClass, BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit,
        InferenceEstimate, MoneyBound, PlannedReservation, RefillKind,
    },
    Error,
};

const IDS: [&str; 5] = [
    "00000000-0000-4000-8000-000000000001",
    "00000000-0000-4000-8000-000000000002",
    "00000000-0000-4000-8000-000000000003",
    "00000000-0000-4000-8000-000000000004",
    "00000000-0000-4000-8000-000000000005",
];

async fn fixture() -> SqliteStore {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let catalog = s.catalog().await.unwrap();
    let world = catalog.world.unwrap().id;
    let agent = catalog.agents[0].id.clone();
    for (index, scope) in [
        BudgetScope::Activity,
        BudgetScope::AppDaily,
        BudgetScope::AppMonthly,
        BudgetScope::WorldDaily,
        BudgetScope::WorldMonthly,
    ]
    .into_iter()
    .enumerate()
    {
        let app = matches!(scope, BudgetScope::AppDaily | BudgetScope::AppMonthly);
        s.create_budget_account(
            &BudgetDefinition {
                id: IDS[index].into(),
                owner_kind: if index == 0 {
                    BudgetOwnerKind::Agent
                } else if app {
                    BudgetOwnerKind::App
                } else {
                    BudgetOwnerKind::World
                },
                world_id: if app { None } else { Some(world.clone()) },
                agent_id: if index == 0 {
                    Some(agent.clone())
                } else {
                    None
                },
                timezone: "UTC".into(),
                spec: BudgetAccountSpec {
                    scope,
                    unit: if index == 0 {
                        BudgetUnit::Requests
                    } else {
                        BudgetUnit::MoneyNanoUsd
                    },
                    capacity: 10,
                    refill: match scope {
                        BudgetScope::Activity => RefillKind::Manual,
                        BudgetScope::AppDaily | BudgetScope::WorldDaily => RefillKind::Daily,
                        _ => RefillKind::Monthly,
                    },
                },
            },
            0,
        )
        .await
        .unwrap();
    }
    s
}

async fn freeze(s: &SqliteStore) -> Vec<PlannedReservation> {
    let agent = s.catalog().await.unwrap().agents[0].id.clone();
    let accounts = s.budget_accounts_for_agent(&agent).await.unwrap();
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
