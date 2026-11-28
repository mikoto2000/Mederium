use mederium_desktop::{
    budget_management::ActivityBudgetDto, management::Change, storage::SqliteStore,
};
use mederium_domain::{
    budget::{ClockReading, ClockReview, ClockStatus},
    Error,
};

async fn fixture() -> (SqliteStore, String) {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let d = ActivityBudgetDto {
        id: s.catalog().await.unwrap().agents[0].id.clone(),
        account_id: uuid::Uuid::new_v4().to_string(),
        unit: "requests".into(),
        refill: "daily".into(),
        capacity: "10".into(),
        timezone: "UTC".into(),
        new_account: true,
        revision: 0,
    };
    s.accept_management("initial", Change::ActivityBudget(d.clone()), 0, 0)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(0)).await.unwrap();
    (s, d.account_id)
}

#[tokio::test]
async fn observed_adjacent_days_replenish_once_and_reopening_does_not_regrant() {
    let (s, id) = fixture().await;
    let mut session = s.budget_calendar_session().await.unwrap();
    assert_eq!(
        s.observe_budget_calendar(
            &mut session,
            ClockReading {
                utc_ms: 0,
                monotonic_ms: 0
            }
        )
        .await
        .unwrap(),
        ClockStatus::Trusted
    );
    let next = ClockReading {
        utc_ms: 86400000,
        monotonic_ms: 86400000,
    };
    assert_eq!(
        s.observe_budget_calendar(&mut session, next).await.unwrap(),
        ClockStatus::Trusted
    );
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 2);
    s.observe_budget_calendar(&mut session, next).await.unwrap();
    let mut recovered = s.budget_calendar_session().await.unwrap();
    s.observe_budget_calendar(
        &mut recovered,
        ClockReading {
            utc_ms: 86400000,
            monotonic_ms: 0,
        },
    )
    .await
    .unwrap();
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 2);
    assert_eq!(s.balance(&id).await.unwrap(), (10, 0, 0));
    assert_ne!(
        s.reserve("guard-check", &[(&id, 1)]).await,
        Err(Error::AccountingReviewRequired)
    );
}

#[tokio::test]
async fn unexplained_clock_jump_is_durable_and_cannot_be_cleared_by_restart_or_clock_reversal() {
    let (s, id) = fixture().await;
    let mut session = s.budget_calendar_session().await.unwrap();
    s.observe_budget_calendar(
        &mut session,
        ClockReading {
            utc_ms: 0,
            monotonic_ms: 0,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        s.observe_budget_calendar(
            &mut session,
            ClockReading {
                utc_ms: 86400000,
                monotonic_ms: 1
            }
        )
        .await
        .unwrap(),
        ClockStatus::Review(ClockReview::Forward)
    );
    assert_eq!(
        s.reserve("guard-check", &[(&id, 1)]).await,
        Err(Error::AccountingReviewRequired)
    );
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 1);
    let mut recovered = s.budget_calendar_session().await.unwrap();
    assert_eq!(
        s.observe_budget_calendar(
            &mut recovered,
            ClockReading {
                utc_ms: 0,
                monotonic_ms: 0
            }
        )
        .await
        .unwrap(),
        ClockStatus::Review(ClockReview::Forward)
    );
    assert_eq!(s.balance(&id).await.unwrap(), (10, 0, 0));
    assert_eq!(s.lifecycle().await.unwrap(), ("Paused".into(), false));
}

#[tokio::test]
async fn skipped_days_never_generate_a_loop_of_catchup_grants_and_stale_sessions_cannot_rewind() {
    let (s, id) = fixture().await;
    let mut session = s.budget_calendar_session().await.unwrap();
    let mut stale = s.budget_calendar_session().await.unwrap();
    s.observe_budget_calendar(
        &mut session,
        ClockReading {
            utc_ms: 0,
            monotonic_ms: 0,
        },
    )
    .await
    .unwrap();
    assert!(s
        .observe_budget_calendar(
            &mut stale,
            ClockReading {
                utc_ms: 0,
                monotonic_ms: 0
            }
        )
        .await
        .is_err());
    assert!(matches!(
        s.observe_budget_calendar(
            &mut session,
            ClockReading {
                utc_ms: 172800000,
                monotonic_ms: 172800000
            }
        )
        .await
        .unwrap(),
        ClockStatus::Review(_)
    ));
    assert_eq!(
        s.reserve("guard-check", &[(&id, 1)]).await,
        Err(Error::AccountingReviewRequired)
    );
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 1);
    assert_eq!(s.balance(&id).await.unwrap(), (10, 0, 0));
}
