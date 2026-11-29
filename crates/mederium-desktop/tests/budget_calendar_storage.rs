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
async fn crossing_a_period_boundary_after_display_requires_a_new_clock_proposal() {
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
    s.observe_budget_calendar(
        &mut session,
        ClockReading {
            utc_ms: 172799000,
            monotonic_ms: 1,
        },
    )
    .await
    .unwrap();
    let old = s.budget_calendar_status().await.unwrap();
    let reading = ClockReading {
        utc_ms: 172800000,
        monotonic_ms: 1001,
    };
    assert_eq!(
        s.confirm_budget_calendar(&mut session, "old-period", old.revision, 172799000, reading)
            .await,
        Err(Error::Conflict)
    );
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 1);
    s.observe_budget_calendar(&mut session, reading)
        .await
        .unwrap();
    let fresh = s.budget_calendar_status().await.unwrap();
    assert!(fresh.revision > old.revision);
    s.confirm_budget_calendar(
        &mut session,
        "new-period",
        fresh.revision,
        172800000,
        reading,
    )
    .await
    .unwrap();
    assert_eq!(
        s.current_budget_period(&id)
            .await
            .unwrap()
            .window
            .unwrap()
            .start_ms(),
        172800000
    );
}

#[tokio::test]
async fn changed_capacity_invalidates_the_displayed_clock_approval_until_a_fresh_review() {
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
    s.observe_budget_calendar(
        &mut session,
        ClockReading {
            utc_ms: 172800000,
            monotonic_ms: 1,
        },
    )
    .await
    .unwrap();
    let displayed = s.budget_calendar_status().await.unwrap();
    let agent = s.catalog().await.unwrap().agents[0].id.clone();
    let mut edit = s.activity_budget_settings(&agent).await.unwrap().unwrap();
    edit.capacity = "20".into();
    s.accept_management("capacity", Change::ActivityBudget(edit), 1, 1)
        .await
        .unwrap();
    s.apply_management_boundary_at(Some(172800000))
        .await
        .unwrap();
    let reading = ClockReading {
        utc_ms: 172800000,
        monotonic_ms: 2,
    };
    assert_eq!(
        s.confirm_budget_calendar(
            &mut session,
            "stale-amount",
            displayed.revision,
            172800000,
            reading
        )
        .await,
        Err(Error::Conflict)
    );
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 1);
    s.observe_budget_calendar(&mut session, reading)
        .await
        .unwrap();
    let refreshed = s.budget_calendar_status().await.unwrap();
    assert!(refreshed.revision > displayed.revision);
    s.confirm_budget_calendar(
        &mut session,
        "reviewed-amount",
        refreshed.revision,
        172800000,
        reading,
    )
    .await
    .unwrap();
    assert_eq!(
        s.current_budget_period(&id)
            .await
            .unwrap()
            .balance
            .granted(),
        20
    );
}

#[tokio::test]
async fn confirmation_preview_is_read_only_and_names_each_finite_current_grant() {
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
    s.observe_budget_calendar(
        &mut session,
        ClockReading {
            utc_ms: 172800000,
            monotonic_ms: 1,
        },
    )
    .await
    .unwrap();
    let review = s.budget_calendar_status().await.unwrap();
    let preview = s.budget_calendar_preview(172800000).await.unwrap();
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].account_id, id);
    assert_eq!(preview[0].granted, "10");
    assert_eq!(preview[0].retained_holds, "0");
    assert_eq!(preview[0].starts_ms, 172800000);
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 1);
    assert_eq!(
        s.budget_calendar_status().await.unwrap().revision,
        review.revision
    );
    assert!(s.budget_calendar_preview(0).await.unwrap().is_empty());
    assert!(s.budget_calendar_preview(-1).await.is_err());
}

