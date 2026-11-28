use mederium_domain::{
    budget::{roll_period, roll_period_with_origin, Balance, OriginOverage, PeriodWindow},
    Error,
};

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
