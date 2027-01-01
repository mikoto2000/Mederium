use mederium_domain::{
    resources::{usage::*, world::*},
    Error,
};
fn bound(n: i64) -> ReservationBound {
    ReservationBound::new(0, n, n, Some(BoundEvidence::VerifiedEnvelope)).unwrap()
}

#[test]
fn world_requires_explicit_policy_and_keeps_manual_distinct_from_unlimited() {
    let budget = TokenBudget::new(Policy::Unconfirmed, 0, 0).unwrap();
    assert_eq!(
        budget.admit(&[bound(1)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    let policy = Policy::capped(100, Cycle::Manual).unwrap();
    assert_eq!(
        policy,
        Policy::Capped {
            capacity: 100,
            cycle: Cycle::Manual
        }
    );
    assert!(Policy::capped(0, Cycle::Daily).is_err());
}
#[test]
fn a_cohort_is_admitted_all_at_once_or_not_at_all() {
    let budget = TokenBudget::new(Policy::capped(100, Cycle::Daily).unwrap(), 20, 10).unwrap();
    assert_eq!(budget.available(), Ok(Some(70)));
    assert_eq!(
        budget.admit(&[bound(30), bound(40)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    assert_eq!(
        budget.admit(&[bound(30), bound(41)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    assert_eq!(
        budget.admit(&[bound(40), bound(30)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    assert_eq!(budget.held(), 10);
}
#[test]
fn uncapped_still_obeys_guards_and_checked_quantities() {
    let budget = TokenBudget::new(Policy::Uncapped, 1000, 1000).unwrap();
    assert_eq!(budget.available(), Ok(None));
    assert_eq!(
        budget.admit(&[bound(2)], true),
        Ok(Admission::Blocked(Block::Guarded))
    );
    assert_eq!(
        budget.admit(&[bound(2)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    assert_eq!(
        budget.admit(&[bound(i64::MAX), bound(1)], false),
        Err(Error::Overflow)
    );
    assert!(TokenBudget::new(Policy::Uncapped, -1, 0).is_err());
}
#[test]
fn cap_changes_keep_usage_and_holds_including_an_unlimited_period() {
    let budget = TokenBudget::new(Policy::Uncapped, 80, 30).unwrap();
    let limited = budget
        .reconfigure(Policy::capped(100, Cycle::Monthly).unwrap())
        .unwrap();
    assert_eq!(limited.available(), Ok(Some(-10)));
    assert_eq!(limited.consumed(), 80);
    assert_eq!(limited.held(), 30);
    assert_eq!(
        limited.admit(&[bound(1)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    assert_eq!(
        limited
            .reconfigure(Policy::capped(200, Cycle::Monthly).unwrap())
            .unwrap()
            .available(),
        Ok(Some(90))
    );
}
#[test]
fn unknown_settlement_retains_the_hold_and_overruns_are_not_clipped() {
    let budget = TokenBudget::new(Policy::capped(100, Cycle::Manual).unwrap(), 20, 60).unwrap();
    let unknown = NormalizedUsage::resolve(Report::Missing, None, None).unwrap();
    assert_eq!(
        budget.settle(60, 60, 0, unknown),
        Ok(SettlementPlan::Unknown)
    );
    let known = NormalizedUsage::resolve(
        Report::Valid(ReportedUsage::new(Some(70), Some(20), None, None, Some(90)).unwrap()),
        None,
        None,
    )
    .unwrap();
    let plan = budget.settle(60, 60, 0, known).unwrap();
    assert_eq!(
        plan,
        SettlementPlan::Known {
            consumed: 110,
            held: 0,
            delta: 90,
            overrun: true
        }
    );
    let corrected = TokenBudget::new(budget.policy(), 110, 0).unwrap();
    assert_eq!(corrected.available(), Ok(Some(-10)));
    assert_eq!(
        corrected.settle(60, 0, 90, known),
        Ok(SettlementPlan::Known {
            consumed: 110,
            held: 0,
            delta: 0,
            overrun: true
        })
    );
}
#[test]
fn low_energy_recovery_requires_real_world_headroom() {
    let policy = Policy::capped(100, Cycle::Manual).unwrap();
    assert_eq!(
        TokenBudget::new(policy, 90, 0)
            .unwrap()
            .recovery_admission(&[bound(11), bound(20)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    assert_eq!(
        TokenBudget::new(policy, 90, 0)
            .unwrap()
            .recovery_admission(&[bound(20), bound(10)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    assert_eq!(
        TokenBudget::new(policy, 0, 0)
            .unwrap()
            .recovery_admission(&[], false),
        Ok(Admission::Blocked(Block::NoEligibleResident))
    );
}
#[test]
fn dormant_resume_preserves_explicit_intent_and_guards() {
    let mut run = WorldRun::stopped();
    run.start().unwrap();
    run.dormant();
    assert_eq!(run.state(), RunState::Dormant);
    assert!(!run.budget_changed(true, true));
    assert!(!run.budget_changed(false, false));
    assert!(run.budget_changed(true, false));
    run.dormant();
    run.pause();
    assert!(!run.budget_changed(true, false));
    assert_eq!(run.state(), RunState::Paused);
    run.start().unwrap();
    run.dormant();
    run.stop();
    assert!(!run.budget_changed(true, false));
    assert_eq!(WorldRun::recovered().state(), RunState::Paused);
    assert!(!WorldRun::recovered().run_intent());
}

#[test]
fn alert_threshold_rule_is_pure_exact_and_independent_of_calendar_or_run_intent() {
    let budget =
        |c, h| TokenBudget::new(Policy::capped(1000, Cycle::Manual).unwrap(), c, h).unwrap();
    // Issue #340: the budget threshold alert is retired; only input checks remain.
    assert_eq!(budget(799, 0).alert_due(true, 20), Ok(false));
    assert_eq!(budget(799, 1).alert_due(true, 20), Ok(false));
    assert_eq!(budget(1000, 0).alert_due(false, 20), Ok(false));
    assert_eq!(budget(0, 0).alert_due(true, 101), Err(Error::InvalidInput));
    assert_eq!(
        TokenBudget::new(Policy::Uncapped, i64::MAX, i64::MAX)
            .unwrap()
            .alert_due(true, 100),
        Ok(false)
    );
    assert_eq!(
        TokenBudget::new(Policy::Unconfirmed, 0, 0)
            .unwrap()
            .alert_due(true, 100),
        Ok(false)
    );
    assert_eq!(
        TokenBudget::new(Policy::capped(1, Cycle::Daily).unwrap(), i64::MAX, i64::MAX)
            .unwrap()
            .alert_due(true, 0),
        Ok(false)
    );
}

// Issue #340: the product no longer asks for a world budget before observation.
// Without an explicit policy the world must still admit new requests, and a
// spent cap must not block them.
#[test]
fn world_without_budget_configuration_admits_requests() {
    let budget = TokenBudget::new(Policy::Unconfirmed, 0, 0).unwrap();
    assert_eq!(
        budget.admit(&[bound(40)], false),
        Ok(Admission::Ready { hold: 0 })
    );
}

#[test]
fn depleted_world_cap_no_longer_blocks_or_alerts() {
    let budget = TokenBudget::new(Policy::capped(1000, Cycle::Manual).unwrap(), 1000, 0).unwrap();
    assert_eq!(
        budget.admit(&[bound(40)], false),
        Ok(Admission::Ready { hold: 0 })
    );
    assert_eq!(budget.alert_due(true, 20), Ok(false));
}
