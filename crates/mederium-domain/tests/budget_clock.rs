use mederium_domain::budget::{
    plan_calendar_refill, BudgetClock, ClockReading, ClockReview, ClockStatus, PeriodWindow,
    RefillDecision,
};

fn reading(utc_ms: i64, monotonic_ms: u64) -> ClockReading {
    ClockReading {
        utc_ms,
        monotonic_ms,
    }
}

#[test]
fn repeated_subthreshold_changes_cannot_accumulate_into_unapproved_credit() {
    let mut clock = BudgetClock::new();
    clock.observe(reading(0, 0));
    assert_eq!(clock.observe(reading(60000, 1)), ClockStatus::Trusted);
    assert_eq!(
        clock.observe(reading(120000, 2)),
        ClockStatus::Review(ClockReview::Forward)
    );
    assert_eq!(clock.high_water_utc_ms(), Some(60000));
}

#[test]
fn normal_elapsed_time_crosses_boundaries_but_never_replenishes_twice() {
    let mut clock = BudgetClock::new();
    assert_eq!(clock.observe(reading(0, 0)), ClockStatus::Trusted);
    assert_eq!(
        clock.observe(reading(86400000, 86400000)),
        ClockStatus::Trusted
    );
    assert_eq!(clock.high_water_utc_ms(), Some(86400000));
    let old = PeriodWindow::new(0, 86400000).unwrap();
    let next = PeriodWindow::new(86400000, 172800000).unwrap();
    assert_eq!(plan_calendar_refill(old, next), RefillDecision::Advance);
    assert_eq!(plan_calendar_refill(next, next), RefillDecision::Keep);
    assert_eq!(plan_calendar_refill(next, old), RefillDecision::Review);
    assert_eq!(
        plan_calendar_refill(old, PeriodWindow::new(172800000, 259200000).unwrap()),
        RefillDecision::Review
    );
}

#[test]
fn backward_or_unexplained_forward_clock_changes_require_explicit_review() {
    let mut clock = BudgetClock::new();
    clock.observe(reading(100000, 0));
    assert_eq!(
        clock.observe(reading(99999, 1)),
        ClockStatus::Review(ClockReview::Backward)
    );
    assert_eq!(clock.high_water_utc_ms(), Some(100000));
    clock.confirm(reading(100000, 0)).unwrap();
    assert_eq!(clock.observe(reading(100001, 1)), ClockStatus::Trusted);
    assert_eq!(
        clock.observe(reading(90000000, 2)),
        ClockStatus::Review(ClockReview::Forward)
    );
    assert_eq!(clock.high_water_utc_ms(), Some(100001));
    // A review is sticky; returning the clock to its old value cannot silently
    // authorize another send after an anomaly was reported.
    assert_eq!(
        clock.observe(reading(100002, 2)),
        ClockStatus::Review(ClockReview::Forward)
    );
    clock.confirm(reading(90000000, 3)).unwrap();
    assert_eq!(clock.observe(reading(90000001, 4)), ClockStatus::Trusted);
    assert_eq!(
        clock.observe(reading(90000002, 3)),
        ClockStatus::Review(ClockReview::Monotonic)
    );
}

#[test]
fn recovery_preserves_high_water_and_cannot_silently_credit_offline_time() {
    let mut clock = BudgetClock::recover(100000);
    assert_eq!(clock.observe(reading(100001, 0)), ClockStatus::Trusted);
    let mut clock = BudgetClock::recover(100000);
    assert_eq!(
        clock.observe(reading(200001, 0)),
        ClockStatus::Review(ClockReview::Unobserved)
    );
    assert!(clock.confirm(reading(99999, 1)).is_err());
    assert_eq!(clock.high_water_utc_ms(), Some(100000));
    clock.confirm(reading(200001, 1)).unwrap();
    assert_eq!(clock.high_water_utc_ms(), Some(200001));
}

#[test]
fn same_period_restart_can_reanchor_without_credit_but_other_anomalies_stay_sticky() {
    let mut clock = BudgetClock::recover(100000);
    assert_eq!(
        clock.observe_same_period(reading(200001, 0)),
        ClockStatus::Trusted
    );
    assert_eq!(clock.high_water_utc_ms(), Some(200001));
    assert_eq!(clock.observe(reading(200002, 1)), ClockStatus::Trusted);
    let mut old = BudgetClock::restore(Some(100000), Some(ClockReview::Unobserved));
    assert_eq!(
        old.observe_same_period(reading(200001, 0)),
        ClockStatus::Trusted
    );
    for reason in [
        ClockReview::Backward,
        ClockReview::Forward,
        ClockReview::Monotonic,
        ClockReview::PeriodGap,
    ] {
        let mut clock = BudgetClock::restore(Some(100000), Some(reason));
        assert_eq!(
            clock.observe_same_period(reading(200001, 0)),
            ClockStatus::Review(reason)
        );
    }
    let mut backward = BudgetClock::recover(100000);
    assert_eq!(
        backward.observe_same_period(reading(99999, 0)),
        ClockStatus::Review(ClockReview::Backward)
    );
}
