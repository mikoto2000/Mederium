use mederium_domain::{
    budget::{
        Balance, BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit, GlobalLimits,
        RefillKind,
    },
    Error,
};

#[test]
fn activity_budget_supports_each_unit_and_refill_without_turning_zero_into_unlimited() {
    for unit in [BudgetUnit::Tokens, BudgetUnit::Requests] {
        for refill in [RefillKind::Manual, RefillKind::Daily, RefillKind::Monthly] {
            let spec = BudgetAccountSpec {
                scope: BudgetScope::Activity,
                unit,
                refill,
                capacity: 100,
            };
            assert_eq!(spec.validate(), Ok(()));
            assert_eq!(spec.new_account_balance().unwrap().available(), Ok(100));
            assert_eq!(
                BudgetAccountSpec {
                    capacity: 0,
                    ..spec
                }
                .new_account_balance()
                .unwrap()
                .energy(),
                0
            );
            assert_eq!(
                BudgetAccountSpec {
                    capacity: -1,
                    ..spec
                }
                .validate(),
                Err(Error::InvalidInput)
            );
        }
    }
}

#[test]
fn changing_capacity_without_current_approval_keeps_grants_consumption_and_holds() {
    let before = Balance::new(100, 200, 80, 10, 5, 2, 1).unwrap();
    let after = before.reconfigure_capacity(50, false).unwrap();
    assert_eq!(after, Balance::new(50, 200, 80, 10, 5, 2, 1).unwrap());
    assert_eq!(before.capacity(), 100);
    let activity = BudgetAccountSpec {
        scope: BudgetScope::Activity,
        unit: BudgetUnit::Requests,
        refill: RefillKind::Manual,
        capacity: 50,
    };
    assert_eq!(activity.apply_to_existing(before, false), Ok(after));
    assert_eq!(
        activity.apply_to_existing(before, true),
        Err(Error::InvalidInput)
    );
}

#[test]
fn an_approved_current_limit_change_applies_only_the_base_delta_and_preserves_extra_grants() {
    let before = Balance::new(100, 200, 80, 10, 5, 2, 1).unwrap();
    assert_eq!(
        before.reconfigure_capacity(150, true),
        Ok(Balance::new(150, 250, 80, 10, 5, 2, 1).unwrap())
    );
    assert_eq!(
        before.reconfigure_capacity(50, true),
        Ok(Balance::new(50, 150, 80, 10, 5, 2, 1).unwrap())
    );
    let overdrawn = Balance::new(100, 100, 80, 0, 0, 0, 0)
        .unwrap()
        .reconfigure_capacity(50, true)
        .unwrap();
    assert_eq!(overdrawn.available(), Ok(-30));
    assert_eq!(overdrawn.energy(), 0);
}

#[test]
fn limit_delta_overflow_or_negative_grants_do_not_revoke_or_create_unrepresentable_funds() {
    let full = Balance::new(1, i64::MAX, 0, 0, 0, 0, 0).unwrap();
    assert_eq!(full.reconfigure_capacity(2, true), Err(Error::Overflow));
    assert_eq!(
        full.reconfigure_capacity(-1, false),
        Err(Error::InvalidInput)
    );
    let missing = Balance::new(100, 0, 0, 0, 0, 0, 0).unwrap();
    assert_eq!(
        missing.reconfigure_capacity(0, true),
        Err(Error::InvalidInput)
    );
    assert_eq!(full.granted(), i64::MAX);
}

#[test]
fn scope_owners_distinguish_agent_activity_connection_tests_app_and_world() {
    let activity = BudgetAccountSpec {
        scope: BudgetScope::Activity,
        unit: BudgetUnit::Requests,
        refill: RefillKind::Manual,
        capacity: 10,
    };
    assert_eq!(activity.validate_owner(BudgetOwnerKind::Agent), Ok(()));
    assert_eq!(
        activity.validate_owner(BudgetOwnerKind::ConnectionTest),
        Ok(())
    );
    assert_eq!(
        activity.validate_owner(BudgetOwnerKind::App),
        Err(Error::InvalidInput)
    );
    let app = BudgetAccountSpec {
        scope: BudgetScope::AppDaily,
        unit: BudgetUnit::MoneyNanoUsd,
        refill: RefillKind::Daily,
        capacity: 0,
    };
    assert_eq!(app.validate_owner(BudgetOwnerKind::App), Ok(()));
    assert_eq!(
        app.validate_owner(BudgetOwnerKind::Agent),
        Err(Error::InvalidInput)
    );
    assert_eq!(
        app.validate_owner(BudgetOwnerKind::ConnectionTest),
        Err(Error::InvalidInput)
    );
    let world = BudgetAccountSpec {
        scope: BudgetScope::WorldDaily,
        ..app
    };
    assert_eq!(world.validate_owner(BudgetOwnerKind::World), Ok(()));
    assert_eq!(
        world.validate_owner(BudgetOwnerKind::App),
        Err(Error::InvalidInput)
    );
}

