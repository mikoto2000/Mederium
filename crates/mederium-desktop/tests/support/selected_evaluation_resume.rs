use super::*;

const NOW: u64 = 1_000;
const DEADLINE: u64 = 1_100;
const TURNS: [NativeTurn<'static>; 3] = [
    NativeTurn {
        number: 1,
        outcome: TurnOutcome::Normal { turn_id: "turn-1" },
    },
    NativeTurn {
        number: 2,
        outcome: TurnOutcome::NonNormal,
    },
    NativeTurn {
        number: 3,
        outcome: TurnOutcome::Normal { turn_id: "turn-3" },
    },
];
const BOUNDARY: NormalBoundary<'static> = NormalBoundary {
    count: 2,
    last_turn_id: Some("turn-3"),
    last_native_number: Some(3),
};

fn window() -> GenerationWindow {
    GenerationWindow {
        deadline_utc_ms: DEADLINE,
        capacity_available: true,
    }
}

fn checkpoint() -> TrialCheckpoint<'static> {
    TrialCheckpoint {
        target: 4,
        turns: &TURNS,
        preparation: Preparation::Ready,
        window: window(),
    }
}

#[test]
fn continues_from_normal_boundary_across_interrupted_native_turn() {
    assert_eq!(
        trial_action(Ok(checkpoint()), Some(NOW)),
        Ok(TrialAction::Continue {
            boundary: BOUNDARY,
            preparation: Preparation::Ready,
            remaining_turns: 2,
            remaining_ms: NonZeroU64::new(100).unwrap(),
        })
    );
}

#[test]
fn publishes_existing_goal_without_opening_a_generation_window() {
    let mut trial = checkpoint();
    trial.target = 2;
    trial.window.capacity_available = false;
    for now in [None, Some(DEADLINE), Some(DEADLINE + 1)] {
        assert_eq!(
            trial_action(Ok(trial), now),
            Ok(TrialAction::PublishResult(BOUNDARY))
        );
    }
}

#[test]
fn accepts_only_a_positive_remaining_interval_from_a_trusted_clock() {
    let result = trial_action(Ok(checkpoint()), Some(DEADLINE - 1));
    assert!(
        matches!(result, Ok(TrialAction::Continue { remaining_ms, .. }) if remaining_ms.get() == 1)
    );
    for now in [DEADLINE, DEADLINE + 1] {
        assert_eq!(
            trial_action(Ok(checkpoint()), Some(now)),
            Err(ResumeBlocked::DeadlineReached)
        );
    }
    assert_eq!(
        trial_action(Ok(checkpoint()), None),
        Err(ResumeBlocked::ClockUntrusted)
    );
}

#[test]
fn consumes_only_the_supplied_available_capacity() {
    let mut trial = checkpoint();
    trial.window.capacity_available = false;
    assert_eq!(
        trial_action(Ok(trial), Some(NOW)),
        Err(ResumeBlocked::CapacityInsufficient)
    );
}

#[test]
fn uses_verified_first_unstarted_preparation_step() {
    let mut trial = checkpoint();
    trial.turns = &[];
    trial.preparation = Preparation::NextUnstarted {
        step_key: "resident-2:memory-trait",
    };
    let result = trial_action(Ok(trial), Some(NOW));
    assert!(matches!(
        result,
        Ok(TrialAction::Continue {
            boundary: NormalBoundary {
                count: 0,
                last_turn_id: None,
                last_native_number: None
            },
            preparation: Preparation::NextUnstarted {
                step_key: "resident-2:memory-trait"
            },
            remaining_turns: 4,
            ..
        })
    ));
}

#[test]
fn preserves_each_failed_reconciliation_reason_even_at_goal() {
    for reason in [
        ResumeBlocked::AlreadyComplete,
        ResumeBlocked::ConditionsChanged,
        ResumeBlocked::InconsistentEvidence,
        ResumeBlocked::TerminalUnconfirmed,
        ResumeBlocked::UsageUnreported,
        ResumeBlocked::SettlementPending,
        ResumeBlocked::MemoryRecoveryPending,
        ResumeBlocked::HandoffUnconfirmed,
    ] {
        assert_eq!(trial_action(Err(reason), Some(NOW)), Err(reason));
    }
}

#[test]
fn rejects_missing_native_rows_progress_above_goal_or_preparation_after_normal_turn() {
    let mut trial = checkpoint();
    trial.turns = &TURNS[1..];
    assert_eq!(
        trial_action(Ok(trial), Some(NOW)),
        Err(ResumeBlocked::InconsistentEvidence)
    );
    trial = checkpoint();
    trial.target = 1;
    assert_eq!(
        trial_action(Ok(trial), Some(NOW)),
        Err(ResumeBlocked::InconsistentEvidence)
    );
    trial = checkpoint();
    trial.preparation = Preparation::NextUnstarted {
        step_key: "late-join",
    };
    assert_eq!(
        trial_action(Ok(trial), Some(NOW)),
        Err(ResumeBlocked::InconsistentEvidence)
    );
}
