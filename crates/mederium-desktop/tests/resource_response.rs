use mederium_desktop::{
    resource_ledger::ResourceUsage, resource_response::parse_responses_resource,
};
use mederium_domain::resources::usage::Quantity;
fn envelope(usage: serde_json::Value) -> String {
    serde_json::json!({"status":"completed","service_tier":"unpriced-tier","output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"本文"}]}],"usage":usage}).to_string()
}
#[test]
fn token_reports_preserve_partial_counts_and_do_not_gate_on_money_or_service_tier() {
    let body = envelope(
        serde_json::json!({"input_tokens":10,"output_tokens":5,"total_tokens":15,"input_tokens_details":{"cached_tokens":8},"output_tokens_details":{"reasoning_tokens":4},"cost":"unconfirmed money metadata","cost_details":{"currency":"unknown"}}),
    );
    let parsed = parse_responses_resource(body.as_bytes());
    assert_eq!(parsed.result.unwrap(), "本文");
    let ResourceUsage::Normalized(usage) = parsed.usage else {
        panic!("valid token report")
    };
    assert_eq!(usage.total().unwrap(), Some(15));
    assert_eq!(usage.reported().unwrap().cached_input(), Some(8));
    assert_eq!(usage.reported().unwrap().reasoning_output(), Some(4));
    let body = envelope(serde_json::json!({"output_tokens":5}));
    let ResourceUsage::Normalized(usage) = parse_responses_resource(body.as_bytes()).usage else {
        panic!("partial report")
    };
    assert_eq!(usage.total().unwrap(), None);
    assert_eq!(usage.input(), Quantity::Unknown);
    assert!(matches!(usage.output(), Quantity::Known { tokens: 5, .. }));
}
#[test]
fn uncovered_components_remain_unknown_with_original_reports_and_invalid_is_not_fallback_zero() {
    let body = envelope(
        serde_json::json!({"input_tokens":10,"output_tokens":5,"total_tokens":15,"output_tokens_details":{"reasoning_tokens":4,"uncovered_component":2}}),
    );
    let ResourceUsage::Normalized(usage) = parse_responses_resource(body.as_bytes()).usage else {
        panic!("keep raw report")
    };
    assert_eq!(usage.reported().unwrap().output(), Some(5));
    assert_eq!(usage.output(), Quantity::Unknown);
    assert!(matches!(usage.input(), Quantity::Known { tokens: 10, .. }));
    assert_eq!(usage.total().unwrap(), None);
    for usage in [
        serde_json::json!({"input_tokens":-1,"output_tokens":1}),
        serde_json::json!({"input_tokens":10,"output_tokens":5,"total_tokens":99}),
        serde_json::json!({"input_tokens":1.0,"output_tokens":1}),
        serde_json::json!({"input_tokens":1,"output_tokens":1,"output_tokens_details":{"reasoning_tokens":2}}),
    ] {
        assert!(matches!(
            parse_responses_resource(envelope(usage).as_bytes()).usage,
            ResourceUsage::Invalid
        ));
    }
    assert!(matches!(
        parse_responses_resource(br#"{"usage":{"input_tokens":1,"input_tokens":2}}"#).usage,
        ResourceUsage::Invalid
    ));
}
