use crate::RandomSource;
use mederium_domain::Error;

/// Rejection sampling keeps participation and weighted draws unbiased. A broken
/// injected source cannot spin forever; OS failures propagate without a fallback.
pub fn uniform_below<R: RandomSource + ?Sized>(source: &mut R, bound: u64) -> Result<u64, Error> {
    if bound == 0 {
        return Err(Error::InvalidInput);
    }
    let threshold = bound.wrapping_neg() % bound;
    for _ in 0..128 {
        let value = source.next_u64()?;
        if value >= threshold {
            return Ok(value % bound);
        }
    }
    Err(Error::InvalidInput)
}

/// One weighted-lottery draw with a checked u128 bound. Existing small bounds
/// consume exactly the same words as the u64 sampler. Wider bounds combine two
/// independent words; rejection removes the biased tail without truncating it.
pub fn uniform_below_u128<R: RandomSource + ?Sized>(
    source: &mut R,
    bound: u128,
) -> Result<u128, Error> {
    if let Ok(small) = u64::try_from(bound) {
        return uniform_below(source, small).map(u128::from);
    }
    let threshold = bound.wrapping_neg() % bound;
    for _ in 0..128 {
        let high = u128::from(source.next_u64()?);
        let low = u128::from(source.next_u64()?);
        let value = (high << 64) | low;
        if value >= threshold {
            return Ok(value % bound);
        }
    }
    Err(Error::InvalidInput)
}
