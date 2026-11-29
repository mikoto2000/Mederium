use super::PeriodWindow;
use crate::Error;

/// A wall/monotonic discrepancy beyond one minute is a conservative review
/// threshold, not additional credit or a provider billing guarantee.
pub const CLOCK_SKEW_TOLERANCE_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockReading {
    pub utc_ms: i64,
    pub monotonic_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockReview {
    Backward,
    Forward,
    Monotonic,
    Unobserved,
    PeriodGap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockStatus {
    Trusted,
    Review(ClockReview),
}

/// The adapter persists the high-water mark and any required review. No clock
/// mutation, refill, scheduler transition or automatic confirmation occurs here.
#[derive(Clone, Debug, Default)]
pub struct BudgetClock {
    high_water: Option<i64>,
    previous: Option<ClockReading>,
    anchor: Option<ClockReading>,
    review: Option<ClockReview>,
}

impl BudgetClock {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn recover(high_water: i64) -> Self {
        Self {
            high_water: Some(high_water),
            ..Self::default()
        }
    }
    pub fn high_water_utc_ms(&self) -> Option<i64> {
        self.high_water
    }
    pub fn restore(high_water: Option<i64>, review: Option<ClockReview>) -> Self {
        Self {
            high_water,
            review,
            ..Self::default()
        }
    }
    pub fn status(&self) -> ClockStatus {
        self.review
            .map(ClockStatus::Review)
            .unwrap_or(ClockStatus::Trusted)
    }
    pub fn require_review(&mut self, reason: ClockReview) {
        self.review.get_or_insert(reason);
    }
    pub fn observe(&mut self, reading: ClockReading) -> ClockStatus {
        if let Some(reason) = self.review {
            return ClockStatus::Review(reason);
        }
        let reason = if self.high_water.is_some_and(|water| reading.utc_ms < water) {
            Some(ClockReview::Backward)
        } else if let Some(previous) = self.previous {
            if reading.monotonic_ms < previous.monotonic_ms {
                Some(ClockReview::Monotonic)
            } else {
                let anchor = self.anchor.unwrap_or(previous);
                let wall = i128::from(reading.utc_ms) - i128::from(anchor.utc_ms);
                let elapsed = i128::from(reading.monotonic_ms) - i128::from(anchor.monotonic_ms);
                let skew = wall - elapsed;
                if skew > i128::from(CLOCK_SKEW_TOLERANCE_MS) {
                    Some(ClockReview::Forward)
                } else if skew < -i128::from(CLOCK_SKEW_TOLERANCE_MS) {
                    Some(ClockReview::Backward)
                } else {
                    None
                }
            }
        } else if self.high_water.is_some_and(|water| {
            i128::from(reading.utc_ms) - i128::from(water) > i128::from(CLOCK_SKEW_TOLERANCE_MS)
        }) {
            Some(ClockReview::Unobserved)
        } else {
            None
        };
        if let Some(reason) = reason {
            self.review = Some(reason);
            ClockStatus::Review(reason)
        } else {
            self.high_water = Some(reading.utc_ms);
            self.previous = Some(reading);
            self.anchor.get_or_insert(reading);
            ClockStatus::Trusted
        }
    }
    /// The native caller must prove that every active budget stays in its
    /// current period, with no refill or timezone transition. Only a missing
    /// restart anchor may be recovered; detected clock anomalies stay sticky.
    pub fn observe_same_period(&mut self, reading: ClockReading) -> ClockStatus {
        if self.previous.is_none()
            && matches!(self.review, None | Some(ClockReview::Unobserved))
            && self.high_water.is_none_or(|water| reading.utc_ms >= water)
        {
            self.review = None;
            self.high_water = Some(reading.utc_ms);
            self.previous = Some(reading);
            self.anchor = Some(reading);
            ClockStatus::Trusted
        } else {
            self.observe(reading)
        }
    }
    /// Called only after the native layer records explicit approval. A wall
    /// clock older than the existing high water cannot reopen an old period.
    pub fn confirm(&mut self, reading: ClockReading) -> Result<(), Error> {
        if self.high_water.is_some_and(|water| reading.utc_ms < water)
            || self
                .previous
                .is_some_and(|last| reading.monotonic_ms < last.monotonic_ms)
        {
            return Err(Error::InvalidInput);
        }
        self.high_water = Some(reading.utc_ms);
        self.previous = Some(reading);
        self.anchor = Some(reading);
        self.review = None;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefillDecision {
    Keep,
    Advance,
    Review,
}

/// The native calendar supplies the period containing the observed UTC instant.
/// A gap never produces a loop of missed grants. Explicit approval is required
/// before opening a single new current period after a skipped interval.
pub fn plan_calendar_refill(current: PeriodWindow, observed: PeriodWindow) -> RefillDecision {
    if current.end_ms() == observed.end_ms() && observed.start_ms() <= current.start_ms() {
        RefillDecision::Keep
    } else if current.end_ms() == observed.start_ms() {
        RefillDecision::Advance
    } else {
        RefillDecision::Review
    }
}
