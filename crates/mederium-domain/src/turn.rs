//! Turn timing and selection. All time and random draws arrive as input.
use crate::Error;
use std::collections::BTreeSet;

pub fn validated_utterance(text: &str) -> Result<&str, Error> {
    let text = text.trim();
    if text.is_empty() || text.len() > 16384 || text.chars().count() > 4000 {
        return Err(Error::InvalidInput);
    }
    Ok(text)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    Stopped,
    Running,
    Pausing,
    Paused,
    Stopping,
    BudgetWaiting,
    Error,
}

#[derive(Clone, Debug)]
pub struct Scheduler {
    lifecycle: Lifecycle,
    run_intent: bool,
    active: bool,
    interval: u64,
    last_observed: u64,
    last_start: u64,
    last_completion: Option<u64>,
    next_due: u64,
}
impl Scheduler {
    pub fn new(interval: u64) -> Result<Self, Error> {
        if interval == 0 {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            lifecycle: Lifecycle::Stopped,
            run_intent: false,
            active: false,
            interval,
            last_observed: 0,
            last_start: 0,
            last_completion: None,
            next_due: 0,
        })
    }
    pub fn recovered(interval: u64) -> Result<Self, Error> {
        let mut s = Self::new(interval)?;
        s.lifecycle = Lifecycle::Paused;
        Ok(s)
    }
    pub fn lifecycle(&self) -> Lifecycle {
        self.lifecycle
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
    pub fn may_dispatch(&self) -> bool {
        self.lifecycle == Lifecycle::Running && self.run_intent
    }
    fn observe(&mut self, now: u64) -> Result<(), Error> {
        if now < self.last_observed {
            self.sleep();
            return Err(Error::InvalidInput);
        }
        self.last_observed = now;
        Ok(())
    }
    pub fn start(&mut self, now: u64, ready: bool, guarded: bool) -> Result<(), Error> {
        if guarded {
            return Err(Error::AccountingReviewRequired);
        }
        if !ready {
            return Err(Error::BudgetInsufficient);
        }
        if self.active || !matches!(self.lifecycle, Lifecycle::Stopped | Lifecycle::Paused) {
            return Err(Error::Conflict);
        }
        self.observe(now)?;
        self.lifecycle = Lifecycle::Running;
        self.run_intent = true;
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
        self.observe(now)?;
        self.active = false;
        self.last_completion = Some(now);
        match self.lifecycle {
            Lifecycle::Running => {
                let Some(due) = self.last_start.checked_add(self.interval) else {
                    self.fail();
                    return Err(Error::Overflow);
                };
                self.next_due = due.max(now);
            }
            Lifecycle::Pausing => self.lifecycle = Lifecycle::Paused,
            Lifecycle::Stopping => self.lifecycle = Lifecycle::Stopped,
            _ => {}
        }
        Ok(())
    }
    pub fn pause(&mut self) {
        self.run_intent = false;
        if matches!(self.lifecycle, Lifecycle::Stopping | Lifecycle::Error) {
            return;
        }
        self.lifecycle = if self.active {
            Lifecycle::Pausing
        } else {
            Lifecycle::Paused
        };
    }
    pub fn stop(&mut self) {
        self.run_intent = false;
        if self.lifecycle == Lifecycle::Error {
            return;
        }
        self.lifecycle = if self.active {
            Lifecycle::Stopping
        } else {
            Lifecycle::Stopped
        };
    }
    pub fn sleep(&mut self) {
        self.run_intent = false;
        if self.lifecycle != Lifecycle::Error {
            self.lifecycle = Lifecycle::Paused;
        }
    }
    pub fn fail(&mut self) {
        self.run_intent = false;
        self.lifecycle = Lifecycle::Error;
    }
    pub fn reconsider(
        &mut self,
        now: u64,
        members: usize,
        ready: bool,
        guarded: bool,
    ) -> Result<(), Error> {
        self.observe(now)?;
        if self.active {
            return Err(Error::Conflict);
        }
        if self.lifecycle == Lifecycle::Error {
            return Ok(());
        }
        if members == 0 {
            self.stop();
            return Ok(());
        }
        if self.run_intent {
            if ready && !guarded {
                if self.lifecycle == Lifecycle::BudgetWaiting {
                    self.next_due = now;
                }
                self.lifecycle = Lifecycle::Running;
            } else {
                self.lifecycle = Lifecycle::BudgetWaiting;
            }
        }
        Ok(())
    }
}

pub fn participation(energy: u8, draw: u8) -> Result<bool, Error> {
    if energy > 100 || draw >= 100 {
        return Err(Error::InvalidInput);
    }
    Ok(draw < energy)
}
#[derive(Clone, Debug)]
pub struct Candidate {
    pub agent_id: String,
    pub wants: bool,
    pub desire: u8,
    /// The energy after decision settlement, not before that request.
    pub energy: u8,
    pub can_reserve: bool,
}
pub fn candidate_weight(c: &Candidate) -> Result<u64, Error> {
    if c.desire > 100 || c.energy > 100 || c.agent_id.is_empty() {
        return Err(Error::InvalidInput);
    }
    Ok(if c.wants && c.can_reserve {
        u64::from(c.desire) * u64::from(c.energy)
    } else {
        0
    })
}
pub fn total_weight(candidates: &[Candidate]) -> Result<u64, Error> {
    let mut ids = BTreeSet::new();
    candidates.iter().try_fold(0_u64, |sum, c| {
        if !ids.insert(&c.agent_id) {
            return Err(Error::InvalidInput);
        }
        sum.checked_add(candidate_weight(c)?).ok_or(Error::Overflow)
    })
}
pub fn arbitrate(candidates: &[Candidate], mut draw: u64) -> Result<Option<String>, Error> {
    let total = total_weight(candidates)?;
    if total == 0 {
        return if draw == 0 {
            Ok(None)
        } else {
            Err(Error::InvalidInput)
        };
    }
    if draw >= total {
        return Err(Error::InvalidInput);
    }
    let mut ordered: Vec<_> = candidates.iter().collect();
    ordered.sort_by(|a, b| a.agent_id.cmp(&b.agent_id));
    for c in ordered {
        let weight = candidate_weight(c)?;
        if draw < weight {
            return Ok(Some(c.agent_id.clone()));
        }
        draw -= weight;
    }
    Err(Error::InvalidInput)
}
