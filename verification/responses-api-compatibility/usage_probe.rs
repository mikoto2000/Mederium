use mederium_desktop::{
    resource_ledger::ResourceUsage, resource_response::parse_responses_resource,
};
use mederium_domain::resources::usage::{NormalizedUsage, Quantity, Report};

fn usage(body: &[u8]) -> NormalizedUsage {
    let ResourceUsage::Normalized(usage) = parse_responses_resource(body).usage else {
        panic!("valid report expected");
    };
    usage
}

#[test]
fn positive_cache_write_preserves_report_and_separates_coverage_from_total() {
    let raw = br#"{"status":"completed","output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"Fixture."}]}],"usage":{"input_tokens":1800,"output_tokens":150,"total_tokens":1950,"input_tokens_details":{"cached_tokens":200,"cache_write_tokens":1024,"cache_write_tokens_details":{"ttl_30m_tokens":724,"ttl_12h_tokens":300}},"output_tokens_details":{"reasoning_tokens":20}}}"#;
    let observation = usage(raw);
    assert_eq!(observation.reported().unwrap().input(), Some(1800));
    assert_eq!(observation.input(), Quantity::Unknown);
    assert_eq!(observation.total().unwrap(), None);
    assert_eq!(
        observation.with_reported_total().total().unwrap(),
        Some(1950)
    );
}

#[test]
fn full_input_output_report_can_be_re_resolved_without_restoring_original_coverage_proof() {
    let raw = br#"{"usage":{"input_tokens":1800,"output_tokens":150,"input_tokens_details":{"cache_write_tokens":1024}}}"#;
    let observation = usage(raw);
    assert_eq!(observation.with_reported_total().total().unwrap(), None);
    let re_resolved =
        NormalizedUsage::resolve(Report::Valid(observation.reported().unwrap()), None, None)
            .unwrap();
    assert_eq!(re_resolved.total().unwrap(), Some(1950));
}
