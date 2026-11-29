use crate::Error;

/// One reservation's overage discovered after its origin period closed.
/// The caller binds this value to (execution, account) and persists changes
/// atomically with evidence and balance entries. Same-origin consumption is
/// handled by settlement, never by this cross-period adjustment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarriedDebt {
    origin_period: u64,
    last_period: u64,
    reserved: i64,
    actual: i64,
    origin_coverage: i64,
    revision: i64,
    allocations: Vec<(u64, i64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtCorrection {
    pub debt: CarriedDebt,
    /// Credit to the current period, not a reduction in invoiced usage.
    pub refund: i64,
    /// Original allocation periods and amounts, newest allocation first.
    pub reversed: Vec<(u64, i64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtAbsorption {
    pub debt: CarriedDebt,
    pub absorbed: i64,
}

impl CarriedDebt {
    pub fn new(origin_period: u64, reserved: i64) -> Result<Self, Error> {
        if origin_period == 0 || reserved < 0 {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            origin_period,
            last_period: origin_period,
            reserved,
            actual: 0,
            origin_coverage: 0,
            revision: 0,
            allocations: Vec::new(),
        })
    }

    /// Import only coverage actually funded by the closed origin's grants.
    /// It was already charged through origin consumption, not debt absorption.
    pub fn from_closed_period(
        origin_period: u64,
        reserved: i64,
        actual: i64,
        origin_coverage: i64,
        revision: i64,
    ) -> Result<Self, Error> {
        let mut debt = Self::new(origin_period, reserved)?;
        if actual < 0
            || origin_coverage < 0
            || revision <= 0
            || origin_coverage > (actual - reserved).max(0)
        {
            return Err(Error::InvalidInput);
        }
        debt.actual = actual;
        debt.origin_coverage = origin_coverage;
        debt.revision = revision;
        Ok(debt)
    }

    pub fn actual(&self) -> i64 {
        self.actual
    }

    pub fn target(&self) -> i64 {
        (self.actual - self.reserved).max(0) - self.origin_coverage
    }

    pub fn origin_coverage(&self) -> i64 {
        self.origin_coverage
    }

    pub fn net_absorbed(&self) -> i64 {
        // Private construction maintains sum <= target <= i64::MAX.
        self.allocations.iter().map(|(_, amount)| amount).sum()
    }

    pub fn unabsorbed(&self) -> i64 {
        self.target() - self.net_absorbed()
    }

    fn check_period(&self, period: u64) -> Result<(), Error> {
        if period <= self.origin_period {
            return Err(Error::InvalidInput);
        }
        if period < self.last_period {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    pub fn revise(
        &self,
        actual: i64,
        revision: i64,
        current_period: u64,
    ) -> Result<DebtCorrection, Error> {
        self.check_period(current_period)?;
        if actual < 0 || revision <= 0 {
            return Err(Error::InvalidInput);
        }
        if revision < self.revision || (revision == self.revision && actual != self.actual) {
            return Err(Error::Conflict);
        }
        if revision == self.revision {
            return Ok(DebtCorrection {
                debt: self.clone(),
                refund: 0,
                reversed: Vec::new(),
            });
        }
        let mut next = self.clone();
        next.actual = actual;
        // A downward correction may reduce origin coverage but cannot turn
        // discarded old-period grant into current-period credit.
        next.origin_coverage = next.origin_coverage.min((actual - self.reserved).max(0));
        next.revision = revision;
        next.last_period = current_period;
        // Unabsorbed debt disappears first. Only an excess of actual prior
        // absorption over the corrected target can create a credit.
        let refund = (self.net_absorbed() - next.target()).max(0);
        let mut remaining = refund;
        let mut reversed = Vec::new();
        for (period, amount) in next.allocations.iter_mut().rev() {
            let reverse = remaining.min(*amount);
            if reverse > 0 {
                *amount -= reverse;
                remaining -= reverse;
                reversed.push((*period, reverse));
            }
        }
        next.allocations.retain(|(_, amount)| *amount > 0);
        Ok(DebtCorrection {
            debt: next,
            refund,
            reversed,
        })
    }

    /// Apply in oldest-debt order using the current balance's nonnegative free
    /// funds. The caller subtracts this result before visiting the next debt;
    /// held reservations are never funds, and no invoice is added here.
    pub fn absorb(&self, available: i64, current_period: u64) -> Result<DebtAbsorption, Error> {
        self.check_period(current_period)?;
        if available < 0 {
            return Err(Error::InvalidInput);
        }
        let absorbed = self.unabsorbed().min(available);
        let mut next = self.clone();
        next.last_period = current_period;
        if absorbed > 0 {
            next.allocations.push((current_period, absorbed));
        }
        Ok(DebtAbsorption {
            debt: next,
            absorbed,
        })
    }
}
