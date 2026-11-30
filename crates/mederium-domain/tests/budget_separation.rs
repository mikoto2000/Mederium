use mederium_domain::{budget::*, Error};
fn activity(unit: BudgetUnit) -> AccountSnapshot {
    AccountSnapshot {
        id: "activity".into(),
        scope: BudgetScope::Activity,
        unit,
        period: 1,
        revision: 1,
        balance: Balance::new(100, 100, 0, 0, 0, 0, 0).unwrap(),
        unabsorbed_debt: 0,
    }
}
fn unknown() -> InferenceEstimate {
    InferenceEstimate {
        input_tokens: 10,
        max_output_tokens: 20,
        context_limit: 100,
        token_bound_guaranteed: false,
        billing: BillingClass::Unknown,
        max_money_nano_usd: None,
    }
}
#[test]
fn uncapped_requests_reserve_one_without_inventing_a_zero_fee() {
    let plan = plan_inference(&[activity(BudgetUnit::Requests)], &unknown(), false).unwrap();
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].amount, 1);
    validate_reservation_plan(&plan).unwrap();
    assert_eq!(Pricing::Unknown.settlement_money(true, None).unwrap(), None);
}
#[test]
fn uncapped_tokens_still_require_a_safe_bound_and_money_activity_is_legacy_only() {
    assert_eq!(
        plan_inference(&[activity(BudgetUnit::Tokens)], &unknown(), false),
        Err(Error::InvalidInput)
    );
    let mut estimate = unknown();
    estimate.token_bound_guaranteed = true;
    assert_eq!(
        plan_inference(&[activity(BudgetUnit::Tokens)], &estimate, false).unwrap()[0].amount,
        30
    );
    assert_eq!(
        plan_inference(&[activity(BudgetUnit::MoneyNanoUsd)], &estimate, false),
        Err(Error::InvalidInput)
    );
}
#[test]
fn uncapped_never_bypasses_accounting_guard_or_debt() {
    assert_eq!(
        plan_inference(&[activity(BudgetUnit::Requests)], &unknown(), true),
        Err(Error::AccountingReviewRequired)
    );
    let mut a = activity(BudgetUnit::Requests);
    a.unabsorbed_debt = 1;
    assert_eq!(
        plan_inference(&[a], &unknown(), false),
        Err(Error::AccountingReviewRequired)
    );
}
