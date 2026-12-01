use mederium_domain::{
    resources::world::{RunState, WorldRun},
    Error,
};
#[test]
fn one_scheduler_times_turns_without_overlap_catch_up_or_same_value_rearming() {
    let mut run = WorldRun::scheduler(100).unwrap();
    run.start_at(10, true, false).unwrap();
    assert!(run.begin(10).unwrap());
    assert!(!run.begin(11).unwrap());
    run.finish(220).unwrap();
    assert_eq!(run.next_due(), 220);
    assert!(run.begin(220).unwrap());
    run.finish(230).unwrap();
    assert!(!run.begin(319).unwrap());
    assert!(run.begin(320).unwrap());
    run.finish(330).unwrap();
    run.set_interval(100, 350).unwrap();
    assert_eq!(run.next_due(), 420);
    run.set_interval(50, 360).unwrap();
    assert_eq!(run.next_due(), 370);
    assert!(!run.begin(369).unwrap());
    assert!(run.begin(370).unwrap());
}
#[test]
fn dormant_wakes_only_prior_intent_with_ready_budget_and_clear_guards() {
    let mut run = WorldRun::scheduler(100).unwrap();
    run.start_at(0, true, false).unwrap();
    run.dormant();
    assert_eq!(run.state(), RunState::Dormant);
    assert!(run.run_intent());
    assert!(!run.may_dispatch());
    assert!(!run.reconsider(500, 2, true, true).unwrap());
    assert!(!run.reconsider(501, 2, false, false).unwrap());
    assert!(run.reconsider(502, 2, true, false).unwrap());
    assert!(run.begin(502).unwrap());
    run.pause();
    assert_eq!(run.state(), RunState::Pausing);
    run.finish(503).unwrap();
    assert_eq!(run.state(), RunState::Paused);
    assert!(!run.run_intent());
    assert!(!run.reconsider(999, 2, true, false).unwrap());
    run.start_at(1000, true, false).unwrap();
    assert!(run.begin(1000).unwrap());
    run.stop();
    run.pause();
    assert_eq!(run.state(), RunState::Stopping);
    run.finish(1001).unwrap();
    assert_eq!(run.state(), RunState::Stopped);
}
#[test]
fn manual_step_and_restart_never_create_an_automatic_run_intent() {
    let mut run = WorldRun::recovered_scheduler(100).unwrap();
    assert_eq!(run.state(), RunState::Paused);
    assert!(!run.begin(0).unwrap());
    run.step_at(1, true, false).unwrap();
    assert!(!run.run_intent());
    assert!(run.begin(1).unwrap());
    run.dormant();
    run.finish(2).unwrap();
    assert_eq!(run.state(), RunState::Paused);
    assert!(!run.budget_changed(true, false));
    assert!(!run.begin(1000).unwrap());
    assert_eq!(
        run.start_at(1001, true, true),
        Err(Error::AccountingReviewRequired)
    );
    assert!(!run.run_intent());
    assert_eq!(
        run.start_at(1002, false, false),
        Err(Error::BudgetInsufficient)
    );
    assert_eq!(run.state(), RunState::Paused);
    run.start_at(1003, true, false).unwrap();
    run.reconsider(1004, 0, true, false).unwrap();
    assert_eq!(run.state(), RunState::Stopped);
    assert!(!run.run_intent());
}
#[test]
fn reversed_time_and_deadline_overflow_finish_closed_without_wedging_active() {
    let mut run = WorldRun::scheduler(100).unwrap();
    run.start_at(10, true, false).unwrap();
    run.begin(10).unwrap();
    assert_eq!(run.set_interval(50, 11), Err(Error::Conflict));
    assert_eq!(run.finish(9), Err(Error::InvalidInput));
    assert!(!run.active());
    assert_eq!(run.state(), RunState::Paused);
    assert!(!run.run_intent());
    let mut run = WorldRun::scheduler(10).unwrap();
    run.start_at(u64::MAX - 1, true, false).unwrap();
    run.begin(u64::MAX - 1).unwrap();
    assert_eq!(run.finish(u64::MAX), Err(Error::Overflow));
    assert_eq!(run.state(), RunState::Error);
    assert!(!run.active());
    assert!(!run.may_dispatch());
}
