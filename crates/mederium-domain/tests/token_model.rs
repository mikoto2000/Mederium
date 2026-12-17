use mederium_domain::{
    resources::{
        model::{InputEstimator, InputUpperBound, ModelTokenContract, OutputCoverage},
        usage::BoundEvidence,
    },
    Error,
};
use std::cell::Cell;
struct Estimate {
    calls: Cell<usize>,
    value: Option<i64>,
}
impl InputEstimator for Estimate {
    fn upper_bound(&self, revision: i64, payload: &[u8]) -> Result<Option<InputUpperBound>, Error> {
        self.calls.set(self.calls.get() + 1);
        assert_eq!(revision, 7);
        assert_eq!(payload,br#"{"model":"fixture","input":[{"role":"system","content":"full envelope"}],"max_output_tokens":20}"#);
        self.value
            .map(|n| InputUpperBound::new(n, BoundEvidence::VerifiedEnvelope))
            .transpose()
    }
}
fn payload() -> &'static [u8] {
    br#"{"model":"fixture","input":[{"role":"system","content":"full envelope"}],"max_output_tokens":20}"#
}
#[test]
fn a_token_contract_uses_the_complete_frozen_payload_and_has_no_price_requirement() {
    let contract =
        ModelTokenContract::new(7, 120, 40, true, OutputCoverage::TotalIncludingReasoning).unwrap();
    let estimator = Estimate {
        calls: Cell::new(0),
        value: Some(100),
    };
    let bound = contract.reservation(payload(), 20, &estimator).unwrap();
    assert_eq!(
        (bound.input_upper(), bound.max_total_output(), bound.total()),
        (100, 20, 120)
    );
    assert_eq!(estimator.calls.get(), 1);
}
#[test]
fn unverified_capability_or_output_coverage_stops_before_any_count_request() {
    let estimator = Estimate {
        calls: Cell::new(0),
        value: Some(100),
    };
    for (confirmed, coverage) in [
        (false, OutputCoverage::TotalIncludingReasoning),
        (true, OutputCoverage::VisibleOnly),
        (true, OutputCoverage::Unknown),
    ] {
        let c = ModelTokenContract::new(7, 120, 40, confirmed, coverage).unwrap();
        assert_eq!(
            c.reservation(payload(), 20, &estimator),
            Err(Error::GateClosed)
        );
    }
    assert_eq!(estimator.calls.get(), 0);
}
#[test]
fn an_uncertain_input_bound_never_becomes_zero_or_an_unlimited_world_exemption() {
    let c =
        ModelTokenContract::new(7, 120, 40, true, OutputCoverage::TotalIncludingReasoning).unwrap();
    let estimator = Estimate {
        calls: Cell::new(0),
        value: None,
    };
    assert_eq!(
        c.reservation(payload(), 20, &estimator),
        Err(Error::GateClosed)
    );
    let overflow = Estimate {
        calls: Cell::new(0),
        value: Some(i64::MAX),
    };
    assert_eq!(
        c.reservation(payload(), 20, &overflow),
        Err(Error::Overflow)
    );
}
#[test]
fn context_and_model_output_limits_are_independent_checked_constraints() {
    let c =
        ModelTokenContract::new(7, 120, 40, true, OutputCoverage::TotalIncludingReasoning).unwrap();
    let estimator = Estimate {
        calls: Cell::new(0),
        value: Some(101),
    };
    assert_eq!(
        c.reservation(payload(), 20, &estimator),
        Err(Error::ModelContextExceeded)
    );
    assert_eq!(
        c.reservation(payload(), 41, &estimator),
        Err(Error::InvalidInput)
    );
    assert_eq!(
        c.reservation(payload(), 0, &estimator),
        Err(Error::InvalidInput)
    );
    assert!(
        ModelTokenContract::new(0, 120, 40, true, OutputCoverage::TotalIncludingReasoning).is_err()
    );
    assert!(
        ModelTokenContract::new(7, 40, 120, true, OutputCoverage::TotalIncludingReasoning).is_err()
    );
    assert!(InputUpperBound::new(-1, BoundEvidence::ExactTokenizer).is_err());
}
