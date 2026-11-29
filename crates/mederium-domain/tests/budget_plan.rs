use mederium_domain::{
    budget::{
        plan_inference, plan_verified_free_request, AccountSnapshot, Balance, BillingClass,
        BudgetScope, BudgetUnit, InferenceEstimate, MoneyBound,
    },
    Error,
};

fn accounts(unit: BudgetUnit, money: i64) -> Vec<AccountSnapshot> {
    [
        BudgetScope::Activity,
        BudgetScope::AppDaily,
        BudgetScope::AppMonthly,
        BudgetScope::WorldDaily,
        BudgetScope::WorldMonthly,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, scope)| AccountSnapshot {
        id: format!("account-{i}"),
        scope,
        unit: if i == 0 {
            unit
        } else {
            BudgetUnit::MoneyNanoUsd
        },
        period: 1,
        revision: 1,
        balance: Balance::new(100, if i == 0 { 100 } else { money }, 0, 0, 0, 0, 0).unwrap(),
        unabsorbed_debt: 0,
    })
    .collect()
}

fn estimate(billing: BillingClass) -> InferenceEstimate {
    InferenceEstimate {
        input_tokens: 10,
        max_output_tokens: 20,
        context_limit: 100,
        token_bound_guaranteed: true,
        billing,
        max_money_nano_usd: if billing == BillingClass::VerifiedNoCharge {
            None
        } else {
            Some(MoneyBound::Tokens(7))
        },
    }
}

#[test]
fn counted_request_eligibility_is_only_a_lower_cost_filter_and_cannot_reserve() {
    use mederium_domain::budget::{counted_request_may_fit, CachePricing, Pricing, TokenPrices};
    let pricing = Pricing::Tokens(
        TokenPrices::new(2_000_000_000, 8_000_000_000, CachePricing::NoDiscount, 0).unwrap(),
    );
    for unit in [
        BudgetUnit::Requests,
        BudgetUnit::Tokens,
        BudgetUnit::MoneyNanoUsd,
    ] {
        let mut input = accounts(unit, 1_000_000);
        if unit == BudgetUnit::MoneyNanoUsd {
            input[0].balance = Balance::new(1_000_000, 1_000_000, 0, 0, 0, 0, 0).unwrap();
        }
        assert_eq!(counted_request_may_fit(&input, 20, pricing, false), Ok(()));
        let mut unproved = estimate(BillingClass::Paid);
        unproved.token_bound_guaranteed = false;
        assert_eq!(
            plan_inference(&input, &unproved, false),
            Err(Error::InvalidInput)
        );
        assert_eq!(
            counted_request_may_fit(&input, 20, pricing, true),
            Err(Error::AccountingReviewRequired)
        );
    }
    assert_eq!(
        counted_request_may_fit(
            &accounts(BudgetUnit::Tokens, 1_000_000),
            120,
            pricing,
            false
        ),
        Err(Error::BudgetInsufficient)
    );
    assert_eq!(
        counted_request_may_fit(
            &accounts(BudgetUnit::Requests, 0),
            20,
            Pricing::VerifiedNoCharge,
            false
        ),
        Ok(())
    );
    assert_eq!(
        counted_request_may_fit(&accounts(BudgetUnit::Requests, 0), 20, pricing, false),
        Err(Error::BudgetInsufficient)
    );
}

#[test]
fn free_metadata_request_uses_finite_request_activity_and_all_global_guards() {
    let baseline = accounts(BudgetUnit::Requests, 0);
    let plan = plan_verified_free_request(&baseline, false).unwrap();
    assert_eq!(plan.len(), 5);
    assert_eq!(plan[0].amount, 1);
    assert!(plan[1..].iter().all(|entry| entry.amount == 0));
    assert_eq!(
        plan_verified_free_request(&baseline, true),
        Err(Error::AccountingReviewRequired)
    );
    for index in 0..5 {
        let mut bad = baseline.clone();
        bad[index].unabsorbed_debt = 1;
        assert_eq!(
            plan_verified_free_request(&bad, false),
            Err(Error::AccountingReviewRequired)
        );
        bad[index].unabsorbed_debt = 0;
        bad[index].balance = Balance::new(100, 0, 1, 0, 0, 0, 0).unwrap();
        assert_eq!(
            plan_verified_free_request(&bad, false),
            Err(Error::BudgetInsufficient)
        );
        let mut missing = baseline.clone();
        missing.remove(index);
        assert_eq!(
            plan_verified_free_request(&missing, false),
            Err(Error::InvalidInput)
        );
    }
    for unit in [BudgetUnit::Tokens, BudgetUnit::MoneyNanoUsd] {
        assert_eq!(
            plan_verified_free_request(&accounts(unit, 0), false),
            Err(Error::InvalidInput)
        );
    }
    for balance in [
        Balance::new(100, 0, 0, 0, 0, 0, 0).unwrap(),
        Balance::new(1000, 1, 0, 0, 0, 0, 0).unwrap(),
    ] {
        let mut bad = baseline.clone();
        bad[0].balance = balance;
        assert_eq!(
            plan_verified_free_request(&bad, false),
            Err(Error::BudgetInsufficient)
        );
    }
}

