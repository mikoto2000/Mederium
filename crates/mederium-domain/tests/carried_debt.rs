use mederium_domain::{budget::CarriedDebt, Error};

#[test]
fn old_overage_is_absorbed_once_and_only_the_remainder_carries() {
    let debt = CarriedDebt::new(1, 3).unwrap();
    let known = debt.revise(5, 1, 2).unwrap();
    assert_eq!(known.refund, 0);
    assert_eq!(known.debt.target(), 2);
    let paid = known.debt.absorb(10, 2).unwrap();
    assert_eq!(paid.absorbed, 2);
    assert_eq!(paid.debt.unabsorbed(), 0);
    assert_eq!(paid.debt.absorb(10, 3).unwrap().absorbed, 0);
    assert_eq!(paid.debt.actual(), 5); // Debt is not another invoice.

    let large = CarriedDebt::new(1, 3)
        .unwrap()
        .revise(28, 1, 2)
        .unwrap()
        .debt;
    let mut current = large;
    for (period, expected, remaining) in [(2, 10, 15), (3, 10, 5), (4, 5, 0), (5, 0, 0)] {
        let next = current.absorb(10, period).unwrap();
        assert_eq!(next.absorbed, expected);
        assert_eq!(next.debt.unabsorbed(), remaining);
        assert_eq!(next.debt.net_absorbed() + remaining, next.debt.target());
        current = next.debt;
    }
}

#[test]
fn downward_corrections_remove_unabsorbed_debt_before_refunding_latest_allocations() {
    let initial = CarriedDebt::new(1, 3)
        .unwrap()
        .revise(28, 1, 2)
        .unwrap()
        .debt;
    let first = initial.absorb(10, 2).unwrap().debt;
    let corrected = first.revise(23, 2, 3).unwrap(); // target25 -> 20, unpaid15 -> 10
    assert_eq!(corrected.refund, 0);
    assert!(corrected.reversed.is_empty());
    assert_eq!(corrected.debt.unabsorbed(), 10);
    let second = corrected.debt.absorb(6, 3).unwrap().debt;
    let corrected = second.revise(11, 3, 4).unwrap(); // target20 -> 8; unpaid4 then refund8
    assert_eq!(corrected.refund, 8);
    assert_eq!(corrected.reversed, vec![(3, 6), (2, 2)]);
    assert_eq!(corrected.debt.net_absorbed(), 8);
    assert_eq!(corrected.debt.unabsorbed(), 0);
    let replay = corrected.debt.revise(11, 3, 4).unwrap();
    assert_eq!(replay.refund, 0);
    assert!(replay.reversed.is_empty());
    assert_eq!(replay.debt, corrected.debt);
    let cleared = replay.debt.revise(1, 4, 4).unwrap();
    assert_eq!(cleared.refund, 8); // Never refund the unabsorbed amount.
    assert_eq!(cleared.debt.target(), 0);
    assert_eq!(cleared.debt.net_absorbed(), 0);
    let increased = cleared.debt.revise(7, 5, 5).unwrap();
    assert_eq!(increased.refund, 0);
    assert_eq!(increased.debt.unabsorbed(), 4);
}

#[test]
fn debt_rejects_stale_conflicting_invalid_and_same_origin_updates() {
    assert_eq!(CarriedDebt::new(0, 3), Err(Error::InvalidInput));
    assert_eq!(CarriedDebt::new(1, -1), Err(Error::InvalidInput));
    let debt = CarriedDebt::new(1, 3).unwrap();
    assert_eq!(debt.revise(5, 1, 1), Err(Error::InvalidInput));
    assert_eq!(debt.revise(-1, 1, 2), Err(Error::InvalidInput));
    assert_eq!(debt.revise(5, 0, 2), Err(Error::InvalidInput));
    let known = debt.revise(5, 2, 2).unwrap().debt;
    assert_eq!(known.revise(5, 1, 2), Err(Error::Conflict));
    assert_eq!(known.revise(6, 2, 2), Err(Error::Conflict));
    assert_eq!(known.absorb(-1, 2), Err(Error::InvalidInput));
    let future = known.absorb(1, 3).unwrap().debt;
    assert_eq!(future.absorb(1, 2), Err(Error::Conflict));
    assert_eq!(future.revise(6, 3, 2), Err(Error::Conflict));
    assert_eq!(future.net_absorbed(), 1);
    assert_eq!(future.unabsorbed(), 1);
    // The wide balance layer, not debt, decides whether funds are available.
    let maximum = CarriedDebt::new(1, 0)
        .unwrap()
        .revise(i64::MAX, 1, 2)
        .unwrap()
        .debt
        .absorb(i64::MAX, 2)
        .unwrap();
    assert_eq!(maximum.absorbed, i64::MAX);
    assert_eq!(maximum.debt.net_absorbed(), i64::MAX);
    assert_eq!(maximum.debt.unabsorbed(), 0);
}

#[test]
fn origin_funded_overage_is_not_reissued_or_refunded_as_cross_period_debt() {
    let paid = CarriedDebt::from_closed_period(1, 3, 5, 2, 1).unwrap();
    assert_eq!(paid.target(), 0);
    assert_eq!(paid.absorb(10, 2).unwrap().absorbed, 0);
    let higher = paid.revise(6, 2, 2).unwrap();
    assert_eq!(higher.debt.target(), 1);
    assert_eq!(higher.debt.absorb(10, 2).unwrap().absorbed, 1);
    let lower = paid.revise(4, 2, 2).unwrap();
    assert_eq!(lower.debt.target(), 0);
    assert_eq!(lower.refund, 0); // Unused origin funds do not carry forward.
    assert_eq!(lower.debt.origin_coverage(), 1);
    assert_eq!(lower.debt.revise(6, 3, 3).unwrap().debt.target(), 2);

    // G3 could fund the reserved3 but not the overage2.
    let unpaid = CarriedDebt::from_closed_period(1, 3, 5, 0, 1).unwrap();
    assert_eq!(unpaid.absorb(10, 2).unwrap().absorbed, 2);
    // A grant during origin funded one of the two excess units.
    let partial = CarriedDebt::from_closed_period(1, 3, 5, 1, 1).unwrap();
    assert_eq!(partial.absorb(10, 2).unwrap().absorbed, 1);
    // Correcting after cross-period absorption refunds only that absorption.
    let absorbed = partial.absorb(10, 2).unwrap().debt;
    let reduced = absorbed.revise(3, 2, 3).unwrap();
    assert_eq!(reduced.refund, 1);
    assert_eq!(reduced.debt.origin_coverage(), 0);
    assert_eq!(reduced.debt.target(), 0);
}

#[test]
fn impossible_origin_coverage_cannot_erase_debt() {
    for (actual, covered, revision) in [(5, 3, 1), (5, -1, 1), (-1, 0, 1), (5, 2, 0)] {
        assert_eq!(
            CarriedDebt::from_closed_period(1, 3, actual, covered, revision),
            Err(Error::InvalidInput)
        );
    }
}
