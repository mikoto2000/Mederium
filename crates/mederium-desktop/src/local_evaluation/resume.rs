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
        if turn.number != index as u64 + 1 {
            return Err(ResumeBlocked::InconsistentEvidence);
        }
        if let TurnOutcome::Normal { turn_id } = turn.outcome {
            if boundary.count == trial.target {
                return Err(ResumeBlocked::InconsistentEvidence);
            }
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
