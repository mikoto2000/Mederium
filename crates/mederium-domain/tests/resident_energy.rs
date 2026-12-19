use mederium_domain::{
    resources::{
        energy::{Energy, EnergyAdmission, EnergySettlement, Fatigue, StaminaLevel, CAPACITIES},
        usage::{NormalizedUsage, Report, ReportedUsage},
    },
    Error,
};
#[test]
fn restoring_an_assessment_keeps_its_recorded_capacity_instead_of_recomputing_current_defaults() {
    let level = StaminaLevel::new(3).unwrap();
    let recorded = Energy::restore_assessed(level, 75000, 74000, 100).unwrap();
    assert_eq!(
        (recorded.level(), recorded.capacity(), recorded.available()),
        (level, 75000, 73900)
    );
    let recovered = recorded.recover(2500).unwrap().energy;
    assert_eq!(
        (recovered.capacity(), recovered.raw(), recovered.held()),
        (75000, 75000, 100)
    );
    assert_eq!(Energy::full(level).capacity(), 100000);
    let reserved = recorded.reserve(10).unwrap();
    let EnergySettlement::Known {
        energy: settled, ..
    } = reserved.settle(10, 10, 0, usage(Some(2))).unwrap()
    else {
        panic!("known fixed-capacity cost")
    };
    assert_eq!(
        (settled.capacity(), settled.raw(), settled.held()),
        (75000, 73998, 100)
    );
    assert!(Energy::restore_assessed(level, 0, 0, 0).is_err());
    let large = Energy::restore_assessed(level, i64::MAX, i64::MAX, 0).unwrap();
    assert_eq!(large.recover(2500).unwrap().applied, 0);
}
fn usage(total: Option<i64>) -> NormalizedUsage {
    NormalizedUsage::resolve(
        total
            .map(|n| {
                Report::Valid(ReportedUsage::new(Some(n), Some(0), None, None, Some(n)).unwrap())
            })
            .unwrap_or(Report::Missing),
        None,
        None,
    )
    .unwrap()
}
#[test]
fn stamina_fixes_one_of_five_capacities_and_a_reservation_larger_than_capacity_is_a_preparation_error(
) {
    assert_eq!(CAPACITIES, [60000, 80000, 100000, 120000, 140000]);
    for level in 1..=5 {
        let level = StaminaLevel::new(level).unwrap();
        let energy = Energy::full(level);
        assert_eq!(
            energy.capacity(),
            CAPACITIES[usize::from(level.value() - 1)]
        );
        assert_eq!(energy.raw(), energy.capacity());
        assert_eq!(energy.held(), 0);
        assert_eq!(
            energy.admission(energy.capacity()),
            Ok(EnergyAdmission::Ready)
        );
        assert_eq!(
            energy.admission(energy.capacity() + 1),
            Ok(EnergyAdmission::ExceedsCapacity)
        );
    }
    assert!(StaminaLevel::new(0).is_err());
    assert!(StaminaLevel::new(6).is_err());
}
#[test]
fn unknown_keeps_the_hold_and_full_overrun_spend_preserves_a_negative_raw_balance() {
    let e = Energy::restore(StaminaLevel::new(1).unwrap(), 10, 0)
        .unwrap()
        .reserve(10)
        .unwrap();
    assert_eq!(
        e.settle(10, 10, 0, usage(None)),
        Ok(EnergySettlement::Unknown)
    );
    let EnergySettlement::Known {
        energy,
        delta,
        overrun,
        ..
    } = e.settle(10, 10, 0, usage(Some(25))).unwrap()
    else {
        panic!("known usage")
    };
    assert_eq!(
        (
            energy.raw(),
            energy.held(),
            energy.available(),
            delta,
            overrun
        ),
        (-15, 0, 0, 25, true)
    );
    assert_eq!(energy.admission(1), Ok(EnergyAdmission::Insufficient));
    assert_eq!(
        energy.admission(60001),
        Ok(EnergyAdmission::ExceedsCapacity)
    );
}
#[test]
fn target_corrections_and_recovery_do_not_create_capacity_above_the_fixed_limit() {
    let e = Energy::restore(StaminaLevel::new(1).unwrap(), 59900, 0).unwrap();
    let restored = e.recover(2500).unwrap();
    assert_eq!(
        (restored.requested, restored.applied, restored.energy.raw()),
        (15000, 100, 60000)
    );
    let EnergySettlement::Known {
        energy,
        delta,
        discarded_credit,
        ..
    } = restored
        .energy
        .settle(100, 0, 100, usage(Some(50)))
        .unwrap()
    else {
        panic!("known correction")
    };
    assert_eq!((energy.raw(), delta, discarded_credit), (60000, -50, 50));
    assert!(energy.recover(10001).is_err());
    assert!(energy.reserve(0).is_err());
}
#[test]
fn care_recovers_raw_energy_without_releasing_a_held_obligation_or_forgiving_negative_spend() {
    let e = Energy::restore(StaminaLevel::new(1).unwrap(), -10000, 20000).unwrap();
    let r = e.recover(2500).unwrap();
    assert_eq!(
        (r.energy.raw(), r.energy.held(), r.energy.available()),
        (5000, 20000, 0)
    );
    let extreme = Energy::restore(StaminaLevel::new(1).unwrap(), i64::MIN, 1).unwrap();
    assert_eq!(extreme.available(), 0);
    assert!(matches!(
        extreme.settle(1, 1, 0, usage(Some(i64::MAX))),
        Err(Error::Overflow)
    ));
}
#[test]
fn fatigue_uses_exact_available_capacity_boundaries_and_only_projects_a_qualitative_label() {
    let level = StaminaLevel::new(1).unwrap();
    for (raw, held, fatigue) in [
        (45000, 0, Fatigue::Full),
        (44999, 0, Fatigue::Ordinary),
        (30000, 0, Fatigue::Ordinary),
        (29999, 0, Fatigue::SomewhatTired),
        (15000, 0, Fatigue::SomewhatTired),
        (14999, 0, Fatigue::VeryTired),
        (60000, 15000, Fatigue::Full),
        (1, 0, Fatigue::VeryTired),
        (-1, 0, Fatigue::VeryTired),
    ] {
        assert_eq!(
            Energy::restore(level, raw, held).unwrap().fatigue(),
            fatigue
        );
    }
    assert_eq!(
        [
            Fatigue::Full.label(),
            Fatigue::Ordinary.label(),
            Fatigue::SomewhatTired.label(),
            Fatigue::VeryTired.label()
        ],
        [
            "元気いっぱい",
            "普段どおり",
            "少し疲れている",
            "かなり疲れている"
        ]
    );
    assert!(Energy::restore(level, 60001, 0).is_err());
    assert!(Energy::restore(level, 1, -1).is_err());
}