#[tokio::test]
async fn confirmed_gap_keeps_old_unknown_in_its_origin_and_late_settlement_does_not_consume_new_grants(
) {
    use mederium_desktop::budget_management::GlobalBudgetDto;
    use mederium_domain::budget::{plan_inference, BillingClass, InferenceEstimate};
    let (s, id) = fixture().await;
    let c = s.catalog().await.unwrap();
    let agent = c.agents[0].id.clone();
    let global = GlobalBudgetDto {
        id: c.world.unwrap().id,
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
    s.accept_management("globals", Change::GlobalBudget(global), 0, 0)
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
            billing: BillingClass::VerifiedNoCharge,
            max_money_nano_usd: None,
        },
        false,
    )
    .unwrap();
    s.reserve_budget_plan("old-unknown", &plan).await.unwrap();
    s.record_send_intent("old-unknown").await.unwrap();
    s.recover().await.unwrap();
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
    s.observe_budget_calendar(
        &mut session,
        ClockReading {
            utc_ms: 172800000,
            monotonic_ms: 1,
        },
    )
    .await
    .unwrap();
    let review = s.budget_calendar_status().await.unwrap();
    s.confirm_budget_calendar(
        &mut session,
        "approve",
        review.revision,
        172800000,
        ClockReading {
            utc_ms: 172800000,
            monotonic_ms: 2,
        },
    )
    .await
    .unwrap();
    let period = s.current_budget_period(&id).await.unwrap();
    assert_eq!(period.sequence, 2);
    assert_eq!(period.balance.carried_holds(), 1);
    assert_eq!(period.balance.available().unwrap(), 9);
    assert_eq!(
        s.reservation_state("old-unknown", &id).await.unwrap(),
        "Unknown"
    );
    assert_eq!(
        s.reserve("guard-probe", &[(&id, 1)]).await,
        Err(Error::GateClosed)
    );
    s.settle("old-unknown", &id, 1, 1).await.unwrap();
    let period = s.current_budget_period(&id).await.unwrap();
    assert_eq!(period.balance.available().unwrap(), 10);
    assert_eq!(period.balance.consumed(), 0);
    assert_eq!(s.budget_period(&id, 1).await.unwrap().balance.consumed(), 1);
}

#[tokio::test]
async fn explicit_clock_confirmation_grants_only_current_period_once_and_preserves_other_guards() {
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
    s.observe_budget_calendar(
        &mut session,
        ClockReading {
            utc_ms: 172800000,
            monotonic_ms: 1,
        },
    )
    .await
    .unwrap();
    let review = s.budget_calendar_status().await.unwrap();
    assert!(review.review.is_some());
    s.set_guard("independent-review", true).await.unwrap();
    let reading = ClockReading {
        utc_ms: 172800000,
        monotonic_ms: 2,
    };
    s.confirm_budget_calendar(&mut session, "approve", review.revision, 172800000, reading)
        .await
        .unwrap();
    s.confirm_budget_calendar(&mut session, "approve", review.revision, 172800000, reading)
        .await
        .unwrap();
    assert_eq!(
        s.confirm_budget_calendar(&mut session, "approve", review.revision, 172800001, reading)
            .await,
        Err(Error::Conflict)
    );
    let p = s.current_budget_period(&id).await.unwrap();
    assert_eq!(p.sequence, 2);
    assert_eq!(p.window.unwrap().start_ms(), 172800000);
    assert_eq!(p.balance.granted(), 10);
    assert!(s.budget_calendar_status().await.unwrap().review.is_none());
    assert_eq!(
        s.reserve("still-blocked", &[(&id, 1)]).await,
        Err(Error::AccountingReviewRequired)
    );
    assert_eq!(s.lifecycle().await.unwrap(), ("Paused".into(), false));
}