#[test]
fn every_unit_reserves_all_four_global_money_scopes_and_freezes_revisions() {
    for (unit, activity) in [
        (BudgetUnit::Requests, 1),
        (BudgetUnit::Tokens, 30),
        (BudgetUnit::MoneyNanoUsd, 7),
    ] {
        let input = accounts(unit, 100);
        let plan = plan_inference(&input, &estimate(BillingClass::Paid), false).unwrap();
        assert_eq!(plan.len(), 5);
        assert_eq!(plan[0].amount, activity);
        assert!(plan[1..].iter().all(|r| r.amount == 7));
        assert!(plan.iter().all(|r| r.period == 1 && r.revision == 1));
        assert_eq!(plan[0].account_id, "account-0");
        assert_eq!(input[0].balance.available(), Ok(100));
        for short in 1..5 {
            let mut limited = input.clone();
            limited[short].balance = Balance::new(1, 6, 0, 0, 0, 0, 0).unwrap();
            assert_eq!(
                plan_inference(&limited, &estimate(BillingClass::Paid), false),
                Err(Error::BudgetInsufficient)
            );
        }
    }
}

#[test]
fn verified_free_requests_accept_zero_money_caps_without_requiring_a_token_upper_bound() {
    let input = accounts(BudgetUnit::Requests, 0);
    let mut free = estimate(BillingClass::VerifiedNoCharge);
    free.max_money_nano_usd = None;
    free.token_bound_guaranteed = false;
    let plan = plan_inference(&input, &free, false).unwrap();
    assert_eq!(plan[0].amount, 1);
    assert!(plan[1..].iter().all(|r| r.amount == 0));
    for billing in [BillingClass::Paid, BillingClass::Unknown] {
        let mut unsafe_estimate = free.clone();
        unsafe_estimate.billing = billing;
        assert_eq!(
            plan_inference(&input, &unsafe_estimate, false),
            Err(Error::InvalidInput)
        );
    }
    assert_eq!(
        plan_inference(&accounts(BudgetUnit::Tokens, 0), &free, false),
        Err(Error::InvalidInput)
    );
}

#[test]
fn free_inference_still_obeys_activity_energy_negative_balances_debt_and_guards() {
    let free = estimate(BillingClass::VerifiedNoCharge);
    let baseline = accounts(BudgetUnit::Requests, 0);
    assert_eq!(
        plan_inference(&baseline, &free, true),
        Err(Error::AccountingReviewRequired)
    );
    for i in 0..5 {
        let mut input = baseline.clone();
        input[i].unabsorbed_debt = 1;
        assert_eq!(
            plan_inference(&input, &free, false),
            Err(Error::AccountingReviewRequired)
        );
        input[i].unabsorbed_debt = 0;
        input[i].balance = Balance::new(100, 0, 1, 0, 0, 0, 0).unwrap();
        assert_eq!(
            plan_inference(&input, &free, false),
            Err(Error::BudgetInsufficient)
        );
    }
    for balance in [
        Balance::new(0, 100, 0, 0, 0, 0, 0).unwrap(),
        Balance::new(100, 0, 0, 0, 0, 0, 0).unwrap(),
        Balance::new(1000, 1, 0, 0, 0, 0, 0).unwrap(), // E rounds to 0
    ] {
        let mut input = baseline.clone();
        input[0].balance = balance;
        assert_eq!(
            plan_inference(&input, &free, false),
            Err(Error::BudgetInsufficient)
        );
    }
}

