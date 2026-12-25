use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ResumeBlocked {
    AlreadyComplete,
    InconsistentEvidence,
    ConditionsChanged,
    TerminalUnconfirmed,
    UsageUnreported,
    SettlementPending,
    MemoryRecoveryPending,
    HandoffUnconfirmed,
    ClockUntrusted,
    DeadlineReached,
    CapacityInsufficient,
}

#[derive(Clone, Copy)]
pub(super) struct GenerationWindow {
    pub deadline_utc_ms: u64,
    // The shared admission check includes the relevant trial, purpose and token limits.
    pub capacity_available: bool,
}

// Every row comes from the reconciled Native boundary. Non-normal rows account
// for gaps in normal-turn numbering without advancing progress.
#[derive(Clone, Copy)]
pub(super) struct NativeTurn<'a> {
    pub number: u64,
    pub outcome: TurnOutcome<'a>,
}

#[derive(Clone, Copy)]
pub(super) enum TurnOutcome<'a> {
    Normal { turn_id: &'a str },
    NonNormal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NormalBoundary<'a> {
    pub count: u32,
    pub last_turn_id: Option<&'a str>,
    pub last_native_number: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Preparation<'a> {
    Ready,
    // The ordered preparation records prove this step has never started.
    NextUnstarted { step_key: &'a str },
}

#[derive(Clone, Copy)]
pub(super) struct TrialCheckpoint<'a> {
    pub target: u32,
    pub turns: &'a [NativeTurn<'a>],
    pub preparation: Preparation<'a>,
    pub window: GenerationWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TrialAction<'a> {
    Continue {
        boundary: NormalBoundary<'a>,
        preparation: Preparation<'a>,
        remaining_turns: u32,
        remaining_ms: NonZeroU64,
    },
    PublishResult(NormalBoundary<'a>),
}

pub(super) fn trial_action<'a>(
    checkpoint: Result<TrialCheckpoint<'a>, ResumeBlocked>,
    trusted_now_utc_ms: Option<u64>,
) -> Result<TrialAction<'a>, ResumeBlocked> {
    let trial = checkpoint?;
    if trial.target == 0 || (trial.preparation != Preparation::Ready && !trial.turns.is_empty()) {
        return Err(ResumeBlocked::InconsistentEvidence);
    }
    let mut boundary = NormalBoundary {
        count: 0,
        last_turn_id: None,
        last_native_number: None,
    };
    for (index, turn) in trial.turns.iter().enumerate() {
        if turn.number != index as u64 + 1 || boundary.count == trial.target {
            return Err(ResumeBlocked::InconsistentEvidence);
        }
        if let TurnOutcome::Normal { turn_id } = turn.outcome {
            boundary = NormalBoundary {
                count: boundary.count + 1,
                last_turn_id: Some(turn_id),
                last_native_number: Some(turn.number),
            };
        }
    }
    let remaining_turns = trial.target - boundary.count;
    if remaining_turns == 0 {
        return Ok(TrialAction::PublishResult(boundary));
    }
    Ok(TrialAction::Continue {
        boundary,
        preparation: trial.preparation,
        remaining_turns,
        remaining_ms: trial.window.remaining(trusted_now_utc_ms)?,
    })
}

impl GenerationWindow {
    fn remaining(self, trusted_now_utc_ms: Option<u64>) -> Result<NonZeroU64, ResumeBlocked> {
        let now = trusted_now_utc_ms.ok_or(ResumeBlocked::ClockUntrusted)?;
        let remaining = self
            .deadline_utc_ms
            .checked_sub(now)
            .and_then(NonZeroU64::new)
            .ok_or(ResumeBlocked::DeadlineReached)?;
        if !self.capacity_available {
            return Err(ResumeBlocked::CapacityInsufficient);
        }
        Ok(remaining)
    }
}

