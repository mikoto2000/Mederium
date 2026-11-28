//! Pure rules. No runtime, serialization, OS, clock, or random generator dependency.
pub mod configuration;
pub mod turn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidInput,
    Overflow,
    Conflict,
    BudgetInsufficient,
    AccountingReviewRequired,
    AlreadySent,
    Storage,
    CredentialUnavailable,
    GateClosed,
}

pub fn energy(capacity: i64, grant: i64, consumed: i64, held: i64, debt: i64) -> Result<u8, Error> {
    if [capacity, grant, consumed, held, debt]
        .iter()
        .any(|v| *v < 0)
    {
        return Err(Error::InvalidInput);
    }
    if capacity == 0 {
        return Ok(0);
    }
    let available = i128::from(grant) - i128::from(consumed) - i128::from(held) - i128::from(debt);
    Ok((100 * available / i128::from(capacity)).clamp(0, 100) as u8)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Settlement {
    pub consumed: i64,
    pub held: i64,
    pub delta: i64,
}

pub fn settlement(
    consumed: i64,
    held: i64,
    reservation_hold: i64,
    accounted: i64,
    target: i64,
) -> Result<Settlement, Error> {
    if [consumed, held, reservation_hold, accounted, target]
        .iter()
        .any(|v| *v < 0)
        || held < reservation_hold
        || consumed < accounted
    {
        return Err(Error::InvalidInput);
    }
    let delta = target.checked_sub(accounted).ok_or(Error::Overflow)?;
    Ok(Settlement {
        consumed: consumed.checked_add(delta).ok_or(Error::Overflow)?,
        held: held - reservation_hold,
        delta,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn energy_uses_fixed_capacity_and_preserves_negative_balance() {
        assert_eq!(energy(100, 200, 100, 20, 0), Ok(80));
        assert_eq!(energy(100, 300, 100, 0, 0), Ok(100));
        assert_eq!(energy(0, 100, 0, 0, 0), Ok(0));
        assert_eq!(energy(100, 100, 120, 0, 0), Ok(0));
        assert_eq!(energy(100, i64::MAX, 0, 0, 0), Ok(100));
        assert!(energy(-1, 0, 0, 0, 0).is_err());
    }
}
