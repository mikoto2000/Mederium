use mederium_domain::Error;
use mederium_engine::{random::uniform_below, RandomSource};
use std::collections::VecDeque;
struct Fixed(VecDeque<Result<u64, Error>>);
impl RandomSource for Fixed {
    fn next_u64(&mut self) -> Result<u64, Error> {
        self.0.pop_front().unwrap_or(Ok(0))
    }
}
#[test]
fn bounded_sampling_rejects_the_biased_tail_and_propagates_os_failure() {
    let mut r = Fixed([Ok(0), Ok(1), Ok(99), Ok(u64::MAX), Err(Error::Storage)].into());
    assert_eq!(uniform_below(&mut r, 100), Ok(99)); // Reject 0..15.
    assert_eq!(uniform_below(&mut r, 100), Ok(15));
    assert_eq!(uniform_below(&mut r, 100), Err(Error::Storage));
    assert_eq!(uniform_below(&mut r, 0), Err(Error::InvalidInput));
    assert_eq!(
        uniform_below(&mut Fixed(VecDeque::new()), 100),
        Err(Error::InvalidInput)
    );
    assert_eq!(uniform_below(&mut Fixed([Ok(0)].into()), 1), Ok(0));
}
