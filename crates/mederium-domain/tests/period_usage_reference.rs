use mederium_domain::{resources::usage::period_reference, Error};

#[test]
fn period_reference_preserves_the_adjustment_as_covered_usage_settles() {
    assert_eq!(period_reference(1_000, 1_000, 800), Ok(800));
    assert_eq!(period_reference(1_040, 1_040, 800), Ok(800));
    assert_eq!(period_reference(1_070, 1_040, 800), Ok(830));
    assert_eq!(period_reference(1_000, 1_000, 1_200), Ok(1_200));
}

#[test]
fn period_reference_checks_exact_integer_boundaries() {
    assert_eq!(period_reference(i64::MAX, i64::MAX, 1), Ok(1));
    assert_eq!(period_reference(i64::MAX, 0, 1), Err(Error::Overflow));
    assert_eq!(period_reference(1, 2, 0), Err(Error::InvalidInput));
    assert_eq!(period_reference(1, 0, -1), Err(Error::InvalidInput));
}
