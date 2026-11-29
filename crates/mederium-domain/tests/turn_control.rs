use mederium_domain::{
    turn::{arbitrate, participation, Candidate, Lifecycle, Scheduler},
    Error,
};

#[test]
fn unchanged_interval_does_not_overwrite_a_budget_resume_deadline() {
    let mut scheduler = Scheduler::new(180_000).unwrap();
    scheduler.start(0, true, false).unwrap();
    assert!(scheduler.begin(0).unwrap());
    scheduler.finish(10).unwrap();
    scheduler.reconsider(10, 1, false, false).unwrap();
    scheduler.reconsider(20, 1, true, false).unwrap();
    assert_eq!(scheduler.next_due(), 20);
    scheduler.set_interval(180_000, 20).unwrap();
    assert!(scheduler.begin(20).unwrap());
}

#[test]
fn long_turns_never_overlap_or_create_catchup_turns() {
    let mut s = Scheduler::new(180_000).unwrap();
    s.start(0, true, false).unwrap();
    assert!(s.begin(0).unwrap());
    assert!(!s.begin(180_000).unwrap());
    assert!(!s.begin(540_000).unwrap());
    s.finish(600_000).unwrap();
    assert_eq!(s.next_due(), 600_000);
    assert!(s.begin(600_000).unwrap());
    assert!(!s.begin(600_000).unwrap());
    s.finish(601_000).unwrap();
    assert_eq!(s.next_due(), 780_000);
    assert!(!s.begin(779_999).unwrap());
    assert!(s.begin(780_000).unwrap());
}

#[test]
fn silence_does_not_change_running_and_pause_never_resumes_on_edit() {
    let mut s = Scheduler::new(180_000).unwrap();
    s.start(0, true, false).unwrap();
    assert!(s.begin(0).unwrap());
    s.finish(10).unwrap(); // A silent turn is a completed turn too.
    assert_eq!(s.lifecycle(), Lifecycle::Running);
    s.pause();
    s.reconsider(200_000, 3, true, false).unwrap();
    assert_eq!(s.lifecycle(), Lifecycle::Paused);
    assert!(!s.run_intent());
    assert!(!s.begin(200_000).unwrap());
    s.start(200_000, true, false).unwrap();
    assert!(s.begin(200_000).unwrap());
}

#[test]
fn controls_during_inference_block_new_work_and_stop_wins() {
    let mut s = Scheduler::new(180_000).unwrap();
    s.start(0, true, false).unwrap();
    s.begin(0).unwrap();
    s.pause();
    assert_eq!(s.lifecycle(), Lifecycle::Pausing);
    assert!(!s.may_dispatch());
    assert_eq!(s.start(1, true, false), Err(Error::Conflict));
    s.stop();
    s.pause();
    assert_eq!(s.lifecycle(), Lifecycle::Stopping);
    s.finish(300_000).unwrap();
    assert_eq!(s.lifecycle(), Lifecycle::Stopped);
    assert!(!s.run_intent());
}

#[test]
fn budget_waiting_rechecks_intent_guard_and_members_without_fabricating_turns() {
    let mut s = Scheduler::new(180_000).unwrap();
    s.start(0, true, false).unwrap();
    s.reconsider(0, 3, false, false).unwrap();
    assert_eq!(s.lifecycle(), Lifecycle::BudgetWaiting);
    assert!(s.run_intent());
    assert!(!s.begin(0).unwrap());
    s.reconsider(10, 3, true, true).unwrap();
    assert_eq!(s.lifecycle(), Lifecycle::BudgetWaiting);
    s.reconsider(20, 3, true, false).unwrap();
    assert_eq!(s.lifecycle(), Lifecycle::Running);
    assert!(s.begin(20).unwrap());
    s.finish(21).unwrap();
    s.reconsider(22, 0, false, false).unwrap();
    assert_eq!(s.lifecycle(), Lifecycle::Stopped);
    assert!(!s.run_intent());
}

