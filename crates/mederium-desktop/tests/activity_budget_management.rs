use mederium_desktop::{
    budget_definitions::BudgetDefinition,
    budget_management::{ActivityBudgetDto, BudgetGrantDto},
    management::Change,
    storage::SqliteStore,
};
use mederium_domain::{
    budget::{
        plan_inference, BillingClass, BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit,
        InferenceEstimate, RefillKind,
    },
    turn::Lifecycle,
};

async fn fixture() -> (SqliteStore, ActivityBudgetDto) {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let world = c.world.unwrap().id;
    let agent = c.agents[0].id.clone();
    for scope in [
        BudgetScope::AppDaily,
        BudgetScope::AppMonthly,
        BudgetScope::WorldDaily,
        BudgetScope::WorldMonthly,
    ] {
        let app = matches!(scope, BudgetScope::AppDaily | BudgetScope::AppMonthly);
        s.create_budget_account(
            &BudgetDefinition {
                id: uuid::Uuid::new_v4().to_string(),
                owner_kind: if app {
                    BudgetOwnerKind::App
                } else {
                    BudgetOwnerKind::World
                },
                world_id: if app { None } else { Some(world.clone()) },
                agent_id: None,
                spec: BudgetAccountSpec {
                    scope,
                    unit: BudgetUnit::MoneyNanoUsd,
                    refill: if matches!(scope, BudgetScope::AppDaily | BudgetScope::WorldDaily) {
                        RefillKind::Daily
                    } else {
                        RefillKind::Monthly
                    },
                    capacity: 0,
                },
                timezone: "UTC".into(),
            },
            0,
        )
        .await
        .unwrap();
    }
    let d = ActivityBudgetDto {
        id: agent,
        account_id: uuid::Uuid::new_v4().to_string(),
        unit: "requests".into(),
        refill: "manual".into(),
        capacity: "10".into(),
        timezone: "UTC".into(),
        new_account: true,
        revision: 0,
    };
    (s, d)
}

async fn reserve(s: &SqliteStore, agent: &str, id: &str) {
    let accounts = s.budget_accounts_for_agent(agent).await.unwrap();
    let plan = plan_inference(
        &accounts,
        &InferenceEstimate {
            input_tokens: 1,
            max_output_tokens: 1,
            context_limit: 10,
            token_bound_guaranteed: false,
            billing: BillingClass::VerifiedNoCharge,
            max_money_nano_usd: None,
        },
        false,
    )
    .unwrap();
    s.reserve_budget_plan(id, &plan).await.unwrap();
    s.record_send_intent(id).await.unwrap();
}

#[tokio::test]
async fn capacity_edits_keep_past_usage_and_grants_are_positive_exactly_once() {
    let (s, d) = fixture().await;
    s.accept_management("a1", Change::ActivityBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    reserve(&s, &d.id, "used").await;
    for a in s.budget_accounts_for_agent(&d.id).await.unwrap() {
        s.settle(
            "used",
            &a.id,
            1,
            if a.scope == BudgetScope::Activity {
                1
            } else {
                0
            },
        )
        .await
        .unwrap();
    }
    let mut edit = s.activity_budget_settings(&d.id).await.unwrap().unwrap();
    edit.new_account = false;
    edit.capacity = "20".into();
    s.accept_management("a2", Change::ActivityBudget(edit), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let p = s.current_budget_period(&d.account_id).await.unwrap();
    assert_eq!(p.balance.capacity(), 20);
    assert_eq!(p.balance.granted(), 10);
    assert_eq!(p.balance.consumed(), 1);
    let grant = BudgetGrantDto {
        id: d.account_id.clone(),
        unit: "requests".into(),
        amount: "5".into(),
        revision: 0,
    };
    s.accept_management("grant", Change::BudgetGrant(grant.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    s.accept_management("grant", Change::BudgetGrant(grant), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let p = s.current_budget_period(&d.account_id).await.unwrap();
    assert_eq!(p.balance.granted(), 15);
    assert_eq!(p.balance.consumed(), 1);
    assert_eq!(p.balance.energy(), 70);
}

#[tokio::test]
async fn unit_changes_require_a_stopped_new_account_and_preserve_old_unknown_holds() {
    let (s, d) = fixture().await;
    s.accept_management("a1", Change::ActivityBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    reserve(&s, &d.id, "unknown").await;
    s.recover().await.unwrap();
    let mut change = s.activity_budget_settings(&d.id).await.unwrap().unwrap();
    change.unit = "tokens".into();
    change.capacity = "20".into();
    change.new_account = false;
    s.accept_management("relabel", Change::ActivityBudget(change.clone()), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    assert_eq!(s.management_status("relabel").await.unwrap(), "Rejected");
    change.account_id = uuid::Uuid::new_v4().to_string();
    change.new_account = true;
    s.save_lifecycle(Lifecycle::Running, true).await.unwrap();
    s.accept_management("running", Change::ActivityBudget(change.clone()), 2, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    assert_eq!(s.management_status("running").await.unwrap(), "Rejected");
    s.save_lifecycle(Lifecycle::Paused, false).await.unwrap();
    s.accept_management("switch", Change::ActivityBudget(change.clone()), 3, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let current = s.activity_budget_settings(&d.id).await.unwrap().unwrap();
    assert_eq!(current.account_id, change.account_id);
    assert_eq!(current.revision, 4);
    let accounts = s.budget_accounts_for_agent(&d.id).await.unwrap();
    assert_eq!(accounts[0].unit, BudgetUnit::Tokens);
    assert_eq!(accounts[0].balance.granted(), 20);
    assert_eq!(s.balance(&d.account_id).await.unwrap(), (10, 0, 1));
    assert_eq!(
        s.reservation_state("unknown", &d.account_id).await.unwrap(),
        "Unknown"
    );
}

#[tokio::test]
async fn forged_units_or_global_money_accounts_cannot_use_the_activity_grant_command() {
    let (s, d) = fixture().await;
    s.accept_management("a1", Change::ActivityBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let wrong = BudgetGrantDto {
        id: d.account_id.clone(),
        unit: "money".into(),
        amount: "1".into(),
        revision: 0,
    };
    s.accept_management("wrong-unit", Change::BudgetGrant(wrong), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    assert_eq!(s.management_status("wrong-unit").await.unwrap(), "Rejected");
    let app = s.budget_accounts_for_agent(&d.id).await.unwrap()[1]
        .id
        .clone();
    s.accept_management(
        "global",
        Change::BudgetGrant(BudgetGrantDto {
            id: app.clone(),
            unit: "money".into(),
            amount: "1".into(),
            revision: 0,
        }),
        0,
        0,
    )
    .await
    .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    assert_eq!(s.management_status("global").await.unwrap(), "Rejected");
    assert_eq!(s.balance(&d.account_id).await.unwrap(), (10, 0, 0));
    assert_eq!(s.balance(&app).await.unwrap(), (0, 0, 0));
}
