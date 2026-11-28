use crate::Error;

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
