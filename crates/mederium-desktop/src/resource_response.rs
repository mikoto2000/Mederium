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
    cache_write_tokens: Option<i64>,
    cache_write_tokens_details: Option<Value>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
impl InputDetails {
    fn covered(&self) -> bool {
        self.other.is_empty()
            && match (self.cache_write_tokens, &self.cache_write_tokens_details) {
                (None, None) | (Some(0), None) => true,
                (Some(0), Some(Value::Null)) => true,
                (Some(0), Some(Value::Object(fields))) => {
                    fields.len() == 2
                        && fields.get("ttl_12h_tokens").and_then(Value::as_i64) == Some(0)
                        && fields.get("ttl_30m_tokens").and_then(Value::as_i64) == Some(0)
                }
                _ => false,
            }
    }
}
#[derive(Default, Deserialize)]
struct OutputDetails {
    reasoning_tokens: Option<i64>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
#[derive(Deserialize)]
struct Usage {
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    total_tokens: Option<i64>,
    input_tokens_details: Option<InputDetails>,
    output_tokens_details: Option<OutputDetails>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
#[derive(Deserialize)]
struct ChatUsage {
    prompt_tokens: Option<i64>,
    completion_tokens: Option<i64>,
    total_tokens: Option<i64>,
    prompt_tokens_details: Option<InputDetails>,
    completion_tokens_details: Option<OutputDetails>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}

pub fn parse_resource_usage(body: &[u8]) -> ResourceUsage {
    parse_usage(body, |raw| serde_json::from_str(raw.get()))
}

pub(crate) fn parse_chat_resource_usage(body: &[u8]) -> ResourceUsage {
    let usage = parse_usage(body, |raw| {
        let chat: ChatUsage = serde_json::from_str(raw.get())?;
        Ok(Usage {
            input_tokens: chat.prompt_tokens,
            output_tokens: chat.completion_tokens,
            total_tokens: chat.total_tokens,
            input_tokens_details: chat.prompt_tokens_details,
            output_tokens_details: chat.completion_tokens_details,
            other: chat.other,
        })
    });
    match usage {
        ResourceUsage::Normalized(usage) => ResourceUsage::Normalized(usage.with_reported_total()),
        ResourceUsage::Invalid => ResourceUsage::Invalid,
    }
}

fn parse_usage(
    body: &[u8],
    decode: impl FnOnce(&RawValue) -> serde_json::Result<Usage>,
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
        if input.cache_write_tokens.is_some_and(|n| n < 0) {
            return Err(());
        }
        let report = ReportedUsage::new(
            usage.input_tokens,
            usage.output_tokens,
            input.cached_tokens,
            output.reasoning_tokens,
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
                known_metadata && input.covered(),
                known_metadata && output.other.is_empty(),
            ))
    })();
    match parsed {
        Ok(usage) => ResourceUsage::Normalized(usage),
        Err(()) => ResourceUsage::Invalid,
    }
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
