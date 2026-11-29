//! Exact text conversion at the UI boundary. No JavaScript number or floating
//! point value is used for money, token totals or request budgets.
use mederium_domain::{budget::BudgetUnit, Error};

const NANO_USD: i128 = 1_000_000_000;

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

pub fn parse_budget_amount(unit: BudgetUnit, input: &str) -> Result<i64, Error> {
    if input.len() > 32 {
        return Err(Error::InvalidInput);
    }
    let text = input.trim();
    if unit != BudgetUnit::MoneyNanoUsd {
        if !digits(text) {
            return Err(Error::InvalidInput);
        }
        return text.parse().map_err(|_| Error::Overflow);
    }
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) if digits(fraction) && fraction.len() <= 9 => {
            (whole, Some(fraction))
        }
        Some(_) => return Err(Error::InvalidInput),
        None => (text, None),
    };
    if !digits(whole) {
        return Err(Error::InvalidInput);
    }
    let whole: i128 = whole.parse().map_err(|_| Error::Overflow)?;
    let fraction = if let Some(fraction) = fraction {
        let value: i128 = fraction.parse().map_err(|_| Error::Overflow)?;
        value * 10i128.pow(9 - fraction.len() as u32)
    } else {
        0
    };
    let amount = whole
        .checked_mul(NANO_USD)
        .and_then(|v| v.checked_add(fraction))
        .ok_or(Error::Overflow)?;
    i64::try_from(amount).map_err(|_| Error::Overflow)
}

pub fn format_budget_amount(unit: BudgetUnit, amount: i64) -> String {
    if unit != BudgetUnit::MoneyNanoUsd {
        return amount.to_string();
    }
    let absolute = i128::from(amount).abs();
    let whole = absolute / NANO_USD;
    let fraction = absolute % NANO_USD;
    let magnitude = if fraction == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{fraction:09}")
            .trim_end_matches('0')
            .to_owned()
    };
    if amount < 0 {
        format!("-{magnitude}")
    } else {
        magnitude
    }
}
