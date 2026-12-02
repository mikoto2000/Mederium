use mederium_domain::budget::PeriodWindow;

#[test]
fn timezone_transition_keeps_one_grant_across_a_repeated_civil_period_label() {
    use mederium_domain::budget::timezone_transition_window;
    let old = PeriodWindow::new(0, 100).unwrap();
    let repeated = PeriodWindow::new(50, 150).unwrap();
    let minimum_next = PeriodWindow::new(150, 250).unwrap();
    assert_eq!(
        timezone_transition_window(old, minimum_next, repeated, 100, false).unwrap(),
        PeriodWindow::new(100, 250).unwrap()
    );
    let observed_later = PeriodWindow::new(350, 450).unwrap();
    assert!(timezone_transition_window(old, minimum_next, observed_later, 400, false).is_err());
    assert_eq!(
        timezone_transition_window(old, minimum_next, observed_later, 400, true).unwrap(),
        observed_later
    );
    assert!(timezone_transition_window(old, minimum_next, repeated, 99, false).is_err());
}
