use mederium_desktop::{
    budget_management::GlobalBudgetDto, management::Change, storage::SqliteStore,
};
use mederium_domain::Error;

async fn fixture() -> (SqliteStore, GlobalBudgetDto) {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let world = s.catalog().await.unwrap().world.unwrap().id;
    let d = GlobalBudgetDto {
        id: world,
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
    (s, d)
}

#[tokio::test]
async fn linked_global_limits_apply_all_four_scopes_once_through_durable_receipts() {
    let (s, d) = fixture().await;
    s.accept_management("g1", Change::GlobalBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    assert!(s.global_budget_settings(&d.id).await.unwrap().is_none());
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let current = s.global_budget_settings(&d.id).await.unwrap().unwrap();
    assert_eq!(current.app_daily, "10");
    assert_eq!(current.world_daily, "10");
    assert_eq!(current.app_monthly, "100");
    assert_eq!(current.world_monthly, "100");
    assert_eq!(current.revision, 1);
    assert!(current.linked);
    s.accept_management("g1", Change::GlobalBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    for (id, cap) in [
        (&d.app_daily_id, 10_000_000_000),
        (&d.app_monthly_id, 100_000_000_000),
        (&d.world_daily_id, 10_000_000_000),
        (&d.world_monthly_id, 100_000_000_000),
    ] {
        let p = s.current_budget_period(id).await.unwrap();
        assert_eq!(p.balance.capacity(), cap);
        assert_eq!(p.balance.granted(), cap);
    }
    assert_eq!(s.management_status("g1").await.unwrap(), "Applied");
}

#[tokio::test]
async fn app_updates_preserve_independent_world_limits_and_unapproved_current_grants() {
    let (s, d) = fixture().await;
    s.accept_management("g1", Change::GlobalBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let mut independent = s.global_budget_settings(&d.id).await.unwrap().unwrap();
    independent.linked = false;
    independent.world_daily = "4".into();
    independent.world_monthly = "50".into();
    independent.apply_current = true;
    s.accept_management("g2", Change::GlobalBudget(independent), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let mut app = s.global_budget_settings(&d.id).await.unwrap().unwrap();
    app.app_daily = "20".into();
    app.app_monthly = "200".into();
    app.apply_current = false;
    s.accept_management("g3", Change::GlobalBudget(app), 2, 2)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let current = s.global_budget_settings(&d.id).await.unwrap().unwrap();
    assert!(!current.linked);
    assert_eq!(current.world_daily, "4");
    assert_eq!(current.world_monthly, "50");
    let overview = s.budget_overview().await.unwrap();
    assert_eq!(overview.effective_daily.as_deref(), Some("4"));
    assert_eq!(overview.effective_monthly.as_deref(), Some("50"));
    let app = s.current_budget_period(&d.app_daily_id).await.unwrap();
    assert_eq!(app.balance.capacity(), 20_000_000_000);
    assert_eq!(app.balance.granted(), 10_000_000_000);
    let world = s.current_budget_period(&d.world_daily_id).await.unwrap();
    assert_eq!(world.balance.capacity(), 4_000_000_000);
    assert_eq!(world.balance.granted(), 4_000_000_000);
}

#[tokio::test]
async fn pending_global_changes_are_fifo_and_need_an_injected_clock_before_initial_period_creation()
{
    let (s, d) = fixture().await;
    s.accept_management("g1", Change::GlobalBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    let mut second = d.clone();
    second.revision = 1;
    second.linked = false;
    second.world_daily = "4".into();
    second.world_monthly = "50".into();
    second.apply_current = true;
    s.accept_management("g2", Change::GlobalBudget(second), 1, 0)
        .await
        .unwrap();
    assert_eq!(s.apply_management_boundary().await, Err(Error::GateClosed));
    assert!(s.global_budget_settings(&d.id).await.unwrap().is_none());
    assert_eq!(s.management_status("g1").await.unwrap(), "Accepted");
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    let current = s.global_budget_settings(&d.id).await.unwrap().unwrap();
    assert_eq!(current.revision, 2);
    assert_eq!(current.world_daily, "4");
    assert_eq!(
        s.current_budget_period(&d.app_daily_id)
            .await
            .unwrap()
            .balance
            .granted(),
        10_000_000_000
    );
    assert_eq!(
        s.current_budget_period(&d.world_daily_id)
            .await
            .unwrap()
            .balance
            .granted(),
        4_000_000_000
    );
}
