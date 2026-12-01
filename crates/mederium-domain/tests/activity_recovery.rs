use mederium_domain::{
    resources::{
        activity::{Activity, ActivityKind, ActivityUpdate},
        energy::{Energy, StaminaLevel},
        recovery::{plan_recovery, RecoveryOutcome, ResidentEnergy, Vigor},
    },
    Error,
};
fn empty_energy() -> Energy {
    Energy::restore(StaminaLevel::new(3).unwrap(), 0, 0).unwrap()
}
#[test]
fn activity_and_kind_are_an_atomic_nullable_pair_and_keep_preserves_the_original_state() {
    let old = Activity::new("本を読んでいる".into(), ActivityKind::Normal).unwrap();
    assert_eq!(
        ActivityUpdate::resolve(Some(&old), None, None),
        Ok(ActivityUpdate::Keep)
    );
    assert_eq!(
        ActivityUpdate::resolve(
            Some(&old),
            Some("本を読んでいる"),
            Some(ActivityKind::Normal)
        ),
        Ok(ActivityUpdate::Keep)
    );
    assert_eq!(
        ActivityUpdate::resolve(Some(&old), Some("本を読んでいる"), Some(ActivityKind::Rest)),
        Err(Error::InvalidInput)
    );
    assert!(ActivityUpdate::resolve(Some(&old), None, Some(ActivityKind::Rest)).is_err());
    assert!(ActivityUpdate::resolve(Some(&old), Some("休んでいる"), None).is_err());
    let next = ActivityUpdate::resolve(
        Some(&old),
        Some("椅子で休んでいる"),
        Some(ActivityKind::Rest),
    )
    .unwrap()
    .apply(Some(&old))
    .unwrap();
    assert_eq!(next.text(), "椅子で休んでいる");
    assert_eq!(next.kind(), ActivityKind::Rest);
    assert_eq!(old.kind(), ActivityKind::Normal);
    assert_eq!(Activity::recovery_kind(None), ActivityKind::Normal);
}
#[test]
fn outward_activity_is_bounded_plain_single_line_text() {
    for text in [
        "",
        " 読書",
        "読書 ",
        "読書\n休憩",
        "読書\u{2028}休憩",
        "「台詞」",
        "<script>",
    ] {
        assert!(Activity::new(text.into(), ActivityKind::Normal).is_err());
    }
    assert!(Activity::new("x".repeat(65), ActivityKind::Normal).is_err());
    assert!(Activity::new("🦉".repeat(64), ActivityKind::Normal).is_ok());
}
#[test]
fn all_three_vigor_settings_use_exactly_one_own_recovery_rate() {
    for (vigor, normal, rest, maintenance, aid) in [
        (Vigor::Calm, 2500, 7500, 5000, 2500),
        (Vigor::Moderate, 5000, 15000, 10000, 5000),
        (Vigor::Lively, 10000, 30000, 20000, 10000),
    ] {
        for (kind, amount) in [
            (ActivityKind::Normal, normal),
            (ActivityKind::Rest, rest),
            (ActivityKind::Maintenance, maintenance),
        ] {
            let residents = [ResidentEnergy {
                id: "a",
                energy: empty_energy(),
                present: true,
                kind,
            }];
            let p = plan_recovery(&residents, None, vigor, RecoveryOutcome::Normal).unwrap();
            assert_eq!(
                (p[0].own_requested, p[0].other_requested, p[0].energy.raw()),
                (amount, 0, amount)
            );
        }
        let residents = [
            ResidentEnergy {
                id: "a",
                energy: empty_energy(),
                present: true,
                kind: ActivityKind::Maintenance,
            },
            ResidentEnergy {
                id: "b",
                energy: empty_energy(),
                present: true,
                kind: ActivityKind::Normal,
            },
        ];
        let p = plan_recovery(&residents, Some("a"), vigor, RecoveryOutcome::Normal).unwrap();
        assert_eq!((p[0].own_requested, p[0].other_requested), (0, 0));
        assert_eq!(p[1].other_requested, aid);
    }
    assert_eq!(Vigor::default(), Vigor::Moderate);
}
#[test]
fn multiple_other_maintainers_do_not_stack_and_a_speaking_maintainer_can_provide_aid() {
    let residents = [
        ResidentEnergy {
            id: "a",
            energy: empty_energy(),
            present: true,
            kind: ActivityKind::Maintenance,
        },
        ResidentEnergy {
            id: "b",
            energy: empty_energy(),
            present: true,
            kind: ActivityKind::Maintenance,
        },
        ResidentEnergy {
            id: "c",
            energy: empty_energy(),
            present: true,
            kind: ActivityKind::Normal,
        },
    ];
    let p = plan_recovery(
        &residents,
        Some("a"),
        Vigor::Moderate,
        RecoveryOutcome::Normal,
    )
    .unwrap();
    assert_eq!(
        (p[0].own_requested, p[0].other_requested, p[0].energy.raw()),
        (0, 5000, 5000)
    );
    assert_eq!((p[1].own_requested, p[1].other_requested), (10000, 5000));
    assert_eq!((p[2].own_requested, p[2].other_requested), (5000, 5000));
}
#[test]
fn absent_or_failed_or_interrupted_residents_receive_no_autonomous_recovery() {
    let residents = [
        ResidentEnergy {
            id: "a",
            energy: empty_energy(),
            present: false,
            kind: ActivityKind::Maintenance,
        },
        ResidentEnergy {
            id: "b",
            energy: empty_energy(),
            present: true,
            kind: ActivityKind::Rest,
        },
    ];
    let p = plan_recovery(&residents, None, Vigor::Moderate, RecoveryOutcome::Normal).unwrap();
    assert_eq!(p[0].energy.raw(), 0);
    assert_eq!((p[1].own_requested, p[1].other_requested), (15000, 0));
    for outcome in [RecoveryOutcome::Failed, RecoveryOutcome::Interrupted] {
        let p = plan_recovery(&residents, None, Vigor::Lively, outcome).unwrap();
        assert!(p
            .iter()
            .all(|r| r.energy.raw() == 0 && r.own_requested == 0 && r.other_requested == 0));
    }
    assert!(plan_recovery(
        &residents,
        Some("a"),
        Vigor::Moderate,
        RecoveryOutcome::Normal
    )
    .is_err());
    let duplicated = [residents[1], residents[1]];
    assert!(plan_recovery(&duplicated, None, Vigor::Moderate, RecoveryOutcome::Normal).is_err());
}
#[test]
fn recovery_uses_each_fixed_capacity_caps_applied_credit_and_preserves_holds() {
    for level in 1..=5 {
        let level = StaminaLevel::new(level).unwrap();
        let cap = level.capacity();
        let residents = [ResidentEnergy {
            id: "a",
            energy: Energy::restore(level, cap - 1, 10).unwrap(),
            present: true,
            kind: ActivityKind::Rest,
        }];
        let p = plan_recovery(&residents, None, Vigor::Lively, RecoveryOutcome::Normal).unwrap();
        assert_eq!(
            (
                p[0].own_requested,
                p[0].own_applied,
                p[0].energy.raw(),
                p[0].energy.held()
            ),
            (cap * 3000 / 10000, 1, cap, 10)
        );
    }
}