#[cfg(test)]
#[path = "../../tests/support/selected_evaluation_resume.rs"]
mod tests;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ComparisonAction<'a, T> {
    Complete,
    StartFresh {
        slot: usize,
        remaining_ms: NonZeroU64,
    },
    ForTrial {
        slot: usize,
        action: TrialAction<'a>,
    },
    PublishParentReference {
        slot: usize,
        child: &'a T,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ComparisonDecision<'a, T> {
    pub handed_off: Vec<&'a T>,
    pub next: Result<ComparisonAction<'a, T>, ResumeBlocked>,
}

pub(super) enum ComparisonSlot<'a, T> {
    // The shared read has checked the child identity, the parent's reference,
    // and the durable, timely handoff.
    HandedOff(&'a T),
    // The same timely handoff evidence exists in the child, but the parent
    // has not published the corresponding reference yet.
    ParentReferenceMissing(&'a T),
    #[cfg(test)]
    Stopped(Result<TrialCheckpoint<'a>, ResumeBlocked>),
    Reconciled(TrialAction<'a>),
    // The shared read established that no child intent exists. The result
    // carries the checks for an initial start, including this slot's capacity.
    Unstarted(Result<(), ResumeBlocked>),
}

// Slots come from the frozen plan in plan order, matched to their trial IDs.
pub(super) fn comparison_action<'a, T>(
    slots: &[ComparisonSlot<'a, T>],
    window: GenerationWindow,
    trusted_now_utc_ms: Option<u64>,
) -> ComparisonDecision<'a, T> {
    let mut handed_off = Vec::new();
    for (slot, state) in slots.iter().enumerate() {
        if let ComparisonSlot::HandedOff(child) = state {
            handed_off.push(*child);
            continue;
        }
        // A later child can have no intent while this slot lacks a verified
        // parent reference. Keep the verified prefix available on failure.
        let later_child_started = slots[slot + 1..]
            .iter()
            .any(|state| !matches!(state, ComparisonSlot::Unstarted(_)));
        let next = if later_child_started {
            Err(ResumeBlocked::InconsistentEvidence)
        } else {
            next_comparison_action(slot, state, window, trusted_now_utc_ms)
        };
        return ComparisonDecision { handed_off, next };
    }
    let next = if slots.is_empty() {
        Err(ResumeBlocked::InconsistentEvidence)
    } else {
        Ok(ComparisonAction::Complete)
    };
    ComparisonDecision { handed_off, next }
}

fn next_comparison_action<'a, T>(
    slot: usize,
    state: &ComparisonSlot<'a, T>,
    window: GenerationWindow,
    trusted_now_utc_ms: Option<u64>,
) -> Result<ComparisonAction<'a, T>, ResumeBlocked> {
    match *state {
        ComparisonSlot::ParentReferenceMissing(child) => {
            Ok(ComparisonAction::PublishParentReference { slot, child })
        }
        ComparisonSlot::Unstarted(readiness) => {
            readiness?;
            let remaining_ms = window.remaining(trusted_now_utc_ms)?;
            Ok(ComparisonAction::StartFresh { slot, remaining_ms })
        }
        #[cfg(test)]
        ComparisonSlot::Stopped(checkpoint) => {
            let mut trial = checkpoint?;
            trial.window.deadline_utc_ms = trial.window.deadline_utc_ms.min(window.deadline_utc_ms);
            trial.window.capacity_available &= window.capacity_available;
            let action = trial_action(Ok(trial), trusted_now_utc_ms)?;
            Ok(ComparisonAction::ForTrial { slot, action })
        }
        ComparisonSlot::Reconciled(mut action) => {
            if let TrialAction::Continue { remaining_ms, .. } = &mut action {
                *remaining_ms = (*remaining_ms).min(window.remaining(trusted_now_utc_ms)?);
            }
            Ok(ComparisonAction::ForTrial { slot, action })
        }
        ComparisonSlot::HandedOff(_) => Err(ResumeBlocked::InconsistentEvidence),
    }
}
