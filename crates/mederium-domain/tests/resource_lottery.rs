use mederium_domain::{
    resources::{
        energy::{Energy, StaminaLevel},
        lottery::{Candidate, Lottery},
    },
    Error,
};
fn candidate(id: &str, level: u8, raw: i64, held: i64, desire: u8) -> Candidate<'_> {
    Candidate {
        agent_id: id,
        wants: true,
        desire,
        can_reserve: true,
        energy: Energy::restore(StaminaLevel::new(level).unwrap(), raw, held).unwrap(),
    }
}

#[test]
fn exact_capacity_ratios_keep_positive_candidates_that_round_to_zero_percent() {
    let lottery =
        Lottery::new(&[candidate("a", 1, 1, 0, 100), candidate("b", 5, 1, 0, 100)]).unwrap();
    let weights = lottery.weights();
    assert_eq!(weights.len(), 2);
    assert!(weights.iter().all(|(_, w)| *w > 0));
    assert_eq!(weights[0].1 * 3, weights[1].1 * 7);
    assert_eq!(lottery.pick(0).unwrap(), Some("a"));
    assert_eq!(lottery.pick(weights[0].1).unwrap(), Some("b"));
    assert!(matches!(
        lottery.pick(lottery.total()),
        Err(Error::InvalidInput)
    ));
}

#[test]
fn desire_times_available_ratio_uses_post_settlement_holds_and_stable_id_order() {
    let a = candidate("a", 1, 30000, 0, 50);
    let b = candidate("b", 5, 140000, 70000, 100);
    let forward = Lottery::new(&[a, b]).unwrap();
    let reverse = Lottery::new(&[b, a]).unwrap();
    assert_eq!(forward.weights(), reverse.weights());
    assert_eq!(forward.weights()[0].1 * 2, forward.weights()[1].1);
    let boundary = forward.weights()[0].1;
    for draw in [0, boundary - 1, boundary, forward.total() - 1] {
        assert_eq!(forward.pick(draw), reverse.pick(draw));
    }
}

#[test]
fn all_ineligible_is_silent_without_drawing_and_invalid_or_duplicate_ids_fail_closed() {
    let mut no = candidate("a", 3, 100000, 0, 100);
    no.wants = false;
    let mut unfunded = candidate("b", 3, 100000, 0, 100);
    unfunded.can_reserve = false;
    let zero = candidate("c", 3, 0, 0, 100);
    let no_desire = candidate("d", 3, 100000, 0, 0);
    let plan = Lottery::new(&[no, unfunded, zero, no_desire]).unwrap();
    assert_eq!(plan.total(), 0);
    assert_eq!(plan.pick(0).unwrap(), None);
    assert!(plan.pick(1).is_err());
    assert!(matches!(Lottery::new(&[no, no]), Err(Error::InvalidInput)));
    let mut invalid = no;
    invalid.desire = 101;
    assert!(matches!(Lottery::new(&[invalid]), Err(Error::InvalidInput)));
}

#[test]
fn persisted_capacities_define_the_denominator_and_overflow_never_drops_a_prefix() {
    let mut a = candidate("a", 3, 1, 0, 1);
    a.energy = Energy::restore_assessed(StaminaLevel::new(3).unwrap(), 75000, 1, 0).unwrap();
    let b = candidate("b", 3, 1, 0, 1);
    let plan = Lottery::new(&[a, b]).unwrap();
    assert_eq!(plan.weights()[0].1 * 3, plan.weights()[1].1 * 4);
    let primes = [
        9223372036854775783,
        9223372036854775643,
        9223372036854775549,
    ];
    let candidates: Vec<_> = primes
        .into_iter()
        .enumerate()
        .map(|(i, n)| Candidate {
            agent_id: ["a", "b", "c"][i],
            wants: true,
            desire: 100,
            can_reserve: true,
            energy: Energy::restore_assessed(StaminaLevel::new(3).unwrap(), n, 1, 0).unwrap(),
        })
        .collect();
    assert!(matches!(Lottery::new(&candidates), Err(Error::Overflow)));
}
