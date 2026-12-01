//! World token cap rules. No prices, clock source, runtime or persistence.
use super::usage::{NormalizedUsage, ReservationBound};
use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cycle {
    Daily,
    Monthly,
    Manual,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    Unconfirmed,
    Uncapped,
    Capped { capacity: i64, cycle: Cycle },
}
impl Policy {
    pub fn capped(capacity: i64, cycle: Cycle) -> Result<Self, Error> {
        let policy = Self::Capped { capacity, cycle };
        policy.validate()?;
        Ok(policy)
    }
    fn validate(self) -> Result<(), Error> {
        if matches!(self, Self::Capped {capacity, ..} if capacity <= 0) {
            Err(Error::InvalidInput)
        } else {
            Ok(())
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Unconfirmed,
    Guarded,
    Insufficient,
    NoEligibleResident,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Ready { hold: i64 },
    Blocked(Block),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettlementPlan {
    Unknown,
    Known {
        consumed: i64,
        held: i64,
        delta: i64,
        overrun: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenBudget {
    policy: Policy,
    consumed: i64,
    held: i64,
}
impl TokenBudget {
    pub fn new(policy: Policy, consumed: i64, held: i64) -> Result<Self, Error> {
        policy.validate()?;
        if consumed < 0 || held < 0 {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            policy,
            consumed,
            held,
        })
    }
    pub fn policy(&self) -> Policy {
        self.policy
    }
    pub fn consumed(&self) -> i64 {
        self.consumed
    }
    pub fn held(&self) -> i64 {
        self.held
    }
    pub fn available(&self) -> Result<Option<i64>, Error> {
        match self.policy {
            Policy::Unconfirmed => Err(Error::GateClosed),
            Policy::Uncapped => Ok(None),
            Policy::Capped { capacity, .. } => i64::try_from(
                i128::from(capacity) - i128::from(self.consumed) - i128::from(self.held),
            )
            .map(Some)
            .map_err(|_| Error::Overflow),
        }
    }
    pub fn reconfigure(&self, policy: Policy) -> Result<Self, Error> {
        if policy == Policy::Unconfirmed {
            return Err(Error::InvalidInput);
        }
        Self::new(policy, self.consumed, self.held)
    }
    /// The native layer must atomically compare the snapshot revision and apply
    /// this entire plan. It must never reserve a prefix of the cohort.
    pub fn admit(&self, bounds: &[ReservationBound], guarded: bool) -> Result<Admission, Error> {
        if guarded {
            return Ok(Admission::Blocked(Block::Guarded));
        }
        if self.policy == Policy::Unconfirmed {
            return Ok(Admission::Blocked(Block::Unconfirmed));
        }
        if bounds.is_empty() {
            return Ok(Admission::Blocked(Block::NoEligibleResident));
        }
        let total = bounds.iter().try_fold(0i64, |sum, n| {
            sum.checked_add(n.total()).ok_or(Error::Overflow)
        })?;
        self.consumed
            .checked_add(self.held)
            .and_then(|n| n.checked_add(total))
            .ok_or(Error::Overflow)?;
        if self.available()?.is_some_and(|available| available < total) {
            Ok(Admission::Blocked(Block::Insufficient))
        } else {
            Ok(Admission::Ready { hold: total })
        }
    }
    /// Only for residents blocked by energy, whose next request can fit their
    /// capacity. Configuration/pending/unknown failures are not recovery turns.
    pub fn recovery_admission(
        &self,
        next_bounds: &[ReservationBound],
        guarded: bool,
    ) -> Result<Admission, Error> {
        let Some(smallest) = next_bounds.iter().min_by_key(|n| n.total()) else {
            return Ok(Admission::Blocked(Block::NoEligibleResident));
        };
        match self.admit(&[*smallest], guarded)? {
            Admission::Ready { .. } => Ok(Admission::Ready { hold: 0 }),
            blocked => Ok(blocked),
        }
    }
    pub fn settle(
        &self,
        reservation_bound: i64,
        own_hold: i64,
        accounted: i64,
        usage: NormalizedUsage,
    ) -> Result<SettlementPlan, Error> {
        if reservation_bound <= 0
            || own_hold < 0
            || own_hold > reservation_bound
            || own_hold > self.held
            || accounted < 0
            || accounted > self.consumed
        {
            return Err(Error::InvalidInput);
        }
        let Some(target) = usage.total()? else {
            return Ok(SettlementPlan::Unknown);
        };
        let settlement = crate::settlement(self.consumed, self.held, own_hold, accounted, target)?;
        Ok(SettlementPlan::Known {
            consumed: settlement.consumed,
            held: settlement.held,
            delta: settlement.delta,
            overrun: target > reservation_bound,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Stopped,
    Running,
    Paused,
    Dormant,
}
/// Intent projection only. A Running value is never a network/dispatch permit;
/// every real request still requires fresh budget, revision and safety claims.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldRun {
    state: RunState,
    run_intent: bool,
}
impl WorldRun {
    pub fn stopped() -> Self {
        Self {
            state: RunState::Stopped,
            run_intent: false,
        }
    }
    pub fn recovered() -> Self {
        Self {
            state: RunState::Paused,
            run_intent: false,
        }
    }
    pub fn state(&self) -> RunState {
        self.state
    }
    pub fn run_intent(&self) -> bool {
        self.run_intent
    }
    pub fn start(&mut self) -> Result<(), Error> {
        if self.state == RunState::Running {
            return Err(Error::Conflict);
        }
        self.run_intent = true;
        self.state = RunState::Running;
        Ok(())
    }
    pub fn dormant(&mut self) {
        if self.state == RunState::Running {
            self.state = RunState::Dormant;
        }
    }
    pub fn pause(&mut self) {
        self.run_intent = false;
        self.state = RunState::Paused;
    }
    pub fn stop(&mut self) {
        self.run_intent = false;
        self.state = RunState::Stopped;
    }
    pub fn budget_changed(&mut self, ready: bool, guarded: bool) -> bool {
        if self.state == RunState::Dormant && self.run_intent && ready && !guarded {
            self.state = RunState::Running;
            true
        } else {
            false
        }
    }
}
