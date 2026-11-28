use super::{fund_origin_overages, Balance, OriginFunding, OriginOverage};
use crate::Error;

/// Only an adjacent authorized period may replenish. Skipped/changed calendars
/// need a separate explicit clock/configuration decision. Unpaid negative
/// balances stay closed until debt transfer is integrated; never reset them.
pub fn roll_period(
    balance: Balance,
    current: Option<PeriodWindow>,
    next: PeriodWindow,
) -> Result<Balance, Error> {
    if current.is_some_and(|old| old.end_ms() != next.start_ms()) {
        return Err(Error::Conflict);
    }
    if balance.available()? < 0 {
        return Err(Error::BudgetInsufficient);
    }
    balance.next_period()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeriodRollover {
    pub balance: Balance,
    /// Persist every remaining unfunded origin as debt before replacing C.
    pub funding: OriginFunding,
}

/// The calendar adapter supplies the first new-zone civil period after the
/// old label, and the period containing observed UTC. Never grant a repeated
/// label. A longer transition keeps its original one grant until its end.
pub fn timezone_transition_window(
    current: PeriodWindow,
    minimum_next: PeriodWindow,
    observed: PeriodWindow,
    utc_ms: i64,
    confirmed_gap: bool,
) -> Result<PeriodWindow, Error> {
    if utc_ms < current.end_ms()
        || (!confirmed_gap && observed.start_ms() > minimum_next.start_ms())
    {
        return Err(Error::Conflict);
    }
    let start = if confirmed_gap && observed.end_ms() >= minimum_next.end_ms() {
        current.end_ms().max(observed.start_ms())
    } else {
        current.end_ms()
    };
    let result = PeriodWindow::new(start, minimum_next.end_ms().max(observed.end_ms()))?;
    if !result.contains(utc_ms) {
        return Err(Error::Conflict);
    }
    Ok(result)
}

pub fn roll_period_with_origin(
    balance: Balance,
    origins: &[OriginOverage],
    current: Option<PeriodWindow>,
    next: PeriodWindow,
) -> Result<PeriodRollover, Error> {
    if current.is_some_and(|old| old.end_ms() != next.start_ms()) {
        return Err(Error::Conflict);
    }
    roll_confirmed_period_with_origin(balance, origins, current, next)
}

/// One current grant after an explicit native approval. A skipped interval
/// neither repeats grants nor transfers unused funds. Earlier/overlapping
/// windows are rejected even when the user confirmed a clock review.
pub fn roll_confirmed_period_with_origin(
    balance: Balance,
    origins: &[OriginOverage],
    current: Option<PeriodWindow>,
    next: PeriodWindow,
) -> Result<PeriodRollover, Error> {
    if current.is_some_and(|old| old.end_ms() > next.start_ms()) {
        return Err(Error::Conflict);
    }
    Ok(PeriodRollover {
        balance: balance.next_period()?,
        funding: fund_origin_overages(balance, origins)?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefillKind {
    Manual,
    Daily,
    Monthly,
}

/// Persisted UTC boundaries. The calendar adapter resolves local civil times;
/// domain rules need neither timezone data nor access to the system clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeriodWindow {
    start_ms: i64,
    end_ms: i64,
}

impl PeriodWindow {
    pub fn new(start_ms: i64, end_ms: i64) -> Result<Self, Error> {
        if start_ms >= end_ms {
            return Err(Error::InvalidInput);
        }
        Ok(Self { start_ms, end_ms })
    }

    pub fn start_ms(&self) -> i64 {
        self.start_ms
    }

    pub fn end_ms(&self) -> i64 {
        self.end_ms
    }

    pub fn contains(&self, utc_ms: i64) -> bool {
        self.start_ms <= utc_ms && utc_ms < self.end_ms
    }
}