#[tokio::test]
async fn stale_or_unseen_clock_confirmation_cannot_clear_a_guard_or_create_a_period() {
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
    s.observe_budget_calendar(
        &mut session,
        ClockReading {
            utc_ms: 172800000,
            monotonic_ms: 1,
        },
    )
    .await
    .unwrap();
    let review = s.budget_calendar_status().await.unwrap();
    assert_eq!(
        s.confirm_budget_calendar(
            &mut session,
            "stale",
            review.revision - 1,
            172800000,
            ClockReading {
                utc_ms: 172800000,
                monotonic_ms: 2
            }
        )
        .await,
        Err(Error::Conflict)
    );
    assert_eq!(
        s.confirm_budget_calendar(
            &mut session,
            "unseen",
            review.revision,
            172800000,
            ClockReading {
                utc_ms: 172900000,
                monotonic_ms: 2
            }
        )
        .await,
        Err(Error::Conflict)
    );
    assert!(s
        .confirm_budget_calendar(
            &mut session,
            "backdated",
            review.revision,
            -1,
            ClockReading {
                utc_ms: -1,
                monotonic_ms: 2
            }
        )
        .await
        .is_err());
    assert!(s.budget_calendar_status().await.unwrap().review.is_some());
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 1);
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

#[tokio::test]
async fn same_period_restart_preserves_balance_and_removes_only_its_old_unobserved_guard() {
    let (s, id) = fixture().await;
    let mut live = s.budget_calendar_session().await.unwrap();
    s.observe_budget_calendar(
        &mut live,
        ClockReading {
            utc_ms: 0,
            monotonic_ms: 0,
        },
    )
    .await
    .unwrap();
    let before = s.current_budget_period(&id).await.unwrap();
    let mut restarted = s.budget_calendar_session().await.unwrap();
    assert_eq!(
        s.observe_budget_calendar(
            &mut restarted,
            ClockReading {
                utc_ms: 120001,
                monotonic_ms: 0
            }
        )
        .await
        .unwrap(),
        ClockStatus::Trusted
    );
    assert_eq!(
        s.current_budget_period(&id).await.unwrap().sequence,
        before.sequence
    );
    assert_eq!(s.balance(&id).await.unwrap(), (10, 0, 0));
    assert!(s.budget_calendar_status().await.unwrap().review.is_none());
    s.set_guard("independent-review", true).await.unwrap();
    let mut restarted = s.budget_calendar_session().await.unwrap();
    assert_eq!(
        s.observe_budget_calendar(
            &mut restarted,
            ClockReading {
                utc_ms: 240002,
                monotonic_ms: 0
            }
        )
        .await
        .unwrap(),
        ClockStatus::Trusted
    );
    assert_eq!(
        s.reserve("still-guarded", &[(&id, 1)]).await,
        Err(Error::AccountingReviewRequired)
    );
    let mut restarted = s.budget_calendar_session().await.unwrap();
    assert_eq!(
        s.observe_budget_calendar(
            &mut restarted,
            ClockReading {
                utc_ms: 86400000,
                monotonic_ms: 0
            }
        )
        .await
        .unwrap(),
        ClockStatus::Review(ClockReview::Unobserved)
    );
    assert_eq!(
        s.current_budget_period(&id).await.unwrap().sequence,
        before.sequence
    );
}

#[tokio::test]
async fn an_offline_period_change_cannot_be_auto_cleared_by_returning_to_the_old_period() {
    let (s, id) = fixture().await;
    let mut live = s.budget_calendar_session().await.unwrap();
    s.observe_budget_calendar(
        &mut live,
        ClockReading {
            utc_ms: 0,
            monotonic_ms: 0,
        },
    )
    .await
    .unwrap();
    let mut restored = s.budget_calendar_session().await.unwrap();
    assert_eq!(
        s.observe_budget_calendar(
            &mut restored,
            ClockReading {
                utc_ms: 86400000,
                monotonic_ms: 0
            }
        )
        .await
        .unwrap(),
        ClockStatus::Review(ClockReview::Unobserved)
    );
    let mut restored = s.budget_calendar_session().await.unwrap();
    assert_eq!(
        s.observe_budget_calendar(
            &mut restored,
            ClockReading {
                utc_ms: 120001,
                monotonic_ms: 0
            }
        )
        .await
        .unwrap(),
        ClockStatus::Review(ClockReview::Unobserved)
    );
    assert_eq!(s.current_budget_period(&id).await.unwrap().sequence, 1);
}
