//! Offline fixture for the existing native Responses token parser.
use mederium_desktop::{resource_ledger::ResourceUsage, resource_response::parse_responses_resource};
use mederium_domain::resources::usage::Quantity;

#[test]
fn positive_cache_write_preserves_report_but_leaves_total_unknown() {
    let result = parse_responses_resource(
        br#"{
            "status":"completed","service_tier":"default",
            "output":[{"type":"message","role":"assistant","status":"completed",
              "content":[{"type":"output_text","text":"Example fixture."}]}],
            "usage":{"input_tokens":1800,"output_tokens":150,"total_tokens":1950,
              "input_tokens_details":{"cached_tokens":0,"cache_write_tokens":1024,
                "cache_write_tokens_details":{"ttl_30m_tokens":1024,"ttl_12h_tokens":0}},
              "output_tokens_details":{"reasoning_tokens":20}}
        }"#,
    );
    assert_eq!(result.result.unwrap(), "Example fixture.");
    let ResourceUsage::Normalized(usage) = result.usage else {
        panic!("provider counters must be preserved");
    };
    assert_eq!(usage.reported().unwrap().input(), Some(1800));
    assert_eq!(usage.input(), Quantity::Unknown);
    assert_eq!(usage.total().unwrap(), None);
}
