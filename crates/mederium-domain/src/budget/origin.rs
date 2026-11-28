use super::{Balance, CarriedDebt};
use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OriginOverage {
    reserved: i64,
    actual: i64,
    covered: i64,
}

impl OriginOverage {
    /// Coverage must come from the durable funding ledger, never a UI input.
    pub fn new(reserved: i64, actual: i64, covered: i64) -> Result<Self, Error> {
        if reserved < 0 || actual < 0 || covered < 0 || covered > (actual - reserved).max(0) {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            reserved,
            actual,
            covered,
        })
    }

    pub fn covered(&self) -> i64 {
        self.covered
    }

    pub fn unfunded(&self) -> i64 {
        (self.actual - self.reserved).max(0) - self.covered
    }

    pub fn revise(self, actual: i64) -> Result<Self, Error> {
        if actual < 0 {
            return Err(Error::InvalidInput);
        }
        Self::new(
            self.reserved,
            actual,
            self.covered.min((actual - self.reserved).max(0)),
        )
    }

    pub fn to_carried(self, origin_period: u64, revision: i64) -> Result<CarriedDebt, Error> {
        CarriedDebt::from_closed_period(
            origin_period,
            self.reserved,
            self.actual,
            self.covered,
            revision,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginFunding {
    pub overages: Vec<OriginOverage>,
    pub newly_covered: i64,
}

/// Visit all current-origin overages in durable creation order. Their full
/// actual costs must already be reflected in C. Coverage marks which of those
/// costs have funds; it never subtracts them again. Holds and cross-period
/// absorption remain in the supplied balance and cannot be borrowed.
pub fn fund_origin_overages(
    balance: Balance,
    oldest_first: &[OriginOverage],
) -> Result<OriginFunding, Error> {
    let actual: i128 = oldest_first.iter().map(|o| i128::from(o.actual)).sum();
    if actual > i128::from(balance.consumed()) {
        return Err(Error::InvalidInput);
    }
    let pending: i128 = oldest_first.iter().map(|o| i128::from(o.unfunded())).sum();
    // An origin deficit is already visible through C. Only the part of pending
    // overage outside that deficit is funded. A grant can cover the deficit
    // without consuming another unit on top of the same recorded actual cost.
    let newly_covered =
        i64::try_from((pending + i128::from(balance.available()?)).clamp(0, pending))
            .map_err(|_| Error::Overflow)?;
    let mut remaining = newly_covered;
    let mut overages = oldest_first.to_vec();
    for overage in &mut overages {
        let covered = remaining.min(overage.unfunded());
        overage.covered += covered; // <= actual-reserved, hence cannot overflow.
        remaining -= covered;
    }
    Ok(OriginFunding {
        overages,
        newly_covered,
    })
}
