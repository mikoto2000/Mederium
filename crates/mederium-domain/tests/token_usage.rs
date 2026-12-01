use mederium_domain::{resources::usage::*, Error};

#[test]
fn reported_totals_include_cache_and_reasoning_only_once() {
    let report = Report::Valid(
        ReportedUsage::new(Some(100), Some(40), Some(25), Some(10), Some(140)).unwrap(),
    );
    let local = LocalCounts::new(Some(999), Some(999), true, true).unwrap();
    let usage = NormalizedUsage::resolve(report, Some(local), Some(local)).unwrap();
    assert_eq!(
        usage.input(),
        Quantity::Known {
            tokens: 100,
            source: Source::Reported
        }
    );
    assert_eq!(
        usage.output(),
        Quantity::Known {
            tokens: 40,
            source: Source::Reported
        }
    );
    assert_eq!(usage.total(), Ok(Some(140)));
}

#[test]
fn partial_usage_uses_complete_tokenizer_then_estimate_per_component() {
    let report = Report::Valid(ReportedUsage::new(Some(100), None, None, None, None).unwrap());
    let tokenizer = LocalCounts::new(None, Some(12), false, true).unwrap();
    let estimate = LocalCounts::new(Some(200), Some(30), true, true).unwrap();
    let usage = NormalizedUsage::resolve(report, Some(tokenizer), Some(estimate)).unwrap();
    assert_eq!(
        usage.input(),
        Quantity::Known {
            tokens: 100,
            source: Source::Reported
        }
    );
    assert_eq!(
        usage.output(),
        Quantity::Known {
            tokens: 12,
            source: Source::Tokenizer
        }
    );
    assert_eq!(usage.total(), Ok(Some(112)));
    let usage = NormalizedUsage::resolve(Report::Missing, Some(tokenizer), Some(estimate)).unwrap();
    assert_eq!(
        usage.input(),
        Quantity::Known {
            tokens: 200,
            source: Source::ConservativeEstimate
        }
    );
}

#[test]
fn hidden_or_missing_output_is_unknown_even_when_visible_text_can_be_counted() {
    let visible = LocalCounts::new(Some(4), Some(9), true, false).unwrap();
    let usage = NormalizedUsage::resolve(Report::Missing, Some(visible), Some(visible)).unwrap();
    assert_eq!(usage.output(), Quantity::Unknown);
    assert_eq!(usage.total(), Ok(None));
    let missing = NormalizedUsage::resolve(Report::Missing, None, None).unwrap();
    assert_eq!(missing.input(), Quantity::Unknown);
    assert_eq!(missing.total(), Ok(None));
}

#[test]
fn invalid_report_is_never_hidden_by_a_local_estimate() {
    let local = LocalCounts::new(Some(4), Some(9), true, true).unwrap();
    assert_eq!(
        NormalizedUsage::resolve(Report::Invalid, None, Some(local)),
        Err(Error::InvalidInput)
    );
    for (input, output, cached, reasoning, total) in [
        (Some(-1), Some(2), None, None, None),
        (Some(10), Some(2), Some(11), None, None),
        (Some(10), Some(2), None, Some(3), None),
        (Some(10), Some(2), None, None, Some(99)),
        (None, Some(2), Some(1), None, None),
        (Some(i64::MAX), Some(1), None, None, None),
    ] {
        assert!(ReportedUsage::new(input, output, cached, reasoning, total).is_err());
    }
}

#[test]
fn observed_zero_is_known_and_estimated_total_overflow_is_rejected() {
    let report = Report::Valid(ReportedUsage::new(Some(0), Some(0), None, None, Some(0)).unwrap());
    assert_eq!(
        NormalizedUsage::resolve(report, None, None)
            .unwrap()
            .total(),
        Ok(Some(0))
    );
    let huge = LocalCounts::new(Some(i64::MAX), Some(1), true, true).unwrap();
    assert_eq!(
        NormalizedUsage::resolve(Report::Missing, None, Some(huge))
            .unwrap()
            .total(),
        Err(Error::Overflow)
    );
    assert!(LocalCounts::new(Some(-1), None, true, false).is_err());
}

#[test]
fn reservation_requires_evidence_and_checked_context_bound() {
    assert_eq!(
        ReservationBound::new(100, 20, 120, None),
        Err(Error::GateClosed)
    );
    let bound = ReservationBound::new(100, 20, 120, Some(BoundEvidence::VerifiedEnvelope)).unwrap();
    assert_eq!(bound.total(), 120);
    assert!(ReservationBound::new(100, 21, 120, Some(BoundEvidence::ExactTokenizer)).is_err());
    assert!(ReservationBound::new(
        i64::MAX,
        1,
        i64::MAX,
        Some(BoundEvidence::VerifiedRemoteCount)
    )
    .is_err());
    assert!(ReservationBound::new(0, 0, 120, Some(BoundEvidence::VerifiedEnvelope)).is_err());
}

#[test]
fn partial_report_total_cannot_contradict_known_or_fallback_components() {
    assert!(ReportedUsage::new(Some(100), None, None, None, Some(99)).is_err());
    let report = Report::Valid(ReportedUsage::new(Some(100), None, None, None, Some(200)).unwrap());
    let local = LocalCounts::new(None, Some(12), false, true).unwrap();
    assert_eq!(
        NormalizedUsage::resolve(report, Some(local), None),
        Err(Error::InvalidInput)
    );
    let report = Report::Valid(ReportedUsage::new(Some(100), None, None, None, Some(112)).unwrap());
    assert_eq!(
        NormalizedUsage::resolve(report, Some(local), None)
            .unwrap()
            .total(),
        Ok(Some(112))
    );
}

#[test]
fn normalization_retains_original_report_details_for_request_audit() {
    let original = ReportedUsage::new(Some(100), Some(40), Some(25), Some(10), Some(140)).unwrap();
    let usage = NormalizedUsage::resolve(Report::Valid(original), None, None).unwrap();
    assert_eq!(usage.reported(), Some(original));
    assert_eq!(usage.reported().unwrap().input(), Some(100));
    assert_eq!(usage.reported().unwrap().output(), Some(40));
    assert_eq!(usage.reported().unwrap().cached_input(), Some(25));
    assert_eq!(usage.reported().unwrap().reasoning_output(), Some(10));
    assert_eq!(
        NormalizedUsage::resolve(Report::Missing, None, None)
            .unwrap()
            .reported(),
        None
    );
}