#[test]
fn postpaid_energy_stops_at_zero_and_correction_refunds_only_consumed_energy() {
    let level = StaminaLevel::new(3).unwrap();
    let initial = Energy::restore(level, 4, 0).unwrap();
    let debit = initial.charge_postpaid_usage(0, 10, 0).unwrap();
    assert_eq!(debit.energy.raw(), 0);
    assert_eq!(debit.unapplied_debit, 6);
    let partial = debit
        .energy
        .charge_postpaid_usage(10, 8, debit.unapplied_debit)
        .unwrap();
    assert_eq!(partial.energy.raw(), 0);
    assert_eq!(partial.unapplied_debit, 4);
    let refund = partial
        .energy
        .charge_postpaid_usage(8, 2, partial.unapplied_debit)
        .unwrap();
    assert_eq!(refund.energy.raw(), 2);
    assert_eq!(refund.unapplied_debit, 0);
    assert!(debit.energy.recover(2500).unwrap().energy.raw() > 0);
}

#[test]
fn half_cost_gives_level_three_ten_reference_lines_without_recovery() {
    use mederium_domain::resources::energy::{EnergyBalance, DEFAULT_BALANCE};
    let full = Energy::full(StaminaLevel::new(3).unwrap());
    // The same reference length used for the previous five-line balance.
    let line = "abcd".repeat(46);
    let mut energy = full;
    assert_eq!(full.capacity(), 100_000);
    for n in 1..=10 {
        energy = DEFAULT_BALANCE.spend_for_speech(energy, &line);
        assert_eq!(energy.raw(), (full.capacity() - 10_028 * n).max(0));
    }
    assert_eq!(DEFAULT_BALANCE.spend_for_speech(energy, "声").raw(), 0);
    assert_eq!(DEFAULT_BALANCE.spend_for_speech(full, "声").raw(), 99_782);
    assert_eq!(DEFAULT_BALANCE.spend_for_speech(full, ""), full);
    let tuned = EnergyBalance {
        units_per_speech_token: 1,
        ..DEFAULT_BALANCE
    };
    assert_eq!(tuned.spend_for_speech(full, &line).raw(), 99954);
}

#[test]
fn balance_parameters_can_change_capacity_fatigue_and_care_without_changing_saved_energy() {
    use mederium_domain::resources::energy::{EnergyBalance, DEFAULT_BALANCE};
    let level = StaminaLevel::new(3).unwrap();
    let balance = EnergyBalance {
        capacities: [60, 80, 100, 120, 140],
        fatigue_thresholds_bp: [9000, 7000, 4000],
        care_bp: 1000,
        ..DEFAULT_BALANCE
    };
    assert_eq!(
        Energy::full_with_balance(level, &balance)
            .unwrap()
            .capacity(),
        100
    );
    let saved = Energy::restore_assessed(level, 200, 100, 0).unwrap();
    assert_eq!(saved.fatigue_with_balance(&balance), Fatigue::SomewhatTired);
    assert_eq!(balance.care(saved).unwrap().energy.raw(), 120);
    assert_eq!(saved.capacity(), 200);
}
