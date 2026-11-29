//! Budget quantities only. Period identity, evidence and persistence live outside
//! this immutable projection; a calendar refill is never a settlement or refund.
use crate::Error;
mod pricing;
pub use pricing::{CachePricing, Pricing, TokenPrices, TokenUsage};
mod clock;
pub use clock::{
    plan_calendar_refill, BudgetClock, ClockReading, ClockReview, ClockStatus, RefillDecision,
    CLOCK_SKEW_TOLERANCE_MS,
};

mod debt;
pub use debt::{CarriedDebt, DebtAbsorption, DebtCorrection};
mod plan;
pub use plan::{
    counted_blocking_scopes, counted_request_may_fit, free_request_blocking_scopes,
    inference_blocking_scopes, plan_inference, plan_verified_free_request,
    validate_reservation_plan, AccountSnapshot, BillingClass, BudgetScope, BudgetUnit,
    InferenceEstimate, MoneyBound, PlannedReservation,
};
mod period;
pub use period::{
    roll_confirmed_period_with_origin, roll_period, roll_period_with_origin,
    timezone_transition_window, PeriodRollover, PeriodWindow, RefillKind,
};
mod origin;
pub use origin::{fund_origin_overages, OriginFunding, OriginOverage};
mod settings;
pub use settings::{BudgetAccountSpec, BudgetOwnerKind, GlobalLimits};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Balance {
    capacity: i64,
    granted: i64,
    consumed: i64,
    held: i64,
    carried_holds: i64,
    absorbed_debt: i64,
    refunded_debt: i64,
}

impl Balance {
    pub fn new(
        capacity: i64,
        granted: i64,
        consumed: i64,
        held: i64,
        carried_holds: i64,
        absorbed_debt: i64,
        refunded_debt: i64,
    ) -> Result<Self, Error> {
        if [
            capacity,
            granted,
            consumed,
            held,
            carried_holds,
            absorbed_debt,
            refunded_debt,
        ]
        .iter()
        .any(|v| *v < 0)
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            capacity,
            granted,
            consumed,
            held,
            carried_holds,
            absorbed_debt,
            refunded_debt,
        })
    }

    pub fn capacity(&self) -> i64 {
        self.capacity
    }
    pub fn granted(&self) -> i64 {
        self.granted
    }
    pub fn consumed(&self) -> i64 {
        self.consumed
    }
    pub fn held(&self) -> i64 {
        self.held
    }
    pub fn carried_holds(&self) -> i64 {
        self.carried_holds
    }
    pub fn absorbed_debt(&self) -> i64 {
        self.absorbed_debt
    }
    pub fn refunded_debt(&self) -> i64 {
        self.refunded_debt
    }

    fn available_wide(&self) -> i128 {
        i128::from(self.granted)
            - i128::from(self.consumed)
            - i128::from(self.held)
            - i128::from(self.carried_holds)
            - i128::from(self.absorbed_debt)
            + i128::from(self.refunded_debt)
    }

    /// Preserve negative balances. Overflow is an error, never unlimited credit.
    pub fn available(&self) -> Result<i64, Error> {
        i64::try_from(self.available_wide()).map_err(|_| Error::Overflow)
    }

    pub fn energy(&self) -> u8 {
        if self.capacity == 0 {
            return 0;
        }
        (100 * self.available_wide() / i128::from(self.capacity)).clamp(0, 100) as u8
    }

    pub fn grant(self, additional: i64) -> Result<Self, Error> {
        if additional <= 0 {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            granted: self
                .granted
                .checked_add(additional)
                .ok_or(Error::Overflow)?,
            ..self
        })
    }

    pub fn with_capacity(self, capacity: i64) -> Result<Self, Error> {
        if capacity < 0 {
            return Err(Error::InvalidInput);
        }
        Ok(Self { capacity, ..self })
    }

    /// Caller opens a unique approved period. Unused grants and adjustments do
    /// not carry; unresolved older reservations do. The debt book allocates any
    /// still-unabsorbed debt separately, without charging settled debt again.
    pub fn next_period(self) -> Result<Self, Error> {
        Self::new(
            self.capacity,
            self.capacity,
            0,
            0,
            self.held
                .checked_add(self.carried_holds)
                .ok_or(Error::Overflow)?,
            0,
            0,
        )
    }
}
