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

#[derive(Debug, PartialEq, Eq)]
struct ChildResult {
    trial_id: &'static str,
    generation: u32,
    digest: &'static str,
}

const A1: ChildResult = ChildResult {
    trial_id: "a-1",
    generation: 2,
    digest: "fixture-a1",
};
const B1: ChildResult = ChildResult {
    trial_id: "b-1",
    generation: 3,
    digest: "fixture-b1",
};
const A2: ChildResult = ChildResult {
    trial_id: "a-2",
    generation: 1,
    digest: "fixture-a2",
};

#[test]
fn selects_a_for_resume_before_fresh_b() {
    let before_handoff: [ComparisonSlot<'_, ChildResult>; 2] = [
        ComparisonSlot::Stopped(Ok(checkpoint())),
        ComparisonSlot::Unstarted(Ok(())),
    ];
    let result = comparison_action(&before_handoff, window(), Some(NOW));
    assert!(result.handed_off.is_empty());
    assert!(matches!(
        result.next,
        Ok(ComparisonAction::ForTrial {
            slot: 0,
            action: TrialAction::Continue {
                boundary: BOUNDARY,
                ..
            }
        })
    ));

    let after_handoff = [
        ComparisonSlot::HandedOff(&A1),
        ComparisonSlot::Unstarted(Ok(())),
    ];
    let result = comparison_action(&after_handoff, window(), Some(NOW));
    assert_eq!(result.handed_off, [&A1]);
    assert_eq!(
        result.next,
        Ok(ComparisonAction::StartFresh {
            slot: 1,
            remaining_ms: NonZeroU64::new(100).unwrap()
        })
    );
}

#[test]
fn selects_b_and_passes_through_the_original_a_result_reference() {
    let a = A1;
    let slots = [
        ComparisonSlot::HandedOff(&a),
        ComparisonSlot::Stopped(Ok(checkpoint())),
    ];
    let result = comparison_action(&slots, window(), Some(NOW));
    assert!(std::ptr::eq(result.handed_off[0], &a));
    assert!(matches!(
        result.next,
        Ok(ComparisonAction::ForTrial {
            slot: 1,
            action: TrialAction::Continue { .. }
        })
    ));
}

#[test]
fn honors_the_frozen_two_repetition_order() {
    let mut slots = [
        ComparisonSlot::HandedOff(&A1),
        ComparisonSlot::HandedOff(&B1),
        ComparisonSlot::Stopped(Ok(checkpoint())),
        ComparisonSlot::Unstarted(Ok(())),
    ];
    let result = comparison_action(&slots, window(), Some(NOW));
    assert_eq!(result.handed_off, [&A1, &B1]);
    assert!(matches!(
        result.next,
        Ok(ComparisonAction::ForTrial { slot: 2, .. })
    ));
    slots[2] = ComparisonSlot::HandedOff(&A2);
    let result = comparison_action(&slots, window(), Some(NOW));
    assert_eq!(result.handed_off, [&A1, &B1, &A2]);
    assert!(matches!(
        result.next,
        Ok(ComparisonAction::StartFresh { slot: 3, .. })
    ));
}

#[test]
fn needs_existing_handoff_before_supplementing_a_missing_parent_reference() {
    let slots = [
        ComparisonSlot::ParentReferenceMissing(&A1),
        ComparisonSlot::Unstarted(Ok(())),
    ];
    let result = comparison_action(&slots, window(), Some(DEADLINE));
    assert!(result.handed_off.is_empty());
    assert_eq!(
        result.next,
        Ok(ComparisonAction::PublishParentReference {
            slot: 0,
            child: &A1
        })
    );

    let slots: [ComparisonSlot<'_, ChildResult>; 2] = [
        ComparisonSlot::Stopped(Err(ResumeBlocked::HandoffUnconfirmed)),
        ComparisonSlot::Unstarted(Ok(())),
    ];
    let result = comparison_action(&slots, window(), Some(NOW));
    assert!(result.handed_off.is_empty());
    assert_eq!(result.next, Err(ResumeBlocked::HandoffUnconfirmed));
}

