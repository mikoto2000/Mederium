//! Native Chat Completions parsing; raw provider content is never serialized.
use mederium_domain::budget::TokenUsage;
use serde::Deserialize;
use serde_json::{value::RawValue, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultFailure {
    PurposeContract,
    DecisionContract(crate::resource_decision_contract::DecisionFailure),
    MemoryTraitContract(crate::memory_trait_contract::AssessmentFailure),
    Missing,
    CredentialEcho,
    HttpStatus,
    ContextLengthExceeded,
    Malformed,
    Truncated,
    OutputTokenLimitReached(crate::resource_response::OutputLimitEvidence),
    ToolRequested,
    Refused,
    Empty,
    Unsupported,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageEvidence {
    Missing,
    Invalid,
    Complete(TokenUsage),
}
/// Fixed booleans only: never provider field names, values, text or identifiers.
#[derive(Clone, Copy, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingRejection {
    pub unknown_usage: bool,
    pub service_tier: bool,
    pub output: bool,
    pub malformed: bool,
}
pub struct ParsedResponse {
    pub reported_fee_nano_usd: Option<i64>,
    pub result: Result<String, ResultFailure>,
    pub usage: UsageEvidence,
    /// Token counters alone cannot price unsupported billed components.
    pub unsupported_billing: bool,
    pub billing_rejection: BillingRejection,
}
// RawValue preserves lexical numbers and duplicate fields until the relevant
// typed contract is checked. A malformed choice must not erase valid usage.
#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    choices: Option<&'a RawValue>,
    #[serde(borrow)]
    usage: Option<&'a RawValue>,
}
#[derive(Deserialize)]
struct Choice {
    index: i64,
    message: Message,
    finish_reason: Option<String>,
}
#[derive(Deserialize)]
struct Message {
    role: String,
    content: Option<String>,
    tool_calls: Option<Value>,
    function_call: Option<Value>,
    refusal: Option<Value>,
    audio: Option<Value>,
}
#[derive(Default, Deserialize)]
struct InputDetails {
    cached_tokens: Option<i64>,
    #[serde(default, deserialize_with = "present_owned_raw")]
    cache_write_tokens: Option<Box<RawValue>>,
    #[serde(default, deserialize_with = "present_owned_raw")]
    cache_write_tokens_details: Option<Box<RawValue>>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
fn present_owned_raw<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Box<RawValue>>, D::Error> {
    Box::<RawValue>::deserialize(d).map(Some)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CacheWriteDetails {
    ttl_12h_tokens: i64,
    ttl_30m_tokens: i64,
}
impl InputDetails {
    fn cache_writes_supported(&self, responses: bool) -> bool {
        match (&self.cache_write_tokens, &self.cache_write_tokens_details) {
            (None, None) => true,
            (Some(count), details)
                if responses && matches!(serde_json::from_str::<i64>(count.get()), Ok(0)) =>
            {
                details.as_ref().is_none_or(|details| {
                    details.get().trim() == "null"
                        || serde_json::from_str::<CacheWriteDetails>(details.get())
                            .is_ok_and(|v| v.ttl_12h_tokens == 0 && v.ttl_30m_tokens == 0)
                })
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
    prompt_tokens: Option<i64>,
    completion_tokens: Option<i64>,
    total_tokens: Option<i64>,
    prompt_tokens_details: Option<InputDetails>,
    completion_tokens_details: Option<OutputDetails>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}

fn result(raw: Option<&RawValue>) -> Result<String, ResultFailure> {
    let choices: Vec<Choice> = serde_json::from_str(raw.ok_or(ResultFailure::Malformed)?.get())
        .map_err(|_| ResultFailure::Malformed)?;
    if choices.len() != 1 || choices[0].index != 0 {
        return Err(ResultFailure::Malformed);
    }
    let choice = choices.into_iter().next().ok_or(ResultFailure::Malformed)?;
    let message = choice.message;
    if message.role != "assistant" || message.audio.is_some() {
        return Err(ResultFailure::Unsupported);
    }
    if message
        .tool_calls
        .as_ref()
        .is_some_and(|v| v.as_array().is_none_or(|a| !a.is_empty()))
        || message.function_call.is_some()
    {
        return Err(ResultFailure::ToolRequested);
    }
    if message
        .refusal
        .as_ref()
        .is_some_and(|v| v.as_str().is_none_or(|s| !s.is_empty()))
    {
        return Err(ResultFailure::Refused);
    }
    match choice.finish_reason.as_deref() {
        Some("stop") => {}
        Some("length") => return Err(ResultFailure::Truncated),
        Some("tool_calls" | "function_call") => return Err(ResultFailure::ToolRequested),
        Some("content_filter") => return Err(ResultFailure::Refused),
        _ => return Err(ResultFailure::Unsupported),
    }
    let text = message.content.ok_or(ResultFailure::Empty)?;
    if text.trim().is_empty() {
        return Err(ResultFailure::Empty);
    }
    Ok(text)
}

fn usage(raw: Option<&RawValue>) -> (UsageEvidence, bool) {
    let Some(raw) = raw else {
        return (UsageEvidence::Missing, false);
    };
    let Ok(usage) = serde_json::from_str::<Usage>(raw.get()) else {
        return (UsageEvidence::Invalid, true);
    };
    usage_evidence(usage, false)
}
fn usage_evidence(usage: Usage, responses: bool) -> (UsageEvidence, bool) {
    let input_details = usage.prompt_tokens_details.unwrap_or_default();
    let output_details = usage.completion_tokens_details.unwrap_or_default();
    // Unknown quantities (including paid cache writes, audio and direct cost)
    // cannot be priced with the current text-token tariff. Preserve the known
    // counters separately; do not assume unknown fields are free or subsets.
    let unsupported = !usage.other.is_empty()
        || !input_details.other.is_empty()
        || !input_details.cache_writes_supported(responses)
        || !output_details.other.is_empty();
    let (Some(input), Some(output)) = (usage.prompt_tokens, usage.completion_tokens) else {
        return (UsageEvidence::Missing, unsupported);
    };
    let Ok(tokens) = TokenUsage::new(
        input,
        output,
        input_details.cached_tokens,
        output_details.reasoning_tokens,
    ) else {
        return (UsageEvidence::Invalid, unsupported);
    };
    let Ok(total) = tokens.total_tokens() else {
        return (UsageEvidence::Invalid, unsupported);
    };
    if usage.total_tokens.is_some_and(|reported| reported != total) {
        return (UsageEvidence::Invalid, unsupported);
    }
    (UsageEvidence::Complete(tokens), unsupported)
}

/// A strict, non-streaming text Chat Completions contract, not a claim of
/// compatibility with every provider/model. The transport must independently
/// enforce its body/deadline limits and filter credential echoes before use.
/// Neither this type nor raw provider errors have a Serialize/Debug surface.
pub fn parse_chat_response(body: &[u8]) -> ParsedResponse {
    let parsed = (body.len() <= 2 * 1024 * 1024)
        .then(|| serde_json::from_slice::<Envelope<'_>>(body).ok())
        .flatten();
    let Some(envelope) = parsed else {
        return ParsedResponse {
            reported_fee_nano_usd: None,
            result: Err(ResultFailure::Malformed),
            usage: UsageEvidence::Invalid,
            unsupported_billing: true,
            billing_rejection: BillingRejection {
                malformed: true,
                ..Default::default()
            },
        };
    };
    let (usage, unsupported_billing) = usage(envelope.usage);
    let result = result(envelope.choices);
    let billing_rejection = BillingRejection {
        unknown_usage: unsupported_billing,
        output: result == Err(ResultFailure::Unsupported),
        ..Default::default()
    };
    let unsupported_billing = unsupported_billing || billing_rejection.output;
    ParsedResponse {
        reported_fee_nano_usd: None,
        result,
        usage,
        unsupported_billing,
        billing_rejection,
    }
}

#[derive(Deserialize)]
struct ResponsesEnvelope<'a> {
    #[serde(borrow)]
    status: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "present_raw")]
    service_tier: Option<&'a RawValue>,
    #[serde(borrow)]
    output: Option<&'a RawValue>,
    #[serde(borrow)]
    usage: Option<&'a RawValue>,
}
// Unlike an absent field, an explicit null tier is observed but unverified.
fn present_raw<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<&'de RawValue>, D::Error> {
    <&'de RawValue>::deserialize(d).map(Some)
}
#[derive(Deserialize)]
struct ResponsesUsage {
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    total_tokens: Option<i64>,
    input_tokens_details: Option<InputDetails>,
    output_tokens_details: Option<OutputDetails>,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
#[derive(Deserialize)]
struct ResponseItem<'a> {
    #[serde(rename = "type")]
    kind: String,
    status: Option<String>,
    role: Option<String>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}
#[derive(Deserialize)]
struct ResponseContent {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}
fn responses_result(status: Option<&str>, raw: Option<&RawValue>) -> Result<String, ResultFailure> {
    match status {
        Some("completed") => {}
        Some("incomplete") => return Err(ResultFailure::Truncated),
        Some("failed" | "cancelled") => return Err(ResultFailure::Missing),
        _ => return Err(ResultFailure::Unsupported),
    }
    let items: Vec<ResponseItem<'_>> =
        serde_json::from_str(raw.ok_or(ResultFailure::Missing)?.get())
            .map_err(|_| ResultFailure::Malformed)?;
    if items.is_empty() || items.len() > 8 {
        return Err(ResultFailure::Malformed);
    }
    let mut message = None;
    for item in items {
        match item.kind.as_str() {
            "reasoning" => continue,
            "message" => {}
            "function_call" | "custom_tool_call" => return Err(ResultFailure::ToolRequested),
            _ => return Err(ResultFailure::Unsupported),
        }
        if message.is_some() || item.role.as_deref() != Some("assistant") {
            return Err(ResultFailure::Unsupported);
        }
        if item.status.as_deref() != Some("completed") {
            return Err(ResultFailure::Truncated);
        }
        let contents: Vec<ResponseContent> =
            serde_json::from_str(item.content.ok_or(ResultFailure::Empty)?.get())
                .map_err(|_| ResultFailure::Malformed)?;
        if contents.len() != 1 {
            return Err(ResultFailure::Unsupported);
        }
        let content = contents.into_iter().next().ok_or(ResultFailure::Empty)?;
        if content.kind == "refusal" {
            return Err(ResultFailure::Refused);
        }
        if content.kind != "output_text" {
            return Err(ResultFailure::Unsupported);
        }
        let text = content.text.ok_or(ResultFailure::Empty)?;
        if text.trim().is_empty() {
            return Err(ResultFailure::Empty);
        }
        message = Some(text);
    }
    message.ok_or(ResultFailure::Missing)
}
/// Responses text only. Reasoning text, tools, annotations, provider IDs and
/// raw errors are not returned. Numeric usage is independent of output status.
/// This parser alone does not certify an input count or authorize a request.
pub fn parse_responses_response(body: &[u8]) -> ParsedResponse {
    let envelope = (body.len() <= 2 * 1024 * 1024)
        .then(|| serde_json::from_slice::<ResponsesEnvelope<'_>>(body).ok())
        .flatten();
    let Some(envelope) = envelope else {
        return ParsedResponse {
            reported_fee_nano_usd: None,
            result: Err(ResultFailure::Malformed),
            usage: UsageEvidence::Invalid,
            unsupported_billing: true,
            billing_rejection: BillingRejection {
                malformed: true,
                ..Default::default()
            },
        };
    };
    let (usage, unsupported) = match envelope.usage {
        None => (UsageEvidence::Missing, false),
        Some(raw) => match serde_json::from_str::<ResponsesUsage>(raw.get()) {
            Ok(v) => usage_evidence(
                Usage {
                    prompt_tokens: v.input_tokens,
                    completion_tokens: v.output_tokens,
                    total_tokens: v.total_tokens,
                    prompt_tokens_details: v.input_tokens_details,
                    completion_tokens_details: v.output_tokens_details,
                    other: v.other,
                },
                true,
            ),
            Err(_) => (UsageEvidence::Invalid, true),
        },
    };
    let status = envelope
        .status
        .and_then(|raw| serde_json::from_str::<String>(raw.get()).ok());
    let result = responses_result(status.as_deref(), envelope.output);
    // A service-tier change or an unsupported output may introduce prices or
    // billed components not represented by this text-token tariff.
    let billing_rejection = BillingRejection {
        unknown_usage: unsupported,
        service_tier: envelope.service_tier.is_some_and(|raw| {
            serde_json::from_str::<String>(raw.get()).ok().as_deref() != Some("default")
        }),
        output: result == Err(ResultFailure::Unsupported),
        malformed: false,
    };
    let unsupported_billing = billing_rejection.unknown_usage
        || billing_rejection.service_tier
        || billing_rejection.output;
    ParsedResponse {
        reported_fee_nano_usd: None,
        result,
        usage,
        unsupported_billing,
        billing_rejection,
    }
}

/// OpenRouter's usage.cost is a reported fee, not a safe preflight maximum.
/// Credit USD reporting: official usage-accounting documentation. Only exact
/// nonnegative nanoUSD decimals are accepted; no float or guessed conversion.
pub fn parse_openrouter_response(body: &[u8]) -> ParsedResponse {
    let mut parsed = parse_chat_response(body);
    let Ok(envelope) = serde_json::from_slice::<Envelope<'_>>(body) else {
        return parsed;
    };
    let Some(raw) = envelope.usage else {
        return parsed;
    };
    #[derive(Deserialize)]
    struct Report<'a> {
        #[serde(borrow)]
        cost: Option<&'a RawValue>,
    }
    if let Ok(report) = serde_json::from_str::<Report<'_>>(raw.get()) {
        if let Some(cost) = report.cost {
            if let Some(amount) = reported_decimal_nano(cost.get()) {
                if let Ok(mut v) = serde_json::from_str::<Usage>(raw.get()) {
                    v.other.remove("cost");
                    v.other.remove("cost_details");
                    match v.other.remove("is_byok") {
                        None | Some(Value::Bool(false)) => {}
                        // External provider fees cannot be inferred from router credits.
                        _ => return parsed,
                    }
                    let (usage, unsupported) = usage_evidence(v, false);
                    parsed.usage = usage;
                    parsed.billing_rejection.unknown_usage = unsupported;
                    parsed.unsupported_billing = unsupported || parsed.billing_rejection.output;
                    parsed.reported_fee_nano_usd = Some(amount);
                }
            }
        }
    }
    parsed
}

// JSON's lexical decimal/exponent form is converted with integer arithmetic.
// Sub-nano values that cannot be represented exactly remain Unknown, not 0.
fn reported_decimal_nano(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    let (mantissa, exponent) = match raw.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (raw, 0),
    };
    if mantissa.starts_with('-') || mantissa.starts_with('"') {
        return None;
    }
    let fraction = mantissa.split_once('.').map_or(0, |(_, f)| f.len());
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let value = digits.parse::<i128>().ok()?;
    let shift = 9i32
        .checked_add(exponent)?
        .checked_sub(i32::try_from(fraction).ok()?)?;
    let value = if shift >= 0 {
        value.checked_mul(10i128.checked_pow(u32::try_from(shift).ok()?)?)?
    } else {
        let divisor = 10i128.checked_pow(shift.checked_neg()?.try_into().ok()?)?;
        if value % divisor != 0 {
            return None;
        }
        value / divisor
    };
    i64::try_from(value).ok()
}