#[test]
fn sleep_and_recovery_require_a_fresh_explicit_start() {
    let mut s = Scheduler::new(180_000).unwrap();
    s.start(0, true, false).unwrap();
    s.begin(0).unwrap();
    s.sleep();
    assert_eq!(s.lifecycle(), Lifecycle::Paused);
    assert!(!s.may_dispatch());
    assert_eq!(s.start(1, true, false), Err(Error::Conflict));
    s.finish(600_000).unwrap();
    s.reconsider(700_000, 3, true, false).unwrap();
    assert!(!s.begin(700_000).unwrap());
    let restored = Scheduler::recovered(180_000).unwrap();
    assert_eq!(restored.lifecycle(), Lifecycle::Paused);
    assert!(!restored.run_intent());
    assert!(!restored.active());
}

#[test]
fn invalid_clocks_and_interval_overflow_fail_closed() {
    assert!(Scheduler::new(0).is_err());
    let mut s = Scheduler::new(180_000).unwrap();
    assert_eq!(s.start(0, true, true), Err(Error::AccountingReviewRequired));
    assert!(!s.run_intent());
    s.start(100, true, false).unwrap();
    assert_eq!(s.begin(99), Err(Error::InvalidInput));
    assert_eq!(s.lifecycle(), Lifecycle::Paused);
    s.start(u64::MAX - 1, true, false).unwrap();
    s.begin(u64::MAX - 1).unwrap();
    assert_eq!(s.finish(u64::MAX), Err(Error::Overflow));
    assert!(!s.may_dispatch());
}

#[test]
fn interval_edits_use_last_start_and_completion_without_restarting_a_paused_world() {
    let mut s = Scheduler::new(180_000).unwrap();
    s.start(0, true, false).unwrap();
    s.begin(0).unwrap();
    assert_eq!(s.set_interval(60_000, 10), Err(Error::Conflict));
    s.finish(100_000).unwrap();
    s.set_interval(60_000, 100_000).unwrap();
    assert_eq!(s.next_due(), 100_000);
    s.set_interval(240_000, 100_000).unwrap();
    assert_eq!(s.next_due(), 240_000);
    s.pause();
    s.set_interval(1, 100_001).unwrap();
    assert!(!s.begin(100_001).unwrap());
    assert_eq!(s.lifecycle(), Lifecycle::Paused);
}

#[test]
fn explicit_resume_does_not_restore_the_previous_runs_wait_deadline() {
    let mut s = Scheduler::new(180_000).unwrap();
    s.start(0, true, false).unwrap();
    s.begin(0).unwrap();
    s.finish(100).unwrap();
    s.pause();
    s.start(200, true, false).unwrap();
    s.set_interval(180_000, 200).unwrap();
    assert_eq!(s.next_due(), 200);
    assert!(s.begin(200).unwrap());
}

fn candidate(id: &str, desire: u8, energy: u8) -> Candidate {
    Candidate {
        agent_id: id.into(),
        wants: true,
        desire,
        energy,
        can_reserve: true,
    }
}

#[test]
fn lottery_uses_post_decision_energy_without_rounding_away_small_weights() {
    assert_eq!(participation(0, 0), Ok(false));
    assert_eq!(participation(100, 99), Ok(true));
    assert_eq!(participation(50, 49), Ok(true));
    assert_eq!(participation(50, 50), Ok(false));
    assert_eq!(participation(101, 0), Err(Error::InvalidInput));
    let candidates = [candidate("b", 100, 1), candidate("a", 1, 1)];
    assert_eq!(arbitrate(&candidates, 0).unwrap(), Some("a".into()));
    assert_eq!(arbitrate(&candidates, 1).unwrap(), Some("b".into()));
    assert_eq!(arbitrate(&candidates, 100).unwrap(), Some("b".into()));
    assert_eq!(arbitrate(&candidates, 101), Err(Error::InvalidInput));
    // Arrival order and last speaker do not participate in the lottery.
    let reverse = [candidates[1].clone(), candidates[0].clone()];
    assert_eq!(arbitrate(&reverse, 1), arbitrate(&candidates, 1));
}

#[test]
fn ineligible_candidates_cannot_speak_and_zero_weight_is_silence() {
    let mut no = candidate("no", 100, 100);
    no.wants = false;
    let mut poor = candidate("poor", 100, 100);
    poor.can_reserve = false;
    assert_eq!(
        arbitrate(&[no, poor, candidate("zero", 0, 100)], 0),
        Ok(None)
    );
    assert!(arbitrate(&[candidate("a", 1, 1), candidate("a", 2, 2)], 0).is_err());
}
