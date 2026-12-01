//! Conditional token arithmetic, never a transport or capability authorization.
use super::usage::{BoundEvidence, ReservationBound};
use crate::Error;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputCoverage {
    Unknown,
    VisibleOnly,
    TotalIncludingReasoning,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputUpperBound {
    tokens: i64,
    evidence: BoundEvidence,
}
impl InputUpperBound {
    /// Trusted adapter evidence about the entire frozen wire payload. A byte/
    /// token heuristic without a verified envelope must return None instead.
    pub fn new(tokens: i64, evidence: BoundEvidence) -> Result<Self, Error> {
        if tokens < 0 {
            Err(Error::InvalidInput)
        } else {
            Ok(Self { tokens, evidence })
        }
    }
}
/// A narrow replaceable estimator. Native remote counting is prepared and bound
/// to the same immutable payload before this synchronous port is supplied. No
/// numeric IPC response or this trait alone establishes a dispatch permit.
pub trait InputEstimator {
    fn upper_bound(
        &self,
        contract_revision: i64,
        serialized_request: &[u8],
    ) -> Result<Option<InputUpperBound>, Error>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelTokenContract {
    revision: i64,
    context_limit: i64,
    output_limit: i64,
    capabilities_confirmed: bool,
    output_coverage: OutputCoverage,
}
impl ModelTokenContract {
    pub fn new(
        revision: i64,
        context_limit: i64,
        output_limit: i64,
        capabilities_confirmed: bool,
        output_coverage: OutputCoverage,
    ) -> Result<Self, Error> {
        if revision <= 0 || context_limit <= 0 || output_limit <= 0 || output_limit > context_limit
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            revision,
            context_limit,
            output_limit,
            capabilities_confirmed,
            output_coverage,
        })
    }
    pub fn context_limit(&self) -> i64 {
        self.context_limit
    }
    pub fn revision(&self) -> i64 {
        self.revision
    }
    /// The native preparer must verify that requested_output is the enforced
    /// total-output parameter in this very payload, including hidden reasoning.
    /// The resulting bound still needs native catalog/route/credential checks.
    pub fn reservation(
        &self,
        payload: &[u8],
        requested_output: i64,
        estimator: &impl InputEstimator,
    ) -> Result<ReservationBound, Error> {
        if !self.capabilities_confirmed
            || self.output_coverage != OutputCoverage::TotalIncludingReasoning
        {
            return Err(Error::GateClosed);
        }
        if payload.is_empty()
            || payload.len() > 1024 * 1024
            || requested_output <= 0
            || requested_output > self.output_limit
        {
            return Err(Error::InvalidInput);
        }
        let input = estimator
            .upper_bound(self.revision, payload)?
            .ok_or(Error::GateClosed)?;
        ReservationBound::new(
            input.tokens,
            requested_output,
            self.context_limit,
            Some(input.evidence),
        )
    }
}
