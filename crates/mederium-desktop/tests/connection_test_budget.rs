use mederium_desktop::{
    budget_management::{ActivityBudgetDto, BudgetGrantDto, GlobalBudgetDto},
    management::Change,
    storage::SqliteStore,
};
use mederium_domain::{
    budget::{plan_inference, BillingClass, InferenceEstimate},
    Error,
};
async fn fixture() -> (SqliteStore, ActivityBudgetDto) {
    let store = SqliteStore::memory().await.unwrap();
    store.load_samples().await.unwrap();
    let world = store.catalog().await.unwrap().world.unwrap().id;
    let global = GlobalBudgetDto {
        id: world.clone(),
        app_daily_id: uuid::Uuid::new_v4().to_string(),
        app_monthly_id: uuid::Uuid::new_v4().to_string(),
        world_daily_id: uuid::Uuid::new_v4().to_string(),
        world_monthly_id: uuid::Uuid::new_v4().to_string(),
        app_daily: "0".into(),
        app_monthly: "0".into(),
        world_daily: "0".into(),
        world_monthly: "0".into(),
        linked: true,
        apply_current: false,
        timezone: "UTC".into(),
        revision: 0,
    };
    store
        .accept_management("globals", Change::GlobalBudget(global), 0, 0)
        .await
        .unwrap();
    store.apply_management_boundary_at(Some(0)).await.unwrap();
    (
        store,
        ActivityBudgetDto {
            id: world,
            account_id: uuid::Uuid::new_v4().to_string(),
            unit: "requests".into(),
            refill: "manual".into(),
            capacity: "10".into(),
            timezone: "UTC".into(),
            new_account: true,
            revision: 0,
        },
    )
}
#[tokio::test]
async fn dedicated_test_budget_uses_five_real_scopes_and_capacity_edits_do_not_grant() {
    let (store, value) = fixture().await;
    assert!(matches!(
        store.budget_accounts_for_connection_test(&value.id).await,
        Err(Error::GateClosed)
    ));
    store
        .accept_management(
            "test-budget",
            Change::ConnectionTestBudget(value.clone()),
            0,
            0,
        )
        .await
        .unwrap();
    store.apply_management_boundary_at(Some(0)).await.unwrap();
    store
        .accept_management(
            "test-budget",
            Change::ConnectionTestBudget(value.clone()),
            0,
            0,
        )
        .await
        .unwrap();
    store.apply_management_boundary_at(Some(0)).await.unwrap();
    assert_eq!(store.balance(&value.account_id).await.unwrap(), (10, 0, 0));
    let accounts = store
        .budget_accounts_for_connection_test(&value.id)
        .await
        .unwrap();
    assert_eq!(accounts.len(), 5);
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
    store
        .reserve_budget_plan("connection-only", &plan)
        .await
        .unwrap();
    store.record_send_intent("connection-only").await.unwrap();
    store.recover().await.unwrap();
    let mut edited = store
        .connection_test_budget_settings(&value.id)
        .await
        .unwrap()
        .unwrap();
    edited.capacity = "20".into();
    store
        .accept_management("capacity", Change::ConnectionTestBudget(edited), 1, 1)
        .await
        .unwrap();
    store.apply_management_boundary_at(Some(0)).await.unwrap();
    assert_eq!(store.balance(&value.account_id).await.unwrap(), (10, 0, 1));
    store
        .accept_management(
            "grant",
            Change::BudgetGrant(BudgetGrantDto {
                id: value.account_id.clone(),
                unit: "requests".into(),
                amount: "2".into(),
                revision: 0,
            }),
            0,
            0,
        )
        .await
        .unwrap();
    store.apply_management_boundary_at(Some(0)).await.unwrap();
    assert_eq!(store.balance(&value.account_id).await.unwrap(), (12, 0, 1));
    assert_eq!(
        store.budget_overview().await.unwrap().connection_tests[0].capacity,
        "20"
    );
}
#[tokio::test]
async fn unit_switch_preserves_old_unknown_and_does_not_modify_agent_budget() {
    let (store, value) = fixture().await;
    store
        .accept_management(
            "test-budget",
            Change::ConnectionTestBudget(value.clone()),
            0,
            0,
        )
        .await
        .unwrap();
    store.apply_management_boundary_at(Some(0)).await.unwrap();
    let accounts = store
        .budget_accounts_for_connection_test(&value.id)
        .await
        .unwrap();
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
    store
        .reserve_budget_plan("switch-origin", &plan)
        .await
        .unwrap();
    store.record_send_intent("switch-origin").await.unwrap();
    store.recover().await.unwrap();
    let mut edited = store
        .connection_test_budget_settings(&value.id)
        .await
        .unwrap()
        .unwrap();
    edited.new_account = true;
    edited.account_id = uuid::Uuid::new_v4().to_string();
    edited.unit = "money".into();
    edited.capacity = "0.000000001".into();
    let new_id = edited.account_id.clone();
    store
        .accept_management("switch", Change::ConnectionTestBudget(edited), 1, 1)
        .await
        .unwrap();
    store.apply_management_boundary_at(Some(0)).await.unwrap();
    assert_eq!(store.balance(&value.account_id).await.unwrap(), (10, 0, 1));
    assert_eq!(store.balance(&new_id).await.unwrap(), (1, 0, 0));
    assert_eq!(
        store
            .reservation_state("switch-origin", &value.account_id)
            .await
            .unwrap(),
        "Unknown"
    );
    let agent = &store.catalog().await.unwrap().agents[0].id;
    assert!(store
        .activity_budget_settings(agent)
        .await
        .unwrap()
        .is_none());
}
