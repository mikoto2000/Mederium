use mederium_domain::{
    budget::{fund_origin_overages, Balance, OriginOverage},
    Error,
};

#[test]
fn funded_origin_consumption_is_covered_without_another_balance_debit() {
    let overage = OriginOverage::new(3, 5, 0).unwrap();
    let balance = Balance::new(10, 10, 5, 0, 0, 0, 0).unwrap();
    let funding = fund_origin_overages(balance, &[overage]).unwrap();
    assert_eq!(funding.newly_covered, 2);
    assert_eq!(funding.overages[0].covered(), 2);
    assert_eq!(funding.overages[0].unfunded(), 0);
    assert_eq!(balance.available(), Ok(5));
    let next = funding.overages[0].to_carried(1, 1).unwrap();
    assert_eq!(next.absorb(10, 2).unwrap().absorbed, 0);
    assert_eq!(
        fund_origin_overages(balance, &funding.overages)
            .unwrap()
            .newly_covered,
        0
    );
}

#[test]
fn only_the_origin_deficit_carries_and_origin_grants_fund_it_without_erasing_consumption() {
    let overage = OriginOverage::new(3, 5, 0).unwrap();
    let balance = Balance::new(3, 3, 5, 0, 0, 0, 0).unwrap();
    let unpaid = fund_origin_overages(balance, &[overage]).unwrap();
    assert_eq!(unpaid.newly_covered, 0);
    assert_eq!(unpaid.overages[0].unfunded(), 2);
    assert_eq!(balance.available(), Ok(-2));
    let funded_one = fund_origin_overages(balance.grant(1).unwrap(), &unpaid.overages).unwrap();
    assert_eq!(funded_one.newly_covered, 1);
    assert_eq!(funded_one.overages[0].unfunded(), 1);
    assert_eq!(funded_one.overages[0].to_carried(1, 1).unwrap().target(), 1);
    let funded_all = fund_origin_overages(balance.grant(2).unwrap(), &funded_one.overages).unwrap();
    assert_eq!(funded_all.newly_covered, 1);
    assert_eq!(funded_all.overages[0].unfunded(), 0);
    assert_eq!(balance.consumed(), 5);
}

#[test]
fn origin_funding_is_oldest_first_and_never_borrows_held_or_carried_funds() {
    let oldest = OriginOverage::new(3, 5, 0).unwrap();
    let newer = OriginOverage::new(1, 3, 0).unwrap();
    let balance = Balance::new(10, 10, 8, 3, 0, 0, 0).unwrap();
    let funding = fund_origin_overages(balance, &[oldest, newer]).unwrap();
    assert_eq!(funding.newly_covered, 3);
    assert_eq!(funding.overages[0].covered(), 2);
    assert_eq!(funding.overages[1].covered(), 1);
    assert_eq!(balance.available(), Ok(-1));
    let with_old_hold = Balance::new(10, 10, 8, 3, 2, 0, 0).unwrap();
    let funding = fund_origin_overages(with_old_hold, &[oldest, newer]).unwrap();
    assert_eq!(funding.newly_covered, 1);
    assert_eq!(funding.overages[0].covered(), 1);
    assert_eq!(funding.overages[1].covered(), 0);
}

#[test]
fn origin_corrections_clip_coverage_and_free_funds_for_other_existing_overages() {
    let first = OriginOverage::new(3, 5, 2).unwrap();
    let second = OriginOverage::new(1, 3, 0).unwrap();
    let revised = first.revise(2).unwrap();
    assert_eq!(revised.covered(), 0);
    assert_eq!(revised.unfunded(), 0);
    // Actual5+3 -> 2+3; the refund is already represented by C8 -> C5.
    let balance = Balance::new(6, 6, 5, 0, 0, 0, 0).unwrap();
    let funding = fund_origin_overages(balance, &[revised, second]).unwrap();
    assert_eq!(funding.newly_covered, 2);
    assert_eq!(funding.overages[1].covered(), 2);
    assert_eq!(balance.available(), Ok(1));
}

#[test]
fn impossible_coverage_or_unrecorded_consumption_cannot_be_marked_funded() {
    for (reserved, actual, covered) in [(-1, 1, 0), (1, -1, 0), (1, 2, -1), (1, 2, 2)] {
        assert_eq!(
            OriginOverage::new(reserved, actual, covered),
            Err(Error::InvalidInput)
        );
    }
    let overage = OriginOverage::new(3, 5, 0).unwrap();
    assert_eq!(overage.revise(-1), Err(Error::InvalidInput));
    assert_eq!(
        fund_origin_overages(Balance::new(10, 10, 4, 0, 0, 0, 0).unwrap(), &[overage]),
        Err(Error::InvalidInput)
    );
    let huge = OriginOverage::new(0, i64::MAX, 0).unwrap();
    assert_eq!(
        fund_origin_overages(
            Balance::new(1, 1, i64::MAX, 0, 0, 0, 0).unwrap(),
            &[huge, huge]
        ),
        Err(Error::InvalidInput)
    );
}
