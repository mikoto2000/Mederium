use mederium_domain::{
    budget::{roll_period, roll_period_with_origin, Balance, OriginOverage, PeriodWindow},
    Error,
};

#[test]
fn timezone_transition_keeps_one_grant_across_a_repeated_civil_period_label() {
    use mederium_domain::budget::timezone_transition_window;
    let old = PeriodWindow::new(0, 100).unwrap();
    let repeated = PeriodWindow::new(50, 150).unwrap();
    let minimum_next = PeriodWindow::new(150, 250).unwrap();
    assert_eq!(
        timezone_transition_window(old, minimum_next, repeated, 100, false).unwrap(),
        PeriodWindow::new(100, 250).unwrap()
    );
    let observed_later = PeriodWindow::new(350, 450).unwrap();
    assert!(timezone_transition_window(old, minimum_next, observed_later, 400, false).is_err());
    assert_eq!(
        timezone_transition_window(old, minimum_next, observed_later, 400, true).unwrap(),
        observed_later
    );
    assert!(timezone_transition_window(old, minimum_next, repeated, 99, false).is_err());
}

#[test]
fn an_explicitly_confirmed_gap_opens_only_one_period_and_preserves_unresolved_holds() {
    use mederium_domain::budget::roll_confirmed_period_with_origin;
    let balance = Balance::new(10, 10, 0, 3, 2, 0, 0).unwrap();
    let old = PeriodWindow::new(0, 10).unwrap();
    let current = PeriodWindow::new(100, 110).unwrap();
    let rollover = roll_confirmed_period_with_origin(balance, &[], Some(old), current).unwrap();
    assert_eq!(rollover.balance.granted(), 10);
    assert_eq!(rollover.balance.available().unwrap(), 5);
    assert!(roll_confirmed_period_with_origin(balance, &[], Some(old), old).is_err());
    assert!(roll_confirmed_period_with_origin(balance, &[], Some(current), old).is_err());
}

#[test]
fn a_period_grants_fixed_capacity_and_keeps_only_unresolved_holds() {
    let balance = Balance::new(10, 25, 4, 3, 2, 1, 0).unwrap();
    let next = roll_period(
        balance,
        Some(PeriodWindow::new(0, 100).unwrap()),
        PeriodWindow::new(100, 200).unwrap(),
    )
    .unwrap();
    assert_eq!(next, Balance::new(10, 10, 0, 0, 5, 0, 0).unwrap());
    assert_eq!(balance.granted(), 25);
    assert_eq!(balance.consumed(), 4);
}

#[test]
fn rollover_carries_an_explicit_unfunded_origin_plan_without_hiding_the_deficit() {
    let balance = Balance::new(3, 3, 5, 0, 0, 0, 0).unwrap();
    let plan = roll_period_with_origin(
        balance,
        &[OriginOverage::new(3, 5, 0).unwrap()],
        None,
        PeriodWindow::new(100, 200).unwrap(),
    )
    .unwrap();
    assert_eq!(plan.funding.overages[0].unfunded(), 2);
    assert_eq!(plan.balance.granted(), 3);
    assert_eq!(balance.available(), Ok(-2));
    assert_eq!(
        plan.funding.overages[0]
            .to_carried(1, 1)
            .unwrap()
            .absorb(3, 2)
            .unwrap()
            .absorbed,
        2
    );
}

#[test]
fn duplicate_backward_overlapping_or_skipped_boundaries_do_not_grant() {
    let balance = Balance::new(10, 10, 0, 0, 0, 0, 0).unwrap();
    let current = Some(PeriodWindow::new(100, 200).unwrap());
    for (start, end) in [(100, 200), (0, 100), (150, 250), (300, 400)] {
        assert_eq!(
            roll_period(balance, current, PeriodWindow::new(start, end).unwrap()),
            Err(Error::Conflict)
        );
    }
    assert_eq!(PeriodWindow::new(1, 1), Err(Error::InvalidInput));
    assert_eq!(PeriodWindow::new(2, 1), Err(Error::InvalidInput));
}

#[test]
fn a_negative_balance_cannot_be_reset_before_unpaid_debt_is_integrated() {
    let overdrawn = Balance::new(3, 3, 5, 0, 0, 0, 0).unwrap();
    assert_eq!(
        roll_period(overdrawn, None, PeriodWindow::new(100, 200).unwrap()),
        Err(Error::BudgetInsufficient)
    );
    assert_eq!(overdrawn.available(), Ok(-2));
    assert!(roll_period(
        overdrawn.grant(2).unwrap(),
        None,
        PeriodWindow::new(100, 200).unwrap()
    )
    .is_ok());
}
