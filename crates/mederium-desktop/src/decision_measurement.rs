//! Offline diagnostics over one bounded response. The schema contains only
//! fixed codes and reported quantities.
use crate::{
    resource_decision_contract::{validate_native_decision, DecisionFailure},
    resource_ledger::ResourceUsage,
    resource_model::ReasoningMode,
    resource_response::validate_reported_reasoning,
    response_contract::ResultFailure,
    transport::{
        check_response_headers, TransportFailure, TransportResponse, NATIVE_RESPONSE_BODY_LIMIT,
    },
};
use mederium_domain::resources::activity::{Activity, ActivityKind};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::io::{BufRead, BufReader, Read};
use zeroize::Zeroizing;

const METADATA_LIMIT: usize = 2048;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata<'a> {
    http_status: u16,
    max_output_tokens: u32,
    reasoning_mode: ReasoningMode,
    #[serde(borrow)]
    current_activity: &'a RawValue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CurrentActivity {
    text: String,
    kind: String,
}

#[derive(Default, Deserialize)]
struct ResponseLabels<'a> {
    #[serde(borrow)]
    status: Option<&'a RawValue>,
    #[serde(borrow)]
    incomplete_details: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct IncompleteDetails<'a> {
    #[serde(borrow)]
    reason: Option<&'a RawValue>,
}

fn response_status(raw: Option<&RawValue>) -> &'static str {
    match raw.map(|value| serde_json::from_str::<String>(value.get()).ok()) {
        Some(Some(status)) => match status.as_str() {
            "completed" => "completed",
            "incomplete" => "incomplete",
            "failed" => "failed",
            "cancelled" => "cancelled",
            "queued" => "queued",
            "in_progress" => "in_progress",
            _ => "unknown",
        },
        Some(None) => "unknown",
        None => "missing",
    }
}

fn incomplete_reason(raw: Option<&RawValue>) -> Option<&'static str> {
    raw.map(|details| {
        let reason = serde_json::from_str::<IncompleteDetails<'_>>(details.get())
            .ok()
            .and_then(|details| details.reason);
        let reason = reason.and_then(|value| serde_json::from_str::<String>(value.get()).ok());
        match reason.as_deref() {
            Some("max_output_tokens") => "max_output_tokens",
            Some("content_filter") => "content_filter",
            _ => "unknown",
        }
    })
}

fn failure_code(failure: ResultFailure) -> &'static str {
    match failure {
        ResultFailure::PurposeContract => "purpose_contract",
        ResultFailure::DecisionContract(_) => "decision_contract",
        ResultFailure::MemoryTraitContract(_) => "memory_trait_contract",
        ResultFailure::Missing => "missing",
        ResultFailure::CredentialEcho => "credential_echo",
        ResultFailure::HttpStatus => "http_status",
        ResultFailure::ContextLengthExceeded => "context_length_exceeded",
        ResultFailure::Malformed => "malformed",
        ResultFailure::Truncated => "truncated",
        ResultFailure::OutputTokenLimitReached(_) => "output_token_limit_reached",
        ResultFailure::ToolRequested => "tool_requested",
        ResultFailure::Refused => "refused",
        ResultFailure::Empty => "empty",
        ResultFailure::Unsupported => "unsupported",
    }
}