#[test]
fn blocks_a_later_child_when_the_preceding_handoff_is_inconsistent() {
    let slots = [
        ComparisonSlot::Stopped(Ok(checkpoint())),
        ComparisonSlot::HandedOff(&B1),
    ];
    let result = comparison_action(&slots, window(), Some(NOW));
    assert!(result.handed_off.is_empty());
    assert_eq!(result.next, Err(ResumeBlocked::InconsistentEvidence));

    let slots = [
        ComparisonSlot::HandedOff(&A1),
        ComparisonSlot::HandedOff(&B1),
    ];
    let result = comparison_action(&slots, window(), None);
    assert_eq!(result.handed_off, [&A1, &B1]);
    assert_eq!(result.next, Ok(ComparisonAction::Complete));
}

#[test]
fn checks_both_deadlines_and_never_advances_past_expired_or_unfunded_candidates() {
    let mut trial = checkpoint();
    trial.window.deadline_utc_ms = DEADLINE + 50;
    let slots = [
        ComparisonSlot::HandedOff(&A1),
        ComparisonSlot::Stopped(Ok(trial)),
    ];
    let result = comparison_action(&slots, window(), Some(NOW));
    assert!(matches!(
        result.next,
        Ok(ComparisonAction::ForTrial { action: TrialAction::Continue { remaining_ms, .. }, .. })
        if remaining_ms.get() == 100
    ));
    assert_eq!(
        comparison_action(&slots, window(), Some(DEADLINE)).next,
        Err(ResumeBlocked::DeadlineReached)
    );
    let mut parent = window();
    parent.deadline_utc_ms = DEADLINE + 100;
    assert_eq!(
        comparison_action(&slots, parent, Some(DEADLINE + 50)).next,
        Err(ResumeBlocked::DeadlineReached)
    );

    let slots = [
        ComparisonSlot::HandedOff(&A1),
        ComparisonSlot::Unstarted(Err(ResumeBlocked::CapacityInsufficient)),
    ];
    assert_eq!(
        comparison_action(&slots, parent, Some(NOW)).next,
        Err(ResumeBlocked::CapacityInsufficient)
    );

    let slots = [
        ComparisonSlot::HandedOff(&A1),
        ComparisonSlot::Unstarted(Ok(())),
    ];
    parent.capacity_available = false;
    assert_eq!(
        comparison_action(&slots, parent, Some(NOW)).next,
        Err(ResumeBlocked::CapacityInsufficient)
    );
}

#[test]
fn allows_child_publication_at_goal_without_advancing_the_comparison() {
    let mut trial = checkpoint();
    trial.target = 2;
    let slots: [ComparisonSlot<'_, ChildResult>; 2] = [
        ComparisonSlot::Stopped(Ok(trial)),
        ComparisonSlot::Unstarted(Ok(())),
    ];
    let result = comparison_action(&slots, window(), Some(DEADLINE));
    assert_eq!(
        result.next,
        Ok(ComparisonAction::ForTrial {
            slot: 0,
            action: TrialAction::PublishResult(BOUNDARY)
        })
    );
}

#[test]
fn refuses_publication_when_a_native_turn_exists_after_the_goal() {
    let mut trial = checkpoint();
    trial.target = 1;
    trial.turns = &TURNS[..2];
    assert_eq!(
        trial_action(Ok(trial), Some(NOW)),
        Err(ResumeBlocked::InconsistentEvidence)
    );
}

#[test]
fn uses_an_already_reconciled_child_within_the_parent_deadline() {
    let child = TrialAction::Continue {
        boundary: BOUNDARY,
        preparation: Preparation::Ready,
        remaining_turns: 2,
        remaining_ms: NonZeroU64::new(200).unwrap(),
    };
    let slots = [
        ComparisonSlot::HandedOff(&A1),
        ComparisonSlot::Reconciled(child),
    ];
    let result = comparison_action(&slots, window(), Some(NOW));
    assert!(matches!(result.next, Ok(ComparisonAction::ForTrial {
        slot: 1, action: TrialAction::Continue { remaining_ms, .. },
    }) if remaining_ms.get() == DEADLINE - NOW));
}
