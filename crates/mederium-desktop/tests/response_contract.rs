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