#[derive(Serialize)]
struct DecisionObservation {
    result: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<DecisionFailure>,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum UsageObservation {
    Unavailable,
    Missing,
    Invalid,
    Reported {
        input: Option<i64>,
        output: Option<i64>,
        cached_input: Option<i64>,
        reasoning_output: Option<i64>,
        reported_total: Option<i64>,
    },
}

impl From<ResourceUsage> for UsageObservation {
    fn from(usage: ResourceUsage) -> Self {
        let ResourceUsage::Normalized(normalized) = usage else {
            return Self::Invalid;
        };
        match normalized.reported() {
            None => Self::Missing,
            Some(report) => Self::Reported {
                input: report.input(),
                output: report.output(),
                cached_input: report.cached_input(),
                reasoning_output: report.reasoning_output(),
                reported_total: report.reported_total(),
            },
        }
    }
}

#[derive(Serialize)]
struct Observation {
    http_status: u16,
    transport: &'static str,
    response_status: &'static str,
    incomplete_reason: Option<&'static str>,
    extraction: Option<&'static str>,
    decision: Option<DecisionObservation>,
    usage: UsageObservation,
}

/// Read one metadata line followed by the exact provider response bytes.
/// Invalid input is reported by the caller using a constant error message.
pub fn inspect(input: impl Read) -> Option<impl Serialize> {
    let mut reader = BufReader::new(input);
    let mut header = Zeroizing::new(Vec::new());
    reader
        .by_ref()
        .take((METADATA_LIMIT + 1) as u64)
        .read_until(b'\n', &mut header)
        .ok()?;
    if header.pop() != Some(b'\n') {
        return None;
    }
    let metadata: Metadata<'_> = serde_json::from_slice(&header).ok()?;
    if !(100..=599).contains(&metadata.http_status) || metadata.max_output_tokens == 0 {
        return None;
    }
    let current =
        match serde_json::from_str::<Option<CurrentActivity>>(metadata.current_activity.get())
            .ok()?
        {
            Some(current) => {
                Some(Activity::new(current.text, ActivityKind::parse(&current.kind).ok()?).ok()?)
            }
            None => None,
        };
    let Metadata {
        http_status,
        max_output_tokens,
        reasoning_mode,
        ..
    } = metadata;
    let http = reqwest::StatusCode::from_u16(http_status).ok()?;
    let rejected = |transport| Observation {
        http_status,
        transport,
        response_status: "unavailable",
        incomplete_reason: None,
        extraction: None,
        decision: None,
        usage: UsageObservation::Unavailable,
    };
    if check_response_headers(http, None, NATIVE_RESPONSE_BODY_LIMIT)
        == Err(TransportFailure::Redirect)
    {
        return Some(rejected("redirect"));
    }
    let mut body = Zeroizing::new(Vec::new());
    reader
        .take((NATIVE_RESPONSE_BODY_LIMIT + 1) as u64)
        .read_to_end(&mut body)
        .ok()?;
    if check_response_headers(http, Some(body.len() as u64), NATIVE_RESPONSE_BODY_LIMIT)
        == Err(TransportFailure::BodyTooLarge)
    {
        return Some(rejected("body_too_large"));
    }
    let (status, reason) = serde_json::from_slice::<ResponseLabels<'_>>(&body)
        .map(|labels| {
            (
                response_status(labels.status),
                incomplete_reason(labels.incomplete_details),
            )
        })
        .unwrap_or(("unavailable", None));
    let response =
        TransportResponse::offline_compatible_responses(http_status, std::mem::take(&mut *body));
    // The compatible route has no confirmed reasoning/output coverage. Keep the
    // production HTTP and explicit truncation classification, without estimates.
    let parsed = response.resource_contract(Some((max_output_tokens, false)));
    let (extraction, decision) = match parsed.result {
        Ok(text) => {
            let text = Zeroizing::new(text);
            let result = match validate_reported_reasoning(
                reasoning_mode == ReasoningMode::NonReasoning,
                parsed.usage,
            )
            .and_then(|()| validate_native_decision(&text, current.as_ref()))
            {
                Ok(_) => DecisionObservation {
                    result: "accepted",
                    detail: None,
                },
                Err(failure) => DecisionObservation {
                    result: failure_code(failure),
                    detail: match failure {
                        ResultFailure::DecisionContract(detail) => Some(detail),
                        _ => None,
                    },
                },
            };
            ("accepted", Some(result))
        }
        Err(failure) => (failure_code(failure), None),
    };
    Some(Observation {
        http_status,
        transport: "accepted",
        response_status: status,
        incomplete_reason: reason,
        extraction: Some(extraction),
        decision,
        usage: parsed.usage.into(),
    })
}
