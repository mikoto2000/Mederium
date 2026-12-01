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

#[test]
fn exact_ratio_lottery_can_draw_u128_without_modulo_bias_or_truncation() {
    use mederium_engine::random::uniform_below_u128;
    let bound = (1u128 << 127) + 1;
    let mut source = Fixed([Ok(0), Ok(0), Ok(1u64 << 63), Ok(0), Ok(99)].into());
    assert_eq!(uniform_below_u128(&mut source, bound), Ok(1u128 << 127));
    assert_eq!(source.next_u64(), Ok(99));
    let mut failure = Fixed([Ok(1), Err(Error::Storage)].into());
    assert_eq!(uniform_below_u128(&mut failure, bound), Err(Error::Storage));
    assert_eq!(
        uniform_below_u128(&mut Fixed(VecDeque::new()), bound),
        Err(Error::InvalidInput)
    );
    assert_eq!(
        uniform_below_u128(&mut Fixed(VecDeque::new()), 0),
        Err(Error::InvalidInput)
    );
    let mut small = Fixed([Ok(0), Ok(1), Ok(99), Ok(77)].into());
    assert_eq!(uniform_below_u128(&mut small, 100), Ok(99));
    assert_eq!(small.next_u64(), Ok(77));
}
