//! Runtime-independent calendar boundaries; no balances or monetary refill.
use crate::Error;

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
