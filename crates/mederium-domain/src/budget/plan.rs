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

/// Pure admission only. Storage must revalidate these frozen revisions and
/// reserve every row atomically before any send intent or network call.
pub fn plan_inference(
    accounts: &[AccountSnapshot],
    estimate: &InferenceEstimate,
    accounting_guard: bool,
) -> Result<Vec<PlannedReservation>, Error> {
    if accounting_guard {
        return Err(Error::AccountingReviewRequired);
    }
    let scopes: BTreeSet<_> = accounts.iter().map(|a| a.scope).collect();
    let ids: BTreeSet<_> = accounts.iter().map(|a| &a.id).collect();
    if accounts.len() != 5
        || scopes.len() != 5
        || ids.len() != 5
        || accounts.iter().any(|a| {
            a.id.is_empty()
                || a.period == 0
                || a.revision <= 0
                || a.unabsorbed_debt < 0
                || (a.scope != BudgetScope::Activity && a.unit != BudgetUnit::MoneyNanoUsd)
        })
        || estimate.input_tokens < 0
        || estimate.max_output_tokens <= 0
        || estimate.context_limit <= 0
    {
        return Err(Error::InvalidInput);
    }
    let tokens = estimate
        .input_tokens
        .checked_add(estimate.max_output_tokens)
        .ok_or(Error::Overflow)?;
    if tokens > estimate.context_limit {
        return Err(Error::InvalidInput);
    }
    let money = match (estimate.billing, estimate.max_money_nano_usd) {
        (BillingClass::VerifiedNoCharge, None | Some(MoneyBound::FixedRequest(0))) => 0,
        (BillingClass::VerifiedNoCharge, Some(MoneyBound::Tokens(0))) => 0,
        (BillingClass::VerifiedNoCharge, _) => return Err(Error::InvalidInput),
        (_, Some(MoneyBound::Tokens(value))) if estimate.token_bound_guaranteed && value >= 0 => {
            value
        }
        (_, Some(MoneyBound::FixedRequest(value))) if value >= 0 => value,
        _ => return Err(Error::InvalidInput),
    };
    let mut plan = Vec::with_capacity(5);
    for account in accounts {
        if account.unabsorbed_debt > 0 {
            return Err(Error::AccountingReviewRequired);
        }
        if account.scope == BudgetScope::Activity {
            if account.unit == BudgetUnit::Tokens && !estimate.token_bound_guaranteed {
                return Err(Error::InvalidInput);
            }
            if account.balance.energy() == 0 {
                return Err(Error::BudgetInsufficient);
            }
        }
        let amount = match account.unit {
            BudgetUnit::Requests => 1,
            BudgetUnit::Tokens => tokens,
            BudgetUnit::MoneyNanoUsd => money,
        };
        if account.balance.available()? < amount {
            return Err(Error::BudgetInsufficient);
        }
        plan.push(PlannedReservation {
            account_id: account.id.clone(),
            scope: account.scope,
            period: account.period,
            revision: account.revision,
            amount,
        });
    }
    plan.sort_by_key(|p| p.scope);
    Ok(plan)
}