#[test]
fn all_global_scopes_are_money_with_the_corresponding_calendar_refill() {
    for (scope, refill) in [
        (BudgetScope::AppDaily, RefillKind::Daily),
        (BudgetScope::AppMonthly, RefillKind::Monthly),
        (BudgetScope::WorldDaily, RefillKind::Daily),
        (BudgetScope::WorldMonthly, RefillKind::Monthly),
    ] {
        let spec = BudgetAccountSpec {
            scope,
            unit: BudgetUnit::MoneyNanoUsd,
            refill,
            capacity: 0,
        };
        assert_eq!(spec.validate(), Ok(()));
        assert_eq!(spec.new_account_balance().unwrap().available(), Ok(0));
        for unit in [BudgetUnit::Tokens, BudgetUnit::Requests] {
            assert_eq!(
                BudgetAccountSpec { unit, ..spec }.validate(),
                Err(Error::InvalidInput)
            );
        }
        assert_eq!(
            BudgetAccountSpec {
                refill: RefillKind::Manual,
                ..spec
            }
            .validate(),
            Err(Error::InvalidInput)
        );
    }
}

#[test]
fn normal_global_limits_update_linked_scopes_together_without_adding_their_caps() {
    let limits = GlobalLimits::new(10, 100, 10, 100, true).unwrap();
    assert_eq!(limits.effective_caps(), (10, 100));
    let next = limits.set_app_limits(20, 200).unwrap();
    assert_eq!(next.app_caps(), (20, 200));
    assert_eq!(next.world_caps(), (20, 200));
    assert_eq!(next.effective_caps(), (20, 200));
    assert!(next.linked());
    assert_eq!(limits.app_caps(), (10, 100));
    assert_eq!(next.set_app_limits(0, 0).unwrap().effective_caps(), (0, 0));
}

#[test]
fn independent_world_limits_are_preserved_until_an_explicit_relink() {
    let independent = GlobalLimits::new(10, 100, 10, 100, true)
        .unwrap()
        .unlink_world_limits(4, 50)
        .unwrap();
    assert!(!independent.linked());
    let raised = independent.set_app_limits(20, 200).unwrap();
    assert_eq!(raised.world_caps(), (4, 50));
    assert_eq!(raised.effective_caps(), (4, 50));
    let linked = raised.relink_to_app();
    assert!(linked.linked());
    assert_eq!(linked.world_caps(), (20, 200));
}

#[test]
fn negative_or_inconsistent_linked_limits_cannot_create_credit() {
    assert_eq!(
        GlobalLimits::new(10, 100, 4, 50, true),
        Err(Error::InvalidInput)
    );
    for index in 0..4 {
        let mut caps = [1; 4];
        caps[index] = -1;
        assert_eq!(
            GlobalLimits::new(caps[0], caps[1], caps[2], caps[3], false),
            Err(Error::InvalidInput)
        );
    }
    let limits = GlobalLimits::new(i64::MAX, i64::MAX, i64::MAX, i64::MAX, true).unwrap();
    assert_eq!(limits.effective_caps(), (i64::MAX, i64::MAX));
    assert_eq!(limits.set_app_limits(-1, 1), Err(Error::InvalidInput));
    assert_eq!(limits.unlink_world_limits(1, -1), Err(Error::InvalidInput));
}
#[test]
fn legacy_money_activity_is_readable_but_cannot_receive_a_new_account_grant() {
    let spec = BudgetAccountSpec {
        scope: BudgetScope::Activity,
        unit: BudgetUnit::MoneyNanoUsd,
        refill: RefillKind::Manual,
        capacity: 100,
    };
    assert_eq!(spec.validate(), Ok(()));
    assert_eq!(spec.new_account_balance(), Err(Error::InvalidInput));
}