#[test]
fn malformed_scope_sets_units_ids_or_revision_metadata_never_create_a_partial_plan() {
    let input = accounts(BudgetUnit::Requests, 100);
    let paid = estimate(BillingClass::Paid);
    for index in 0..5 {
        let mut missing = input.clone();
        missing.remove(index);
        assert_eq!(
            plan_inference(&missing, &paid, false),
            Err(Error::InvalidInput)
        );
    }
    let mut duplicate = input.clone();
    duplicate[1].id = duplicate[0].id.clone();
    assert_eq!(
        plan_inference(&duplicate, &paid, false),
        Err(Error::InvalidInput)
    );
    duplicate = input.clone();
    duplicate[1].scope = BudgetScope::Activity;
    assert_eq!(
        plan_inference(&duplicate, &paid, false),
        Err(Error::InvalidInput)
    );
    for index in 0..5 {
        for field in 0..4 {
            let mut bad = input.clone();
            match field {
                0 => bad[index].id.clear(),
                1 => bad[index].revision = 0,
                2 => bad[index].period = 0,
                _ => bad[index].unabsorbed_debt = -1,
            }
            assert_eq!(plan_inference(&bad, &paid, false), Err(Error::InvalidInput));
        }
    }
    let mut bad_unit = input;
    bad_unit[1].unit = BudgetUnit::Requests;
    assert_eq!(
        plan_inference(&bad_unit, &paid, false),
        Err(Error::InvalidInput)
    );
}

#[test]
fn context_money_and_token_bound_failures_are_checked_before_any_reservation() {
    let input = accounts(BudgetUnit::Requests, 100);
    for field in 0..6 {
        let mut bad = estimate(BillingClass::Paid);
        match field {
            0 => bad.input_tokens = -1,
            1 => bad.max_output_tokens = 0,
            2 => bad.context_limit = 29,
            3 => bad.token_bound_guaranteed = false,
            4 => bad.max_money_nano_usd = None,
            _ => bad.max_money_nano_usd = Some(MoneyBound::Tokens(-1)),
        }
        assert_eq!(
            plan_inference(&input, &bad, false),
            Err(Error::InvalidInput)
        );
    }
    let mut extreme = estimate(BillingClass::Paid);
    extreme.input_tokens = i64::MAX;
    assert_eq!(
        plan_inference(&input, &extreme, false),
        Err(Error::Overflow)
    );
}

#[test]
fn a_fixed_per_request_fee_can_be_bounded_without_a_token_upper_bound() {
    let input = accounts(BudgetUnit::Requests, 100);
    let mut fixed = estimate(BillingClass::Paid);
    fixed.token_bound_guaranteed = false;
    fixed.max_money_nano_usd = Some(MoneyBound::FixedRequest(7));
    assert!(plan_inference(&input, &fixed, false).is_ok());
    fixed.billing = BillingClass::Unknown;
    assert!(plan_inference(&input, &fixed, false).is_ok());
    assert_eq!(
        plan_inference(&accounts(BudgetUnit::Tokens, 100), &fixed, false),
        Err(Error::InvalidInput)
    );
}

#[test]
fn diagnostics_identify_the_actual_activity_or_global_constraint_using_admission_rules() {
    use mederium_domain::budget::{counted_blocking_scopes, inference_blocking_scopes, Pricing};
    let mut input = accounts(BudgetUnit::Requests, 100);
    input[2].balance = Balance::new(100, 6, 0, 0, 0, 0, 0).unwrap();
    assert_eq!(
        inference_blocking_scopes(&input, &estimate(BillingClass::Paid), false).unwrap(),
        vec![BudgetScope::AppMonthly]
    );
    assert_eq!(
        counted_blocking_scopes(&input, 20, Pricing::FixedRequest(7), false).unwrap(),
        vec![BudgetScope::AppMonthly]
    );
    assert_eq!(
        inference_blocking_scopes(&input, &estimate(BillingClass::Paid), true),
        Err(Error::AccountingReviewRequired)
    );
    assert!(
        inference_blocking_scopes(&input, &estimate(BillingClass::VerifiedNoCharge), false)
            .unwrap()
            .is_empty()
    );
    input[0].balance = Balance::new(100, 0, 0, 0, 0, 0, 0).unwrap();
    assert_eq!(
        inference_blocking_scopes(&input, &estimate(BillingClass::VerifiedNoCharge), false)
            .unwrap(),
        vec![BudgetScope::Activity]
    );
}
