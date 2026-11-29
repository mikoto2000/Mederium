use mederium_desktop::{
    budget_management::ActivityBudgetDto, management::Change, storage::SqliteStore,
};

#[tokio::test]
async fn overview_distinguishes_current_holds_old_unknown_debt_and_negative_balances() {
    use mederium_desktop::budget_management::GlobalBudgetDto;
    use mederium_domain::budget::{
        plan_inference, BillingClass, InferenceEstimate, MoneyBound, PeriodWindow,
    };
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let agent = c.agents[0].id.clone();
    let g = GlobalBudgetDto {
        id: c.world.unwrap().id,
        app_daily_id: uuid::Uuid::new_v4().to_string(),
        app_monthly_id: uuid::Uuid::new_v4().to_string(),
        world_daily_id: uuid::Uuid::new_v4().to_string(),
        world_monthly_id: uuid::Uuid::new_v4().to_string(),
        app_daily: "0.000000010".into(),
        app_monthly: "0.000000100".into(),
        world_daily: "0".into(),
        world_monthly: "0".into(),
        linked: true,
        apply_current: false,
        timezone: "UTC".into(),
        revision: 0,
    };
    s.accept_management("global", Change::GlobalBudget(g.clone()), 0, 0)
        .await
        .unwrap();
    s.accept_management(
        "activity",
        Change::ActivityBudget(ActivityBudgetDto {
            id: agent.clone(),
            account_id: uuid::Uuid::new_v4().to_string(),
            unit: "requests".into(),
            refill: "manual".into(),
            capacity: "10".into(),
            timezone: "UTC".into(),
            new_account: true,
            revision: 0,
        }),
        0,
        0,
    )
    .await
    .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let plan = plan_inference(
        &s.budget_accounts_for_agent(&agent).await.unwrap(),
        &InferenceEstimate {
            input_tokens: 1,
            max_output_tokens: 1,
            context_limit: 10,
            token_bound_guaranteed: false,
            billing: BillingClass::Paid,
            max_money_nano_usd: Some(MoneyBound::FixedRequest(3)),
        },
        false,
    )
    .unwrap();
    s.reserve_budget_plan("unknown", &plan).await.unwrap();
    s.record_send_intent("unknown").await.unwrap();
    s.recover().await.unwrap();
    let before = s.budget_overview().await.unwrap();
    let normal = serde_json::to_value(&before).unwrap();
    assert!(normal["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .all(|account| account["energy"].as_u64().is_some_and(|value| value <= 100)));
    assert_eq!(before.effective_daily.as_deref(), Some("0.00000001"));
    assert_eq!(before.effective_monthly.as_deref(), Some("0.0000001"));
    let a = before
        .accounts
        .iter()
        .find(|a| a.id == g.app_daily_id)
        .unwrap();
    assert_eq!(a.held, "0.000000003");
    assert_eq!(a.unknown, a.held);
    assert_eq!(a.carried_holds, "0");
    let p = s.current_budget_period(&g.app_daily_id).await.unwrap();
    s.advance_budget_period(
        "next-day",
        &g.app_daily_id,
        p.revision,
        PeriodWindow::new(86400000, 172800000).unwrap(),
    )
    .await
    .unwrap();
    let middle = s.budget_overview().await.unwrap();
    let a = middle
        .accounts
        .iter()
        .find(|a| a.id == g.app_daily_id)
        .unwrap();
    assert_eq!(a.held, "0");
    assert_eq!(a.carried_holds, "0.000000003");
    assert_eq!(a.unknown, a.carried_holds);
    s.settle("unknown", &g.app_daily_id, 1, 5).await.unwrap();
    s.settle("unknown", &g.app_monthly_id, 1, 110)
        .await
        .unwrap();
    let after = s.budget_overview().await.unwrap();
    let a = after
        .accounts
        .iter()
        .find(|a| a.id == g.app_daily_id)
        .unwrap();
    assert_eq!(a.available, "0.000000008");
    assert_eq!(a.consumed, "0");
    assert_eq!(a.absorbed_debt, "0.000000002");
    assert_eq!(a.unknown, "0");
    assert_eq!(a.carried_holds, "0");
    let a = after
        .accounts
        .iter()
        .find(|a| a.id == g.app_monthly_id)
        .unwrap();
    assert_eq!(a.available, "-0.00000001");
    assert_eq!(a.consumed, "0.00000011");
    assert_eq!(a.energy, 0);
}

#[tokio::test]
async fn overview_separates_real_accounts_from_mock_and_preserves_exact_amounts_and_archives() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let agent = s.catalog().await.unwrap().agents[0].id.clone();
    s.set_member("join", &agent, true, 0).await.unwrap();
    assert!(s.budget_overview().await.unwrap().accounts.is_empty());
    let d = ActivityBudgetDto {
        id: agent.clone(),
        account_id: uuid::Uuid::new_v4().to_string(),
        unit: "money".into(),
        refill: "manual".into(),
        capacity: "9223372036.854775807".into(),
        timezone: "UTC".into(),
        new_account: true,
        revision: 0,
    };
    s.accept_management("initial", Change::ActivityBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let view = s.budget_overview().await.unwrap();
    assert_eq!(view.accounts.len(), 1);
    let a = &view.accounts[0];
    assert_eq!(a.capacity, "9223372036.854775807");
    assert_eq!(a.available, a.capacity);
    assert_eq!(a.consumed, "0");
    assert_eq!(a.energy, 100);
    let wire = serde_json::to_value(&view).unwrap();
    assert_eq!(
        wire["accounts"][0]["available"].as_str(),
        Some("9223372036.854775807")
    );
    let mut changed = s.activity_budget_settings(&agent).await.unwrap().unwrap();
    changed.new_account = true;
    changed.account_id = uuid::Uuid::new_v4().to_string();
    changed.unit = "requests".into();
    changed.capacity = "10".into();
    s.accept_management("switch", Change::ActivityBudget(changed.clone()), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let view = s.budget_overview().await.unwrap();
    assert_eq!(view.accounts.len(), 2);
    assert!(
        !view
            .accounts
            .iter()
            .find(|a| a.id == d.account_id)
            .unwrap()
            .active
    );
    assert_eq!(view.activities[0].account_id, changed.account_id);
    assert!(!view.activities[0].new_account);
    assert!(view.global.is_none());
}
