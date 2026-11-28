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
