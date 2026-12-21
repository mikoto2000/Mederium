//! Token-only generation observation. Prices/tier are not resource accounts.
//! Preserve original partial reports; uncovered components never become zero.
use crate::{resource_ledger::ResourceUsage, response_contract::ResultFailure};
use mederium_domain::resources::usage::{LocalCounts, NormalizedUsage, Report, ReportedUsage};
use serde::Deserialize;
use serde_json::{value::RawValue, Value};
use std::collections::BTreeMap;
pub struct ResourceResponse {
    pub result: Result<String, ResultFailure>,
    pub usage: ResourceUsage,
}
#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    usage: Option<&'a RawValue>,
}
#[derive(Default, Deserialize)]
struct InputDetails {
    cached_tokens: Option<i64>,
    #[serde(default, deserialize_with = "present_optional")]
    cache_write_tokens: Option<Option<i64>>,
    #[serde(default, deserialize_with = "present_optional")]
    cache_write_tokens_details: Option<Box<RawValue>>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
fn present_optional<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
struct CacheWriteDetails {
    ttl_30m_tokens: Option<i64>,
    ttl_12h_tokens: Option<i64>,
    #[serde(flatten)]
    other: BTreeMap<String, serde::de::IgnoredAny>,
}

#[derive(Default, Deserialize)]
struct CompatibleInputDetails {
    cached_tokens: Option<i64>,
    cache_write_tokens: Option<i64>,
    cache_write_tokens_details: Option<Value>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}

impl CompatibleInputDetails {
    fn coverage(self, _: Option<i64>) -> Result<(Option<i64>, bool), ()> {
        if self.cache_write_tokens.is_some_and(|n| n < 0) {
            return Err(());
        }
        let covered = self.other.is_empty()
            && match (self.cache_write_tokens, self.cache_write_tokens_details) {
                (None | Some(0), None) => true,
                (Some(0), Some(Value::Object(fields))) => {
                    fields.len() == 2
                        && fields.get("ttl_12h_tokens").and_then(Value::as_i64) == Some(0)
                        && fields.get("ttl_30m_tokens").and_then(Value::as_i64) == Some(0)
                }
                _ => false,
            };
        Ok((self.cached_tokens, covered))
    }
}

impl InputDetails {
    fn official_coverage(self, input: Option<i64>) -> Result<(Option<i64>, bool), ()> {
        let reads = self.cached_tokens.unwrap_or(0);
        let writes = self.cache_write_tokens.flatten().unwrap_or(0);
        let cached = reads.checked_add(writes).ok_or(())?;
        if reads < 0 || writes < 0 || input.is_some_and(|count| cached > count) {
            return Err(());
        }
        let covers_ttl = match self
            .cache_write_tokens_details
            .as_deref()
            .map(RawValue::get)
        {
            None => true,
            // Keep the legacy zero shape; null does not verify a positive write.
            Some("null") => self.cache_write_tokens == Some(Some(0)),
            Some(raw) => {
                let details: CacheWriteDetails = serde_json::from_str(raw).map_err(|_| ())?;
                let counts = [details.ttl_30m_tokens, details.ttl_12h_tokens];
                if counts.into_iter().flatten().any(|count| count < 0) {
                    return Err(());
                }
                match (counts, self.cache_write_tokens.flatten()) {
                    ([Some(short), Some(long)], Some(reported)) => {
                        if short.checked_add(long) != Some(reported) {
                            return Err(());
                        }
                        details.other.is_empty()
                    }
                    _ => false,
                }
            }
        };
        Ok((
            self.cached_tokens.filter(|_| input.is_some()),
            input.is_some()
                && self.cache_write_tokens != Some(None)
                && covers_ttl
                && self.other.is_empty(),
        ))
    }
}
#[derive(Default, Deserialize)]
struct OutputDetails {
    reasoning_tokens: Option<i64>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
#[derive(Deserialize)]
struct Usage<I> {
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    total_tokens: Option<i64>,
    input_tokens_details: Option<I>,
    output_tokens_details: Option<OutputDetails>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
#[derive(Deserialize)]
struct ChatUsage {
    prompt_tokens: Option<i64>,
    completion_tokens: Option<i64>,
    total_tokens: Option<i64>,
    prompt_tokens_details: Option<CompatibleInputDetails>,
    completion_tokens_details: Option<OutputDetails>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}

pub fn parse_resource_usage(body: &[u8]) -> ResourceUsage {
    parse_usage(
        body,
        false,
        |raw| serde_json::from_str(raw.get()),
        CompatibleInputDetails::coverage,
    )
}

pub(crate) fn parse_official_responses_usage(body: &[u8]) -> ResourceUsage {
    parse_usage(
        body,
        true,
        |raw| serde_json::from_str(raw.get()),
        InputDetails::official_coverage,
    )
}

pub(crate) fn parse_chat_resource_usage(body: &[u8]) -> ResourceUsage {
    let usage = parse_usage(
        body,
        false,
        |raw| {
            let chat: ChatUsage = serde_json::from_str(raw.get())?;
            Ok(Usage {
                input_tokens: chat.prompt_tokens,
                output_tokens: chat.completion_tokens,
                total_tokens: chat.total_tokens,
                input_tokens_details: chat.prompt_tokens_details,
                output_tokens_details: chat.completion_tokens_details,
                other: chat.other,
            })
        },
        CompatibleInputDetails::coverage,
    );
    match usage {
        ResourceUsage::Normalized(usage) => ResourceUsage::Normalized(usage.with_reported_total()),
        ResourceUsage::Invalid => ResourceUsage::Invalid,
    }
}

fn parse_usage<I: Default>(
    body: &[u8],
    official: bool,
    decode: impl FnOnce(&RawValue) -> serde_json::Result<Usage<I>>,
    cover_input: impl FnOnce(I, Option<i64>) -> Result<(Option<i64>, bool), ()>,
) -> ResourceUsage {
    let parsed = (|| {
        if body.len() > 2 * 1024 * 1024 {
            return Err(());
        }
        let envelope: Envelope<'_> = serde_json::from_slice(body).map_err(|_| ())?;
        let Some(raw) = envelope.usage else {
            return NormalizedUsage::resolve(Report::Missing, None, None).map_err(|_| ());
        };
        let usage = decode(raw).map_err(|_| ())?;
        let input = usage.input_tokens_details.unwrap_or_default();
        let output = usage.output_tokens_details.unwrap_or_default();
        if official && output.reasoning_tokens.is_some_and(|count| count < 0) {
            return Err(());
        }
        let (cached_tokens, covers_input) = cover_input(input, usage.input_tokens)?;
        let report = ReportedUsage::new(
            usage.input_tokens,
            usage.output_tokens,
            cached_tokens,
            output
                .reasoning_tokens
                .filter(|_| !official || usage.output_tokens.is_some()),
            usage.total_tokens,
        )
        .map_err(|_| ())?;
        let known_metadata = usage
            .other
            .keys()
            .all(|k| matches!(k.as_str(), "cost" | "cost_details" | "total_cost"));
        Ok(NormalizedUsage::resolve(Report::Valid(report), None, None)
            .map_err(|_| ())?
            .restrict_coverage(
                known_metadata && covers_input,
                known_metadata && output.other.is_empty(),
            ))
    })();
    match parsed {
        Ok(usage) => ResourceUsage::Normalized(usage),
        Err(()) => ResourceUsage::Invalid,
    }
}
pub(crate) fn validate_reported_reasoning(
    non_reasoning: bool,
    usage: ResourceUsage,
) -> Result<(), ResultFailure> {
    if non_reasoning
        && matches!(
            usage,
            ResourceUsage::Normalized(usage) if usage.reported()
                .and_then(|report| report.reasoning_output()).is_some_and(|tokens| tokens > 0)
        )
    {
        return Err(ResultFailure::Unsupported);
    }
    Ok(())
}

pub fn parse_responses_resource(body: &[u8]) -> ResourceResponse {
    let parsed = crate::response_contract::parse_responses_response(body);
    ResourceResponse {
        result: parsed.result,
        usage: parse_resource_usage(body),
    }
}

/// A byte-based approximation for completed text responses from compatible
/// providers. Reported counters take precedence. This is a usage observation,
/// never an upper bound or a measurement of missing provider-internal output.
pub(crate) fn estimate_missing_usage(
    usage: ResourceUsage,
    request_bytes: usize,
    output_bytes: usize,
) -> ResourceUsage {
    let reported = match usage {
        ResourceUsage::Normalized(known) => {
            let complete = known.with_reported_total();
            if complete.total().is_ok_and(|n| n.is_some()) {
                return ResourceUsage::Normalized(complete);
            }
            known.reported().map_or(Report::Missing, Report::Valid)
        }
        ResourceUsage::Invalid => Report::Missing,
    };
    let tokens = |bytes: usize| i64::try_from(bytes.div_ceil(4)).ok().filter(|n| *n > 0);
    let estimate = LocalCounts::new(tokens(request_bytes), tokens(output_bytes), true, true).ok();
    NormalizedUsage::resolve(reported, None, estimate)
        .map(ResourceUsage::Normalized)
        .unwrap_or(usage)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum OutputLimitBasis {
    Explicit,
    ConfirmedUsage,
}

impl OutputLimitBasis {
    pub(crate) fn value(self) -> &'static str {
        match self {
            Self::Explicit => "Explicit",
            Self::ConfirmedUsage => "ConfirmedUsage",
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "Explicit" => Some(Self::Explicit),
            "ConfirmedUsage" => Some(Self::ConfirmedUsage),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputLimitEvidence {
    pub(crate) basis: OutputLimitBasis,
    pub(crate) sent_limit: u32,
}

#[derive(Deserialize)]
struct IncompleteResponse<'a> {
    status: String,
    #[serde(borrow)]
    output: Vec<IncompleteItem<'a>>,
    incomplete_details: Option<IncompleteDetails>,
    max_output_tokens: Option<u32>,
    error: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct IncompleteDetails {
    reason: Option<String>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct IncompleteItem<'a> {
    #[serde(rename = "type")]
    kind: String,
    status: Option<String>,
    role: Option<String>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct ContentKind {
    #[serde(rename = "type")]
    kind: String,
}

pub(crate) fn output_limit_evidence(
    endpoint: crate::transport::ModelEndpoint,
    body: &[u8],
    usage: ResourceUsage,
    sent_limit: u32,
    confirmed_responses_contract: bool,
) -> Option<OutputLimitEvidence> {
    use crate::transport::ModelEndpoint;
    use mederium_domain::resources::usage::{Quantity, Source};

    if sent_limit == 0 || body.len() > 2 * 1024 * 1024 {
        return None;
    }
    let ResourceUsage::Normalized(usage) = usage else {
        return None;
    };
    let Quantity::Known {
        source: Source::Reported,
        ..
    } = usage.input()
    else {
        return None;
    };
    let Quantity::Known {
        tokens,
        source: Source::Reported,
    } = usage.output()
    else {
        return None;
    };
    let report = usage.reported()?;
    if tokens != i64::from(sent_limit) || report.reported_total().is_none() {
        return None;
    }
    let basis = match endpoint {
        ModelEndpoint::Responses => {
            let envelope: IncompleteResponse<'_> = serde_json::from_slice(body).ok()?;
            if envelope.status != "incomplete"
                || envelope.error.is_some()
                || envelope
                    .max_output_tokens
                    .is_some_and(|limit| limit != sent_limit)
                || envelope.output.len() > 8
                || envelope
                    .output
                    .iter()
                    .filter(|item| item.kind == "message")
                    .count()
                    > 1
                || !envelope.output.iter().all(supported_incomplete_item)
            {
                return None;
            }
            let reason = match envelope.incomplete_details {
                Some(details) if details.extra.is_empty() => details.reason,
                Some(_) => return None,
                None => None,
            };
            match reason.as_deref() {
                Some("max_output_tokens") => OutputLimitBasis::Explicit,
                None if confirmed_responses_contract => OutputLimitBasis::ConfirmedUsage,
                _ => return None,
            }
        }
        // The existing Chat adapter sends legacy max_tokens. Only consider a
        // verified length stop with zero reported reasoning and matching counts.
        ModelEndpoint::ChatCompletions if report.reasoning_output() == Some(0) => {
            let envelope: ChatTermination = serde_json::from_slice(body).ok()?;
            if envelope.error.is_some()
                || !matches!(envelope.choices.as_slice(), [choice] if choice.finish_reason == "length")
            {
                return None;
            }
            OutputLimitBasis::Explicit
        }
        _ => return None,
    };
    Some(OutputLimitEvidence { basis, sent_limit })
}

#[derive(Deserialize)]
struct ChatTermination {
    choices: Vec<ChatFinishReason>,
    error: Option<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct ChatFinishReason {
    finish_reason: String,
}

fn supported_incomplete_item(item: &IncompleteItem<'_>) -> bool {
    if !matches!(
        item.status.as_deref(),
        None | Some("completed" | "incomplete")
    ) {
        return false;
    }
    match item.kind.as_str() {
        "reasoning" => true,
        "message" if item.role.as_deref() == Some("assistant") => {
            item.content.is_some_and(|content| {
                serde_json::from_str::<Vec<ContentKind>>(content.get()).is_ok_and(|parts| {
                    parts.len() <= 1 && parts.iter().all(|part| part.kind == "output_text")
                })
            })
        }
        _ => false,
    }
}

#[cfg(test)]
mod output_limit_tests {
    use super::*;
    use crate::transport::ModelEndpoint::Responses;
    use serde_json::json;

    #[test]
    fn compatible_cache_details_match_pre_official_contract() {
        let cases = [
            ("omit", None),
            ("null", Some("null")),
            (
                "zero details",
                Some(r#"{"ttl_30m_tokens":0,"ttl_12h_tokens":0}"#),
            ),
            (
                "positive details",
                Some(r#"{"ttl_30m_tokens":10,"ttl_12h_tokens":0}"#),
            ),
            ("partial details", Some(r#"{"ttl_30m_tokens":0}"#)),
            (
                "unknown detail",
                Some(r#"{"ttl_30m_tokens":0,"ttl_12h_tokens":0,"extra_tokens":0}"#),
            ),
            ("out of range", Some("1e400")),
        ];
        for writes in [None, Some("null"), Some("0"), Some("10")] {
            for (label, ttl) in cases {
                let mut details = r#""cached_tokens":4"#.to_string();
                if let Some(writes) = writes {
                    details += &format!(r#","cache_write_tokens":{writes}"#);
                }
                if let Some(ttl) = ttl {
                    details += &format!(r#","cache_write_tokens_details":{ttl}"#);
                }
                for chat in [false, true] {
                    let (input, output) = if chat {
                        ("prompt_tokens", "completion_tokens")
                    } else {
                        ("input_tokens", "output_tokens")
                    };
                    let parser = if chat {
                        parse_chat_resource_usage
                    } else {
                        parse_resource_usage
                    };
                    // Without a reported total, Chat cannot mask coverage differences.
                    let body = format!(
                        r#"{{"usage":{{"{input}":100,"{output}":20,"{input}_details":{{{details}}}}}}}"#
                    );
                    let status = match parser(body.as_bytes()) {
                        ResourceUsage::Normalized(usage) => usage.total().unwrap(),
                        ResourceUsage::Invalid => {
                            assert_eq!(label, "out of range", "{body}");
                            continue;
                        }
                    };
                    assert_ne!(label, "out of range", "{body}");
                    let covered = match label {
                        "omit" | "null" => writes != Some("10"),
                        "zero details" => writes == Some("0"),
                        _ => false,
                    };
                    assert_eq!(status, covered.then_some(120), "{body}");
                }
            }
        }
        for (parser, input, output) in [
            (
                parse_resource_usage as fn(&[u8]) -> ResourceUsage,
                "input_tokens",
                "output_tokens",
            ),
            (
                parse_chat_resource_usage,
                "prompt_tokens",
                "completion_tokens",
            ),
        ] {
            let body = format!(
                r#"{{"usage":{{"{input}":100,"{output}":20,"{input}_details":{{"unknown_tokens":0}}}}}}"#
            );
            let ResourceUsage::Normalized(usage) = parser(body.as_bytes()) else {
                panic!("{body}")
            };
            assert_eq!(usage.total().unwrap(), None, "{body}");
        }
    }

    #[test]
    fn chat_legacy_limit_requires_length_and_zero_reasoning() {
        use crate::transport::ModelEndpoint::ChatCompletions;
        for (finish, reasoning, total, expected) in [
            ("length", Some(0), 110, Some(OutputLimitBasis::Explicit)),
            ("length", None, 110, None),
            ("length", Some(100), 110, None),
            ("length", Some(0), 120, None),
            ("stop", Some(0), 110, None),
            ("content_filter", Some(0), 110, None),
        ] {
            let bytes = serde_json::to_vec(&json!({
                "choices":[{"index":0,"finish_reason":finish,
                            "message":{"role":"assistant","content":"private"}}],
                "usage":{"prompt_tokens":10,"completion_tokens":100,"total_tokens":total,
                         "completion_tokens_details":{"reasoning_tokens":reasoning}}
            }))
            .unwrap();
            assert_eq!(
                output_limit_evidence(
                    ChatCompletions,
                    &bytes,
                    parse_chat_resource_usage(&bytes),
                    100,
                    false
                )
                .map(|evidence| evidence.basis),
                expected
            );
        }
    }

    #[test]
    fn malformed_coverage_and_estimates_cannot_authorize_correction() {
        let base = json!({
            "status":"incomplete","output":[],
            "incomplete_details":{"reason":"max_output_tokens"},
            "usage":{"input_tokens":10,"output_tokens":100,"total_tokens":110,
                     "output_tokens_details":{"reasoning_tokens":70}}
        });
        for (key, value) in [
            ("error", json!({"message":"private"})),
            (
                "incomplete_details",
                json!({"reason":"max_output_tokens","alternate":"content_filter"}),
            ),
            (
                "output",
                json!([{"type":"message","role":"assistant","content":[{"type":"refusal"}]}]),
            ),
            (
                "usage",
                json!({"input_tokens":10,"output_tokens":100,"total_tokens":180,
                             "output_tokens_details":{"reasoning_tokens":70}}),
            ),
            (
                "usage",
                json!({"input_tokens":10,"output_tokens":100,"total_tokens":110,
                             "output_tokens_details":{"unknown_tokens":1}}),
            ),
        ] {
            let mut response = base.clone();
            response[key] = value;
            let bytes = serde_json::to_vec(&response).unwrap();
            assert_eq!(
                output_limit_evidence(Responses, &bytes, parse_resource_usage(&bytes), 100, true),
                None
            );
        }
        let bytes = serde_json::to_vec(&base).unwrap();
        let estimated = estimate_missing_usage(ResourceUsage::Invalid, 40, 400);
        assert_eq!(
            output_limit_evidence(Responses, &bytes, estimated, 100, true),
            None
        );
    }

    #[test]
    fn only_protocol_and_reported_limit_evidence_qualify() {
        for (status, reason, output, reasoning, confirmed, expected) in [
            (
                "incomplete",
                Some("max_output_tokens"),
                100,
                100,
                false,
                Some(OutputLimitBasis::Explicit),
            ),
            (
                "incomplete",
                None,
                100,
                100,
                true,
                Some(OutputLimitBasis::ConfirmedUsage),
            ),
            ("incomplete", None, 100, 100, false, None),
            ("incomplete", Some("content_filter"), 100, 100, true, None),
            ("incomplete", Some("max_output_tokens"), 99, 99, true, None),
            (
                "incomplete",
                Some("max_output_tokens"),
                100,
                101,
                true,
                None,
            ),
            ("completed", Some("max_output_tokens"), 100, 100, true, None),
        ] {
            let mut response = json!({
                "status": status, "output":[{"type":"reasoning"}],
                "usage":{"input_tokens":10,"output_tokens":output,"total_tokens":10+output,
                    "output_tokens_details":{"reasoning_tokens":reasoning}}
            });
            if let Some(reason) = reason {
                response["incomplete_details"] = json!({"reason":reason});
            }
            let bytes = serde_json::to_vec(&response).unwrap();
            assert_eq!(
                output_limit_evidence(
                    Responses,
                    &bytes,
                    parse_resource_usage(&bytes),
                    100,
                    confirmed
                )
                .map(|evidence| evidence.basis),
                expected,
                "{response}"
            );
        }
    }
}

#[cfg(test)]
mod official_usage_shape_tests {
    use super::*;

    #[test]
    fn official_responses_cache_counts_validate_before_world_total() {
        use serde_json::json;
        let check = |input: Value, expected: Option<Option<i64>>| {
            let data = json!({"usage":{"input_tokens":100,"output_tokens":20,"total_tokens":120,
                "input_tokens_details":input,"output_tokens_details":{"reasoning_tokens":10}}});
            let parsed = parse_official_responses_usage(&serde_json::to_vec(&data).unwrap());
            match (parsed, expected) {
                (ResourceUsage::Normalized(usage), Some(total)) => {
                    assert_eq!(usage.total().unwrap(), total)
                }
                (ResourceUsage::Invalid, None) => (),
                _ => panic!("wrong settlement classification for {data}"),
            }
        };
        check(json!({}), Some(Some(120)));
        check(
            json!({"cache_write_tokens":60,"cached_tokens":40}),
            Some(Some(120)),
        );
        check(
            json!({"cache_write_tokens":0,"cache_write_tokens_details":null}),
            Some(Some(120)),
        );
        check(
            json!({"cache_write_tokens":60,"cache_write_tokens_details":null}),
            Some(None),
        );
        check(json!({"cache_write_tokens":null}), Some(None));
        check(
            json!({"cache_write_tokens":60,"cache_write_tokens_details":{"ttl_30m_tokens":60}}),
            Some(None),
        );
        check(
            json!({"cache_write_tokens_details":{"ttl_30m_tokens":60,"ttl_12h_tokens":0}}),
            Some(None),
        );
        check(
            json!({"cache_write_tokens":60,"extra_tokens":1}),
            Some(None),
        );
        check(json!({"cache_write_tokens":60,"cached_tokens":41}), None);
        check(
            json!({"cache_write_tokens":60,"cache_write_tokens_details":{"ttl_30m_tokens":50,"ttl_12h_tokens":1}}),
            None,
        );
        check(
            json!({"cache_write_tokens":0,"cache_write_tokens_details":{"ttl_30m_tokens":-1,"ttl_12h_tokens":1}}),
            None,
        );
        check(
            json!({"cache_write_tokens":i64::MAX,"cached_tokens":1}),
            None,
        );
    }
}
