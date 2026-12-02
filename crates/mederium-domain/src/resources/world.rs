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
    /// A notification decision only; never grants, reserves or changes intent.
    pub fn alert_due(&self, enabled: bool, threshold: u8) -> Result<bool, Error> {
        if threshold > 100 {
            return Err(Error::InvalidInput);
        }
        if !enabled {
            return Ok(false);
        }
        Ok(match self.policy {
            Policy::Capped { capacity, .. } => {
                let available =
                    i128::from(capacity) - i128::from(self.consumed) - i128::from(self.held);
                available * 100 <= i128::from(capacity) * i128::from(threshold)
            }
            Policy::Unconfirmed | Policy::Uncapped => false,
        })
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
    Pausing,
    Paused,
    Stopping,
    Dormant,
    Error,
}
impl RunState {
    pub fn value(self) -> &'static str {
        match self {
            Self::Stopped => "Stopped",
            Self::Running => "Running",
            Self::Pausing => "Pausing",
            Self::Paused => "Paused",
            Self::Stopping => "Stopping",
            Self::Dormant => "Dormant",
            Self::Error => "Error",
        }
    }
}
/// The resource scheduler has one lifecycle and one run intent. Its state is
/// never a network permit: native source, budget, clock and dispatch claims
/// remain mandatory. Time is injected monotonic input; no runtime dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldRun {
    state: RunState,
    run_intent: bool,
    active: bool,
    manual_step: bool,
    interval: u64,
    last_observed: u64,
    last_start: u64,
    last_completion: Option<u64>,
    next_due: u64,
}
impl WorldRun {
    pub fn scheduler(interval: u64) -> Result<Self, Error> {
        if interval == 0 {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            state: RunState::Stopped,
            run_intent: false,
            active: false,
            manual_step: false,
            interval,
            last_observed: 0,
            last_start: 0,
            last_completion: None,
            next_due: 0,
        })
    }
    pub fn recovered_scheduler(interval: u64) -> Result<Self, Error> {
        let mut run = Self::scheduler(interval)?;
        run.state = RunState::Paused;
        Ok(run)
    }
    pub fn stopped() -> Self {
        Self::scheduler(180_000).expect("positive default interval")
    }
    pub fn recovered() -> Self {
        Self::recovered_scheduler(180_000).expect("positive default interval")
    }
    pub fn state(&self) -> RunState {
        self.state
    }
    pub fn run_intent(&self) -> bool {
        self.run_intent
    }
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn next_due(&self) -> u64 {
        self.next_due
    }
    pub fn last_observed_millis(&self) -> u64 {
        self.last_observed
    }
    pub fn may_dispatch(&self) -> bool {
        self.state == RunState::Running && (self.run_intent || self.manual_step)
    }
    fn observe(&mut self, now: u64) -> Result<(), Error> {
        if now < self.last_observed {
            self.sleep();
            return Err(Error::InvalidInput);
        }
        self.last_observed = now;
        Ok(())
    }
    pub fn set_interval(&mut self, interval: u64, now: u64) -> Result<(), Error> {
        if self.active {
            return Err(Error::Conflict);
        }
        if interval == 0 {
            return Err(Error::InvalidInput);
        }
        self.observe(now)?;
        if interval == self.interval {
            return Ok(());
        }
        if let Some(completed) = self.last_completion {
            let Some(due) = self.last_start.checked_add(interval) else {
                self.fail();
                return Err(Error::Overflow);
            };
            self.next_due = due.max(completed);
        }
        self.interval = interval;
        Ok(())
    }
    pub fn start(&mut self) -> Result<(), Error> {
        self.start_at(self.last_observed, true, false)
    }
    pub fn start_at(&mut self, now: u64, ready: bool, guarded: bool) -> Result<(), Error> {
        if guarded {
            return Err(Error::AccountingReviewRequired);
        }
        if !ready {
            return Err(Error::BudgetInsufficient);
        }
        if self.active
            || !matches!(
                self.state,
                RunState::Stopped | RunState::Paused | RunState::Dormant
            )
        {
            return Err(Error::Conflict);
        }
        self.observe(now)?;
        self.state = RunState::Running;
        self.run_intent = true;
        self.manual_step = false;
        self.next_due = now;
        self.last_completion = None;
        Ok(())
    }
    pub fn step_at(&mut self, now: u64, ready: bool, guarded: bool) -> Result<(), Error> {
        if guarded {
            return Err(Error::AccountingReviewRequired);
        }
        if !ready {
            return Err(Error::BudgetInsufficient);
        }
        if self.active || !matches!(self.state, RunState::Stopped | RunState::Paused) {
            return Err(Error::Conflict);
        }
        self.observe(now)?;
        self.state = RunState::Running;
        self.run_intent = false;
        self.manual_step = true;
        self.next_due = now;
        self.last_completion = None;
        Ok(())
    }
    pub fn begin(&mut self, now: u64) -> Result<bool, Error> {
        self.observe(now)?;
        if !self.may_dispatch() || self.active || now < self.next_due {
            return Ok(false);
        }
        self.active = true;
        self.last_start = now;
        Ok(true)
    }
    pub fn finish(&mut self, now: u64) -> Result<(), Error> {
        if !self.active {
            return Err(Error::Conflict);
        }
        self.active = false;
        self.observe(now)?;
        self.last_completion = Some(now);
        if self.manual_step {
            self.manual_step = false;
            self.run_intent = false;
            self.state = RunState::Paused;
            return Ok(());
        }
        match self.state {
            RunState::Running => {
                let Some(due) = self.last_start.checked_add(self.interval) else {
                    self.fail();
                    return Err(Error::Overflow);
                };
                self.next_due = due.max(now);
            }
            RunState::Pausing => self.state = RunState::Paused,
            RunState::Stopping => self.state = RunState::Stopped,
            _ => {}
        }
        Ok(())
    }
    pub fn dormant(&mut self) {
        if self.state == RunState::Running {
            self.state = RunState::Dormant;
        }
    }
    pub fn pause(&mut self) {
        self.run_intent = false;
        self.manual_step = false;
        if matches!(self.state, RunState::Stopping | RunState::Error) {
            return;
        }
        self.state = if self.active {
            RunState::Pausing
        } else {
            RunState::Paused
        };
    }
    pub fn stop(&mut self) {
        self.run_intent = false;
        self.manual_step = false;
        if self.state == RunState::Error {
            return;
        }
        self.state = if self.active {
            RunState::Stopping
        } else {
            RunState::Stopped
        };
    }
    pub fn sleep(&mut self) {
        self.run_intent = false;
        self.manual_step = false;
        if self.state != RunState::Error {
            self.state = RunState::Paused;
        }
    }
    pub fn fail(&mut self) {
        self.run_intent = false;
        self.manual_step = false;
        self.state = RunState::Error;
    }
    pub fn budget_changed(&mut self, ready: bool, guarded: bool) -> bool {
        if !self.active && self.state == RunState::Dormant && self.run_intent && ready && !guarded {
            self.state = RunState::Running;
            self.next_due = self.last_observed;
            true
        } else {
            false
        }
    }
    pub fn reconsider(
        &mut self,
        now: u64,
        members: usize,
        ready: bool,
        guarded: bool,
    ) -> Result<bool, Error> {
        if self.active {
            return Err(Error::Conflict);
        }
        self.observe(now)?;
        if self.state == RunState::Error {
            return Ok(false);
        }
        if members == 0 {
            self.stop();
            return Ok(false);
        }
        if self.state == RunState::Dormant {
            return Ok(self.budget_changed(ready, guarded));
        }
        if self.run_intent && self.state == RunState::Running {
            if guarded {
                self.pause();
            } else if !ready {
                self.dormant();
            }
        }
        Ok(false)
    }
}
