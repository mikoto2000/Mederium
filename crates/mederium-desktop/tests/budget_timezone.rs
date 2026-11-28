use mederium_desktop::{
    budget_management::{ActivityBudgetDto, GlobalBudgetDto},
    budget_timezone::BudgetTimezoneDto,
    management::Change,
    storage::SqliteStore,
};
use mederium_domain::{
    budget::{plan_inference, BillingClass, ClockReading, ClockStatus, InferenceEstimate},
    turn::Lifecycle,
    Error,
};

fn ms(value: &str) -> i64 {
    value.parse::<jiff::Timestamp>().unwrap().as_millisecond()
}
async fn fixture() -> (SqliteStore, GlobalBudgetDto, ActivityBudgetDto) {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let g = GlobalBudgetDto {
        id: c.world.unwrap().id,
        app_daily_id: uuid::Uuid::new_v4().to_string(),
        app_monthly_id: uuid::Uuid::new_v4().to_string(),
        world_daily_id: uuid::Uuid::new_v4().to_string(),
        world_monthly_id: uuid::Uuid::new_v4().to_string(),
        app_daily: "10".into(),
        app_monthly: "100".into(),
        world_daily: "0".into(),
        world_monthly: "0".into(),
        linked: true,
        apply_current: false,
        timezone: "UTC".into(),
        revision: 0,
    };
    let a = ActivityBudgetDto {
        id: c.agents[0].id.clone(),
        account_id: uuid::Uuid::new_v4().to_string(),
        unit: "requests".into(),
        refill: "daily".into(),
        capacity: "10".into(),
        timezone: "UTC".into(),
        new_account: true,
        revision: 0,
    };
    s.accept_management("global", Change::GlobalBudget(g.clone()), 0, 0)
        .await
        .unwrap();
    s.accept_management("activity", Change::ActivityBudget(a.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(ms("2026-11-30T12:00:00Z")))
        .await
        .unwrap();
    (s, g, a)
}

#[tokio::test]
async fn activity_cannot_override_the_shared_timezone_and_cap_edits_keep_monotonic_configuration() {
    let (s, g, a) = fixture().await;
    let start = ms("2026-11-30T12:00:00Z");
    let mut forged = s.activity_budget_settings(&a.id).await.unwrap().unwrap();
    forged.timezone = "Asia/Tokyo".into();
    s.accept_management("individual-zone", Change::ActivityBudget(forged), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(start)).await.unwrap();
    assert_eq!(
        s.management_status("individual-zone").await.unwrap(),
        "Rejected"
    );
    s.accept_management(
        "timezone",
        Change::BudgetTimezone(BudgetTimezoneDto {
            id: g.id.clone(),
            timezone: "America/New_York".into(),
            revision: 0,
        }),
        0,
        0,
    )
    .await
    .unwrap();
    s.apply_management_boundary_at(Some(start)).await.unwrap();
    let mut cap = s.global_budget_settings(&g.id).await.unwrap().unwrap();
    cap.app_daily = "20".into();
    s.accept_management("cap-pending", Change::GlobalBudget(cap), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(start)).await.unwrap();
    assert_eq!(s.management_status("cap-pending").await.unwrap(), "Applied");
    assert_eq!(
        s.current_budget_period(&g.app_daily_id)
            .await
            .unwrap()
            .balance
            .granted(),
        10_000_000_000
    );
    let mut clock = s.budget_calendar_session().await.unwrap();
    s.observe_budget_calendar(
        &mut clock,
        ClockReading {
            utc_ms: start,
            monotonic_ms: 0,
        },
    )
    .await
    .unwrap();
    let boundary = ms("2026-12-01T00:00:00Z");
    s.observe_budget_calendar(
        &mut clock,
        ClockReading {
            utc_ms: boundary,
            monotonic_ms: (boundary - start) as u64,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        s.current_budget_period(&g.app_daily_id)
            .await
            .unwrap()
            .balance
            .granted(),
        20_000_000_000
    );
    let mut cap = s.global_budget_settings(&g.id).await.unwrap().unwrap();
    cap.app_daily = "21".into();
    s.accept_management("cap-after", Change::GlobalBudget(cap), 2, 2)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(boundary))
        .await
        .unwrap();
    let preview = s
        .budget_calendar_preview(ms("2026-12-02T05:00:00Z"))
        .await
        .unwrap();
    let account = preview
        .iter()
        .find(|p| p.account_id == g.app_daily_id)
        .unwrap();
    assert!(account.configuration_revision >= 5);
    assert_eq!(account.granted, "21");
}

#[tokio::test]
async fn manual_timezone_changes_do_not_create_a_period_or_grant() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let world = c.world.unwrap().id;
    let a = ActivityBudgetDto {
        id: c.agents[0].id.clone(),
        account_id: uuid::Uuid::new_v4().to_string(),
        unit: "requests".into(),
        refill: "manual".into(),
        capacity: "10".into(),
        timezone: "UTC".into(),
        new_account: true,
        revision: 0,
    };
    s.accept_management("activity", Change::ActivityBudget(a.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    s.accept_management(
        "timezone",
        Change::BudgetTimezone(BudgetTimezoneDto {
            id: world,
            timezone: "Asia/Tokyo".into(),
            revision: 0,
        }),
        0,
        0,
    )
    .await
    .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    assert!(s.budget_timezone_transitions().await.unwrap().is_empty());
    let p = s.current_budget_period(&a.account_id).await.unwrap();
    assert_eq!(p.sequence, 1);
    assert_eq!(p.balance.granted(), 10);
    assert!(p.window.is_none());
    assert_eq!(
        s.budget_overview().await.unwrap().accounts[0].timezone,
        "Asia/Tokyo"
    );
}

#[tokio::test]
async fn shared_timezone_cuts_over_at_old_boundaries_without_regranting_a_repeated_month() {
    let (s, g, a) = fixture().await;
    let start = ms("2026-11-30T12:00:00Z");
    let boundary = ms("2026-12-01T00:00:00Z");
    let mut clock = s.budget_calendar_session().await.unwrap();
    s.observe_budget_calendar(
        &mut clock,
        ClockReading {
            utc_ms: start,
            monotonic_ms: 0,
        },
    )
    .await
    .unwrap();
    s.accept_management(
        "timezone",
        Change::BudgetTimezone(BudgetTimezoneDto {
            id: g.id.clone(),
            timezone: "America/New_York".into(),
            revision: 0,
        }),
        0,
        0,
    )
    .await
    .unwrap();
    s.apply_management_boundary_at(Some(start)).await.unwrap();
    assert_eq!(
        s.budget_timezone_settings()
            .await
            .unwrap()
            .unwrap()
            .timezone,
        "America/New_York"
    );
    assert_eq!(s.budget_timezone_transitions().await.unwrap().len(), 5);
    assert_eq!(
        s.global_budget_settings(&g.id)
            .await
            .unwrap()
            .unwrap()
            .timezone,
        "America/New_York"
    );
    assert_eq!(
        s.activity_budget_settings(&a.id)
            .await
            .unwrap()
            .unwrap()
            .timezone,
        "America/New_York"
    );
    assert_eq!(
        s.current_budget_period(&g.app_monthly_id)
            .await
            .unwrap()
            .sequence,
        1
    );
    assert_eq!(
        s.observe_budget_calendar(
            &mut clock,
            ClockReading {
                utc_ms: boundary,
                monotonic_ms: (boundary - start) as u64
            }
        )
        .await
        .unwrap(),
        ClockStatus::Trusted
    );
    let month = s.current_budget_period(&g.app_monthly_id).await.unwrap();
    assert_eq!(month.sequence, 2);
    assert_eq!(month.window.unwrap().end_ms(), ms("2027-01-01T05:00:00Z"));
    assert_eq!(month.balance.granted(), 100_000_000_000);
    let day = s.current_budget_period(&a.account_id).await.unwrap();
    assert_eq!(day.sequence, 2);
    assert_eq!(day.window.unwrap().end_ms(), ms("2026-12-02T05:00:00Z"));
    let shortly = ms("2026-12-01T05:00:00Z");
    assert_eq!(
        s.observe_budget_calendar(
            &mut clock,
            ClockReading {
                utc_ms: shortly,
                monotonic_ms: (shortly - start) as u64
            }
        )
        .await
        .unwrap(),
        ClockStatus::Trusted
    );
    assert_eq!(
        s.current_budget_period(&g.app_monthly_id)
            .await
            .unwrap()
            .sequence,
        2
    );
    assert_eq!(
        s.current_budget_period(&a.account_id)
            .await
            .unwrap()
            .sequence,
        2
    );
    assert!(s.budget_timezone_transitions().await.unwrap().is_empty());
}

#[tokio::test]
async fn timezone_change_requires_stopped_intent_and_invalidates_frozen_budget_plans() {
    let (s, g, a) = fixture().await;
    let value = BudgetTimezoneDto {
        id: g.id.clone(),
        timezone: "Asia/Tokyo".into(),
        revision: 0,
    };
    s.save_lifecycle(Lifecycle::BudgetWaiting, true)
        .await
        .unwrap();
    s.accept_management("waiting", Change::BudgetTimezone(value.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(ms("2026-11-30T12:00:00Z")))
        .await
        .unwrap();
    assert_eq!(s.management_status("waiting").await.unwrap(), "Rejected");
    s.save_lifecycle(Lifecycle::Paused, false).await.unwrap();
    let plan = plan_inference(
        &s.budget_accounts_for_agent(&a.id).await.unwrap(),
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
    s.accept_management("stopped", Change::BudgetTimezone(value), 1, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(ms("2026-11-30T12:00:00Z")))
        .await
        .unwrap();
    assert_eq!(
        s.reserve_budget_plan("stale", &plan).await,
        Err(Error::StaleBudgetSnapshot)
    );
    assert_eq!(s.balance(&a.account_id).await.unwrap(), (10, 0, 0));
}

#[tokio::test]
async fn timezone_scheduling_preserves_unknowns_and_can_be_superseded_without_new_grants() {
    let (s, g, a) = fixture().await;
    let start = ms("2026-11-30T12:00:00Z");
    let plan = plan_inference(
        &s.budget_accounts_for_agent(&a.id).await.unwrap(),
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
    s.reserve_budget_plan("unknown", &plan).await.unwrap();
    s.record_send_intent("unknown").await.unwrap();
    s.recover().await.unwrap();
    for (n, zone) in [(0, "America/New_York"), (1, "Asia/Tokyo")] {
        s.accept_management(
            &format!("tz{n}"),
            Change::BudgetTimezone(BudgetTimezoneDto {
                id: g.id.clone(),
                timezone: zone.into(),
                revision: n,
            }),
            n,
            n,
        )
        .await
        .unwrap();
        s.apply_management_boundary_at(Some(start)).await.unwrap();
    }
    assert_eq!(s.balance(&a.account_id).await.unwrap(), (10, 0, 1));
    assert_eq!(
        s.reservation_state("unknown", &a.account_id).await.unwrap(),
        "Unknown"
    );
    let mut clock = s.budget_calendar_session().await.unwrap();
    s.observe_budget_calendar(
        &mut clock,
        ClockReading {
            utc_ms: start,
            monotonic_ms: 0,
        },
    )
    .await
    .unwrap();
    let end = ms("2026-12-01T00:00:00Z");
    s.observe_budget_calendar(
        &mut clock,
        ClockReading {
            utc_ms: end,
            monotonic_ms: (end - start) as u64,
        },
    )
    .await
    .unwrap();
    let p = s.current_budget_period(&a.account_id).await.unwrap();
    assert_eq!(p.window.unwrap().end_ms(), ms("2026-12-01T15:00:00Z"));
    assert_eq!(p.balance.available().unwrap(), 9);
    s.settle("unknown", &a.account_id, 1, 1).await.unwrap();
    assert_eq!(
        s.current_budget_period(&a.account_id)
            .await
            .unwrap()
            .balance
            .available()
            .unwrap(),
        10
    );
}
