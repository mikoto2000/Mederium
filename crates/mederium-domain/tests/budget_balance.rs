use mederium_domain::{budget::Balance, Error};

#[test]
fn grants_restore_energy_without_changing_capacity_or_past_consumption() {
    let used = Balance::new(100, 100, 100, 0, 0, 0, 0).unwrap();
    assert_eq!(used.energy(), 0);
    let refilled = used.grant(100).unwrap();
    assert_eq!(refilled.capacity(), 100);
    assert_eq!(refilled.granted(), 200);
    assert_eq!(refilled.consumed(), 100);
    assert_eq!(refilled.available(), Ok(100));
    assert_eq!(refilled.energy(), 100);
    let repeated = Balance::new(100, 200, 200, 0, 0, 0, 0)
        .unwrap()
        .grant(100)
        .unwrap();
    assert_eq!(repeated.energy(), 100);
    assert_eq!(used.granted(), 100);
}

#[test]
fn all_obligations_and_refunds_contribute_once_to_available_balance() {
    let held = Balance::new(100, 100, 100, 20, 0, 0, 0)
        .unwrap()
        .grant(100)
        .unwrap();
    assert_eq!(held.available(), Ok(80));
    assert_eq!(held.energy(), 80);
    let adjusted = Balance::new(100, 200, 100, 20, 10, 5, 2).unwrap();
    assert_eq!(adjusted.available(), Ok(67));
    assert_eq!(adjusted.energy(), 67);
    let overdrawn = Balance::new(100, 100, 102, 0, 0, 0, 0).unwrap();
    assert_eq!(overdrawn.available(), Ok(-2));
    assert_eq!(overdrawn.energy(), 0);
}

#[test]
fn capacity_changes_do_not_grant_funds_and_zero_capacity_stays_inactive() {
    let original = Balance::new(100, 100, 0, 0, 0, 0, 0).unwrap();
    let bigger = original.with_capacity(200).unwrap();
    assert_eq!(bigger.granted(), 100);
    assert_eq!(bigger.energy(), 50);
    assert_eq!(original.with_capacity(50).unwrap().energy(), 100);
    let zero = original.with_capacity(0).unwrap().grant(100).unwrap();
    assert_eq!(zero.available(), Ok(200));
    assert_eq!(zero.energy(), 0);
}

#[test]
fn a_new_period_discards_unused_grants_and_old_adjustments_but_keeps_holds() {
    let previous = Balance::new(10, 20, 2, 3, 4, 2, 1).unwrap();
    let next = previous.next_period().unwrap();
    assert_eq!(next, Balance::new(10, 10, 0, 0, 7, 0, 0).unwrap());
    assert_eq!(next.available(), Ok(3));
    assert_eq!(previous.consumed(), 2);
    let absorbed = Balance::new(10, 10, 0, 0, 0, 2, 0).unwrap();
    assert_eq!(absorbed.available(), Ok(8));
    assert_eq!(absorbed.next_period().unwrap().available(), Ok(10));
}

#[test]
fn invalid_inputs_and_overflow_never_create_credit_or_modify_prior_state() {
    for index in 0..7 {
        let mut values = [1; 7];
        values[index] = -1;
        assert_eq!(
            Balance::new(
                values[0], values[1], values[2], values[3], values[4], values[5], values[6]
            ),
            Err(Error::InvalidInput)
        );
    }
    let value = Balance::new(1, i64::MAX, 0, 0, 0, 0, 0).unwrap();
    assert_eq!(value.grant(1), Err(Error::Overflow));
    assert_eq!(value.grant(0), Err(Error::InvalidInput));
    assert_eq!(value.grant(-1), Err(Error::InvalidInput));
    assert_eq!(value.with_capacity(-1), Err(Error::InvalidInput));
    assert_eq!(value.available(), Ok(i64::MAX));
    let extreme = Balance::new(1, i64::MAX, 0, 0, 0, 0, i64::MAX).unwrap();
    assert_eq!(extreme.available(), Err(Error::Overflow));
    assert_eq!(extreme.energy(), 100);
    assert_eq!(
        Balance::new(1, 1, 0, i64::MAX, 1, 0, 0)
            .unwrap()
            .next_period(),
        Err(Error::Overflow)
    );
}
