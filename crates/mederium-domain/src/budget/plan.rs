use super::Balance;
use crate::Error;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BudgetScope {
    Activity,
    AppDaily,
    AppMonthly,
    WorldDaily,
    WorldMonthly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetUnit {
    MoneyNanoUsd,
    Tokens,
    Requests,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillingClass {
    Paid,
    VerifiedNoCharge,
    Unknown,
}

/// The native profile/price adapter supplies the validated bound and its basis.
/// Fixed-per-request fees do not require token estimates to be upper bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyBound {
    Tokens(i64),
    FixedRequest(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InferenceEstimate {
    pub input_tokens: i64,
    pub max_output_tokens: i64,
    pub context_limit: i64,
    pub token_bound_guaranteed: bool,
    pub billing: BillingClass,
    pub max_money_nano_usd: Option<MoneyBound>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSnapshot {
    pub id: String,
    pub scope: BudgetScope,
    pub unit: BudgetUnit,
    pub period: u64,
    pub revision: i64,
    pub balance: Balance,
    pub unabsorbed_debt: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedReservation {
    pub account_id: String,
    pub scope: BudgetScope,
    pub period: u64,
    pub revision: i64,
    pub amount: i64,
}

fn valid_scope_set<'a>(entries: impl Iterator<Item = (&'a str, BudgetScope)>) -> bool {
    let mut scopes = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut count = 0;
    for (id, scope) in entries {
        if id.is_empty() || count == 5 {
            return false;
        }
        count += 1;
        ids.insert(id);
        scopes.insert(scope);
    }
    (count == 5 && ids.len() == 5 && scopes.len() == 5)
        || (count == 1 && ids.len() == 1 && scopes.contains(&BudgetScope::Activity))
}

pub fn validate_reservation_plan(plan: &[PlannedReservation]) -> Result<(), Error> {
    if !valid_scope_set(plan.iter().map(|r| (r.account_id.as_str(), r.scope)))
        || plan
            .iter()
            .any(|r| r.period == 0 || r.revision <= 0 || r.amount < 0)
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

/// Pure admission only. Storage must revalidate these frozen revisions and
/// reserve every row atomically before any send intent or network call.
pub fn plan_inference(
    accounts: &[AccountSnapshot],
    estimate: &InferenceEstimate,
    accounting_guard: bool,
) -> Result<Vec<PlannedReservation>, Error> {
    validate_accounts(accounts, accounting_guard)?;
    let (tokens, money) = inference_quantities(estimate, accounts.len() == 5)?;
    plan_quantities(accounts, tokens, money)
}
fn inference_quantities(
    estimate: &InferenceEstimate,
    protected: bool,
) -> Result<(Option<i64>, i64), Error> {
    if estimate.input_tokens < 0 || estimate.max_output_tokens <= 0 || estimate.context_limit <= 0 {
        return Err(Error::InvalidInput);
    }
    let tokens = estimate
        .input_tokens
        .checked_add(estimate.max_output_tokens)
        .ok_or(Error::Overflow)?;
    if tokens > estimate.context_limit {
        return Err(Error::InvalidInput);
    }
    // The native service selects this shape only after explicit uncapped consent.
    // This local zero is an unused planning quantity, never a recorded fee.
    let money = if !protected {
        0
    } else {
        match (estimate.billing, estimate.max_money_nano_usd) {
            (BillingClass::VerifiedNoCharge, None | Some(MoneyBound::FixedRequest(0))) => 0,
            (BillingClass::VerifiedNoCharge, Some(MoneyBound::Tokens(0))) => 0,
            (BillingClass::VerifiedNoCharge, _) => return Err(Error::InvalidInput),
            (_, Some(MoneyBound::Tokens(value)))
                if estimate.token_bound_guaranteed && value >= 0 =>
            {
                value
            }
            (_, Some(MoneyBound::FixedRequest(value))) if value >= 0 => value,
            _ => return Err(Error::InvalidInput),
        }
    };
    Ok((estimate.token_bound_guaranteed.then_some(tokens), money))
}

/// A verified zero-fee metadata request is still one finite HTTP request.
/// The native adapter must establish the free tariff and choose the dedicated
/// request account; this projection does not authorize any network operation.
/// No invented model output/context estimate is required for metadata.
pub fn plan_verified_free_request(
    accounts: &[AccountSnapshot],
    accounting_guard: bool,
) -> Result<Vec<PlannedReservation>, Error> {
    validate_accounts(accounts, accounting_guard)?;
    if accounts.iter().any(|account| {
        account.scope == BudgetScope::Activity && account.unit != BudgetUnit::Requests
    }) {
        return Err(Error::InvalidInput);
    }
    plan_quantities(accounts, None, 0)
}

/// Necessary conditions before obtaining an exact count. Assumes the smallest
/// possible input only to reject budgets that cannot fit even that request.
/// Returns no plan or estimate: success is never an admission authorization.
pub fn counted_request_may_fit(
    accounts: &[AccountSnapshot],
    max_output_tokens: i64,
    pricing: super::Pricing,
    accounting_guard: bool,
) -> Result<(), Error> {
    validate_accounts(accounts, accounting_guard)?;
    let money = if accounts.len() == 1 {
        0
    } else {
        counted_money(max_output_tokens, pricing)?
    };
    plan_quantities(accounts, Some(max_output_tokens), money).map(|_| ())
}
fn counted_money(max_output_tokens: i64, pricing: super::Pricing) -> Result<i64, Error> {
    if max_output_tokens <= 0 {
        return Err(Error::InvalidInput);
    }
    let money = match pricing.reservation_bound(0, max_output_tokens, true)? {
        None if pricing == super::Pricing::VerifiedNoCharge => 0,
        Some(MoneyBound::Tokens(value) | MoneyBound::FixedRequest(value)) if value >= 0 => value,
        _ => return Err(Error::InvalidInput),
    };
    Ok(money)
}

fn validate_accounts(accounts: &[AccountSnapshot], accounting_guard: bool) -> Result<(), Error> {
    if accounting_guard {
        return Err(Error::AccountingReviewRequired);
    }
    if !valid_scope_set(accounts.iter().map(|a| (a.id.as_str(), a.scope)))
        || accounts.iter().any(|a| {
            a.id.is_empty()
                || a.period == 0
                || a.revision <= 0
                || a.unabsorbed_debt < 0
                || (a.scope != BudgetScope::Activity && a.unit != BudgetUnit::MoneyNanoUsd)
        })
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

fn plan_quantities(
    accounts: &[AccountSnapshot],
    guaranteed_tokens: Option<i64>,
    money: i64,
) -> Result<Vec<PlannedReservation>, Error> {
    let mut plan = Vec::with_capacity(5);
    for account in accounts {
        plan.push(plan_account(account, guaranteed_tokens, money)?);
    }
    plan.sort_by_key(|p| p.scope);
    Ok(plan)
}

fn plan_account(
    account: &AccountSnapshot,
    guaranteed_tokens: Option<i64>,
    money: i64,
) -> Result<PlannedReservation, Error> {
    if account.unabsorbed_debt > 0 {
        return Err(Error::AccountingReviewRequired);
    }
    if account.scope == BudgetScope::Activity {
        if account.unit == BudgetUnit::MoneyNanoUsd
            || (account.unit == BudgetUnit::Tokens && guaranteed_tokens.is_none())
        {
            return Err(Error::InvalidInput);
        }
        if account.balance.energy() == 0 {
            return Err(Error::BudgetInsufficient);
        }
    }
    let amount = match account.unit {
        BudgetUnit::Requests => 1,
        BudgetUnit::Tokens => guaranteed_tokens.ok_or(Error::InvalidInput)?,
        BudgetUnit::MoneyNanoUsd => money,
    };
    if account.balance.available()? < amount {
        return Err(Error::BudgetInsufficient);
    }
    Ok(PlannedReservation {
        account_id: account.id.clone(),
        scope: account.scope,
        period: account.period,
        revision: account.revision,
        amount,
    })
}
/// Read-only explanation of necessary admission constraints. It returns no
/// reservation plan and never authorizes sending or changing a balance.
pub fn inference_blocking_scopes(
    accounts: &[AccountSnapshot],
    estimate: &InferenceEstimate,
    guard: bool,
) -> Result<Vec<BudgetScope>, Error> {
    validate_accounts(accounts, guard)?;
    let (tokens, money) = inference_quantities(estimate, accounts.len() == 5)?;
    blocking_scopes(accounts, tokens, money)
}
pub fn counted_blocking_scopes(
    accounts: &[AccountSnapshot],
    max_output: i64,
    pricing: super::Pricing,
    guard: bool,
) -> Result<Vec<BudgetScope>, Error> {
    validate_accounts(accounts, guard)?;
    blocking_scopes(
        accounts,
        Some(max_output),
        if accounts.len() == 1 {
            0
        } else {
            counted_money(max_output, pricing)?
        },
    )
}
fn blocking_scopes(
    accounts: &[AccountSnapshot],
    tokens: Option<i64>,
    money: i64,
) -> Result<Vec<BudgetScope>, Error> {
    let mut result = vec![];
    for account in accounts {
        match plan_account(account, tokens, money) {
            Ok(_) => {}
            Err(
                Error::BudgetInsufficient | Error::AccountingReviewRequired | Error::InvalidInput,
            ) => result.push(account.scope),
            Err(error) => return Err(error),
        }
    }
    result.sort();
    Ok(result)
}

pub fn free_request_blocking_scopes(
    accounts: &[AccountSnapshot],
    guard: bool,
) -> Result<Vec<BudgetScope>, Error> {
    validate_accounts(accounts, guard)?;
    if accounts.iter().any(|account| {
        account.scope == BudgetScope::Activity && account.unit != BudgetUnit::Requests
    }) {
        return Err(Error::InvalidInput);
    }
    blocking_scopes(accounts, None, 0)
}
