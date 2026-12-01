//! Exact post-settlement energy ratios. No participation lottery, rounding,
//! response-order dependence, random source or platform dependency.
use super::energy::Energy;
use crate::Error;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub struct Candidate<'a> {
    pub agent_id: &'a str,
    pub wants: bool,
    pub desire: u8,
    pub can_reserve: bool,
    pub energy: Energy,
}
pub struct Lottery<'a> {
    weights: Vec<(&'a str, u128)>,
    total: u128,
}
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let rest = a % b;
        a = b;
        b = rest;
    }
    a
}
impl<'a> Lottery<'a> {
    /// All weights share the least common denominator of the eligible stored
    /// capacities. A positive sub-percent balance remains a positive candidate.
    pub fn new(candidates: &[Candidate<'a>]) -> Result<Self, Error> {
        let mut ids = BTreeSet::new();
        let mut eligible = Vec::new();
        let mut denominator = 1u128;
        for candidate in candidates {
            if candidate.agent_id.trim().is_empty()
                || candidate.agent_id.trim() != candidate.agent_id
                || !ids.insert(candidate.agent_id)
                || candidate.desire > 100
            {
                return Err(Error::InvalidInput);
            }
            if !candidate.wants
                || !candidate.can_reserve
                || candidate.desire == 0
                || candidate.energy.available() == 0
            {
                continue;
            }
            let capacity =
                u128::try_from(candidate.energy.capacity()).map_err(|_| Error::InvalidInput)?;
            denominator = (denominator / gcd(denominator, capacity))
                .checked_mul(capacity)
                .ok_or(Error::Overflow)?;
            eligible.push(candidate);
        }
        eligible.sort_by_key(|c| c.agent_id);
        let mut weights = Vec::new();
        let mut total = 0u128;
        for candidate in eligible {
            let available =
                u128::try_from(candidate.energy.available()).map_err(|_| Error::InvalidInput)?;
            let capacity =
                u128::try_from(candidate.energy.capacity()).map_err(|_| Error::InvalidInput)?;
            let weight = u128::from(candidate.desire)
                .checked_mul(available)
                .and_then(|n| n.checked_mul(denominator / capacity))
                .ok_or(Error::Overflow)?;
            total = total.checked_add(weight).ok_or(Error::Overflow)?;
            weights.push((candidate.agent_id, weight));
        }
        Ok(Self { weights, total })
    }
    pub fn weights(&self) -> &[(&'a str, u128)] {
        &self.weights
    }
    pub fn total(&self) -> u128 {
        self.total
    }
    /// The caller supplies one unbiased draw in [0,total). Zero total consumes
    /// no randomness and uses only the explicit zero sentinel.
    pub fn pick(&self, mut draw: u128) -> Result<Option<&'a str>, Error> {
        if self.total == 0 {
            return if draw == 0 {
                Ok(None)
            } else {
                Err(Error::InvalidInput)
            };
        }
        if draw >= self.total {
            return Err(Error::InvalidInput);
        }
        for (id, weight) in &self.weights {
            if draw < *weight {
                return Ok(Some(id));
            }
            draw -= weight;
        }
        Err(Error::InvariantViolation)
    }
}
