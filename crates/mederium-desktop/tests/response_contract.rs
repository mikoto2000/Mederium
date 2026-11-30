use mederium_desktop::response_contract::{parse_chat_response, ResultFailure, UsageEvidence};
use mederium_domain::budget::TokenUsage;

fn envelope(choice: &str, usage: &str) -> Vec<u8> {
    format!(r#"{{"choices":{choice},"usage":{usage}}}"#).into_bytes()
}
const GOOD: &str =
    r#"[{"index":0,"message":{"role":"assistant","content":"hello"},"finish_reason":"stop"}]"#;
const USAGE: &str = r#"{"prompt_tokens":10,"completion_tokens":8,"total_tokens":18,"prompt_tokens_details":{"cached_tokens":3},"completion_tokens_details":{"reasoning_tokens":5}}"#;

#[test]
fn reasoning_and_cache_are_subsets_and_private_reasoning_is_not_returned() {
    let body = envelope(
        &GOOD.replace(
            "\"content\":\"hello\"",
            "\"content\":\"hello\",\"reasoning_content\":\"PRIVATE_THOUGHT\"",
        ),
        USAGE,
    );
    let parsed = parse_chat_response(&body);
    assert_eq!(parsed.result, Ok("hello".into()));
    let expected = TokenUsage::new(10, 8, Some(3), Some(5)).unwrap();
    assert_eq!(parsed.usage, UsageEvidence::Complete(expected));
    assert_eq!(expected.total_tokens().unwrap(), 18);
    assert!(!parsed.unsupported_billing);
}

#[test]
fn invalid_result_does_not_discard_known_usage() {
    for (choice, failure) in [
        (
            GOOD.replace("\"stop\"", "\"length\""),
            ResultFailure::Truncated,
        ),
        (
            GOOD.replace("\"stop\"", "\"tool_calls\""),
            ResultFailure::ToolRequested,
        ),
        (
            GOOD.replace("\"stop\"", "\"content_filter\""),
            ResultFailure::Refused,
        ),
        (GOOD.replace("\"hello\"", "\"  \""), ResultFailure::Empty),
        ("{}".into(), ResultFailure::Malformed),
        ("[]".into(), ResultFailure::Malformed),
        (
            GOOD.replace("\"assistant\"", "\"user\""),
            ResultFailure::Unsupported,
        ),
        (
            GOOD.replace(
                "\"content\":\"hello\"",
                "\"content\":\"hello\",\"tool_calls\":[{}]",
            ),
            ResultFailure::ToolRequested,
        ),
        (
            GOOD.replace(
                "\"content\":\"hello\"",
                "\"content\":\"hello\",\"refusal\":\"no\"",
            ),
            ResultFailure::Refused,
        ),
    ] {
        let parsed = parse_chat_response(&envelope(&choice, USAGE));
        assert_eq!(parsed.result, Err(failure));
        assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
    }
}

#[test]
fn usage_absence_and_invalid_usage_never_become_zero() {
    for usage in ["null", "{}", r#"{"prompt_tokens":10}"#] {
        let parsed = parse_chat_response(&envelope(GOOD, usage));
        assert_eq!(parsed.result, Ok("hello".into()));
        assert_eq!(parsed.usage, UsageEvidence::Missing);
    }
    for usage in [
        r#"{"prompt_tokens":-1,"completion_tokens":8}"#,
        r#"{"prompt_tokens":10.0,"completion_tokens":8}"#,
        r#"{"prompt_tokens":10,"completion_tokens":8,"total_tokens":19}"#,
        r#"{"prompt_tokens":10,"completion_tokens":8,"prompt_tokens_details":{"cached_tokens":11}}"#,
        r#"{"prompt_tokens":10,"completion_tokens":8,"completion_tokens_details":{"reasoning_tokens":9}}"#,
        r#"{"prompt_tokens":9223372036854775807,"completion_tokens":1}"#,
        r#"{"prompt_tokens":10,"prompt_tokens":11,"completion_tokens":8}"#,
        "[]",
    ] {
        let parsed = parse_chat_response(&envelope(GOOD, usage));
        assert_eq!(parsed.result, Ok("hello".into()));
        assert_eq!(parsed.usage, UsageEvidence::Invalid, "{usage}");
    }
}

#[test]
fn duplicate_result_fields_are_rejected_but_usage_is_independent() {
    let choice = GOOD.replace(
        "\"content\":\"hello\"",
        "\"content\":\"hello\",\"content\":\"other\"",
    );
    let parsed = parse_chat_response(&envelope(&choice, USAGE));
    assert_eq!(parsed.result, Err(ResultFailure::Malformed));
    assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
    let duplicate = br#"{"choices":[],"usage":null,"usage":{}}"#;
    assert_eq!(parse_chat_response(duplicate).usage, UsageEvidence::Invalid);
}

#[test]
fn paid_cache_write_audio_and_unknown_usage_components_are_not_silently_priced() {
    for usage in [
        USAGE.replace(
            "\"cached_tokens\":3",
            "\"cached_tokens\":3,\"cache_write_tokens\":2",
        ),
        USAGE.replace(
            "\"reasoning_tokens\":5",
            "\"reasoning_tokens\":5,\"audio_tokens\":2",
        ),
        USAGE.replace(
            "\"total_tokens\":18",
            "\"total_tokens\":18,\"new_billable_quantity\":2",
        ),
    ] {
        let parsed = parse_chat_response(&envelope(GOOD, &usage));
        assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
        assert!(parsed.unsupported_billing);
    }
}

#[test]
fn invalid_json_and_multiple_choices_do_not_publish_a_result() {
    for body in [
        b"not json".to_vec(),
        envelope(
            &format!(
                "[{},{}]",
                &GOOD[1..GOOD.len() - 1],
                &GOOD[1..GOOD.len() - 1]
            ),
            USAGE,
        ),
    ] {
        assert!(parse_chat_response(&body).result.is_err());
    }
}

#[test]
fn unsupported_audio_result_also_prevents_text_only_money_calculation() {
    let choice = GOOD.replace(
        "\"content\":\"hello\"",
        "\"content\":\"hello\",\"audio\":{\"data\":\"not-text\"}",
    );
    let parsed = parse_chat_response(&envelope(&choice, USAGE));
    assert_eq!(parsed.result, Err(ResultFailure::Unsupported));
    assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
    assert!(parsed.unsupported_billing);
}
#[test]
fn responses_text_drops_reasoning_text_and_keeps_known_usage_on_incomplete_output() {
    use mederium_desktop::response_contract::parse_responses_response;
    let complete=br#"{"status":"completed","output":[{"type":"reasoning","summary":[{"text":"discarded-provider-text"}]},{"type":"message","status":"completed","role":"assistant","content":[{"type":"output_text","text":"fictional bird"}]}],"usage":{"input_tokens":11,"output_tokens":6,"total_tokens":17,"input_tokens_details":{"cached_tokens":2},"output_tokens_details":{"reasoning_tokens":4}}}"#;
    let parsed = parse_responses_response(complete);
    assert_eq!(parsed.result, Ok("fictional bird".into()));
    let UsageEvidence::Complete(tokens) = parsed.usage else {
        panic!("known numeric usage lost")
    };
    assert_eq!(tokens.total_tokens().unwrap(), 17);
    assert_eq!(tokens.reasoning_output_tokens(), Some(4));
    assert!(!parsed.unsupported_billing);
    let incomplete=br#"{"status":"incomplete","output":[],"usage":{"input_tokens":11,"output_tokens":6,"total_tokens":17}}"#;
    let parsed = parse_responses_response(incomplete);
    assert_eq!(parsed.result, Err(ResultFailure::Truncated));
    assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
}

#[test]
fn responses_tools_extra_charges_and_malformed_text_do_not_erase_known_usage() {
    use mederium_desktop::response_contract::parse_responses_response;
    for (output, failure) in [
        (
            r#"[{"type":"function_call","name":"unavailable"}]"#,
            ResultFailure::ToolRequested,
        ),
        (
            r#"[{"type":"message","status":"completed","role":"assistant","content":[{"type":"refusal","refusal":"ignored"}]}]"#,
            ResultFailure::Refused,
        ),
        (
            r#"[{"type":"message","status":"completed","role":"assistant","content":[{"type":"output_text","text":" "}]}]"#,
            ResultFailure::Empty,
        ),
    ] {
        let raw = format!(
            r#"{{"status":"completed","output":{output},"usage":{{"input_tokens":1,"output_tokens":2,"total_tokens":3,"input_tokens_details":{{"cache_write_tokens":1}}}}}}"#
        );
        let parsed = parse_responses_response(raw.as_bytes());
        assert_eq!(parsed.result, Err(failure));
        assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
        assert!(parsed.unsupported_billing);
    }
}
#[test]
fn malformed_response_status_keeps_usage_and_unrequested_server_tools_block_pricing() {
    use mederium_desktop::response_contract::parse_responses_response;
    let status = parse_responses_response(
        br#"{"status":12,"output":[],"usage":{"input_tokens":1,"output_tokens":2}}"#,
    );
    assert!(matches!(status.usage, UsageEvidence::Complete(_)));
    assert!(status.result.is_err());
    let tool=parse_responses_response(br#"{"status":"completed","output":[{"type":"web_search_call"}],"usage":{"input_tokens":1,"output_tokens":2}}"#);
    assert!(tool.unsupported_billing);
    assert!(matches!(tool.usage, UsageEvidence::Complete(_)));
}

#[test]
fn responses_billing_rejection_has_only_closed_categories() {
    use mederium_desktop::response_contract::parse_responses_response;
    let good = r#"{"status":"completed","service_tier":"default","output":[{"type":"message","status":"completed","role":"assistant","content":[{"type":"output_text","text":"fictional bird"}]}],"usage":{"input_tokens":70,"output_tokens":12,"total_tokens":82,"input_tokens_details":{"cached_tokens":0},"output_tokens_details":{"reasoning_tokens":0}}}"#;
    for (body, usage, tier) in [
        (good.to_string(), false, false),
        (good.replace("\"default\"", "null"), false, true),
        (good.replace("\"default\"", "\"priority\""), false, true),
        (
            good.replace(
                "\"cached_tokens\":0",
                "\"cached_tokens\":0,\"unrecognized_paid_component\":0",
            ),
            true,
            false,
        ),
        (
            good.replace(
                "\"total_tokens\":82",
                "\"total_tokens\":82,\"unrecognized_paid_component\":null",
            ),
            true,
            false,
        ),
    ] {
        let parsed = parse_responses_response(body.as_bytes());
        assert!(parsed.result.is_ok());
        assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
        assert_eq!(parsed.billing_rejection.unknown_usage, usage);
        assert_eq!(parsed.billing_rejection.service_tier, tier);
        assert!(!parsed.billing_rejection.output);
        assert!(!parsed.billing_rejection.malformed);
        assert_eq!(parsed.unsupported_billing, usage || tier);
    }
}

#[test]
fn responses_accepts_documented_zero_cache_writes_without_guessing_positive_fees() {
    use mederium_desktop::response_contract::parse_responses_response;
    let base = r#"{"status":"completed","service_tier":"default","output":[{"type":"message","status":"completed","role":"assistant","content":[{"type":"output_text","text":"fictional bird"}]}],"usage":{"input_tokens":70,"output_tokens":10,"total_tokens":80,"input_tokens_details":{"cached_tokens":0,CACHE},"output_tokens_details":{"reasoning_tokens":0}}}"#;
    for details in [
        r#""cache_write_tokens":0"#,
        r#""cache_write_tokens":0,"cache_write_tokens_details":null"#,
        r#""cache_write_tokens":0,"cache_write_tokens_details":{"ttl_12h_tokens":0,"ttl_30m_tokens":0}"#,
    ] {
        let parsed = parse_responses_response(base.replace("CACHE", details).as_bytes());
        assert!(parsed.result.is_ok());
        assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
        assert!(!parsed.unsupported_billing);
    }
    for details in [
        r#""cache_write_tokens":1"#,
        r#""cache_write_tokens":-1"#,
        r#""cache_write_tokens":0.0"#,
        r#""cache_write_tokens":null"#,
        r#""cache_write_tokens":0,"cache_write_tokens_details":{"ttl_12h_tokens":1,"ttl_30m_tokens":0}"#,
        r#""cache_write_tokens":0,"cache_write_tokens_details":{"ttl_12h_tokens":0,"ttl_30m_tokens":0,"unknown":0}"#,
        r#""cache_write_tokens":0,"cache_write_tokens_details":{"ttl_12h_tokens":1,"ttl_12h_tokens":0,"ttl_30m_tokens":0}"#,
        r#""cache_write_tokens_details":{"ttl_12h_tokens":0,"ttl_30m_tokens":0}"#,
        r#""cache_write_tokens":0,"unknown":0"#,
    ] {
        let parsed = parse_responses_response(base.replace("CACHE", details).as_bytes());
        assert!(parsed.result.is_ok());
        assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
        assert!(parsed.unsupported_billing);
    }
    let duplicate = parse_responses_response(
        base.replace("CACHE", r#""cache_write_tokens":1,"cache_write_tokens":0"#)
            .as_bytes(),
    );
    assert!(duplicate.unsupported_billing);
    assert_eq!(duplicate.usage, UsageEvidence::Invalid);
    let chat = envelope(
        GOOD,
        &USAGE.replace(
            "\"cached_tokens\":3",
            "\"cached_tokens\":3,\"cache_write_tokens\":0",
        ),
    );
    assert!(parse_chat_response(&chat).unsupported_billing);
}
#[test]
fn router_reported_fee_is_exact_and_does_not_certify_a_token_bound() {
    use mederium_desktop::response_contract::{
        parse_chat_response, parse_openrouter_response, UsageEvidence,
    };
    let raw=br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"bird"},"finish_reason":"stop"}],"usage":{"prompt_tokens":2,"completion_tokens":3,"total_tokens":5,"cost":0.000000007,"cost_details":{"upstream_inference_cost":0.000000006},"is_byok":false}}"#;
    let parsed = parse_openrouter_response(raw);
    assert_eq!(parsed.reported_fee_nano_usd, Some(7));
    assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
    assert!(!parsed.unsupported_billing);
    assert_eq!(parse_chat_response(raw).reported_fee_nano_usd, None);
}
#[test]
fn router_fee_uses_exact_scientific_notation_without_rounding_unknown_to_zero() {
    use mederium_desktop::response_contract::parse_openrouter_response;
    for (cost, expected) in [
        ("1e-9", Some(1)),
        ("1.25e-6", Some(1250)),
        ("1e-10", None),
        ("-1e-9", None),
        ("1e100", None),
    ] {
        let body = format!(
            r#"{{"choices":[],"usage":{{"cost":{cost},"prompt_tokens":1,"completion_tokens":1,"total_tokens":2,"is_byok":false}}}}"#
        );
        assert_eq!(
            parse_openrouter_response(body.as_bytes()).reported_fee_nano_usd,
            expected,
            "{cost}"
        );
    }
}
