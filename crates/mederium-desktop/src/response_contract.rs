//! Native Chat Completions parsing; raw provider content is never serialized.
use mederium_domain::budget::TokenUsage;
use serde::Deserialize;
use serde_json::{value::RawValue, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultFailure {
    PurposeContract,
    Missing,
    CredentialEcho,
    HttpStatus,
    Malformed,
    Truncated,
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
pub struct ParsedResponse {
    pub result: Result<String, ResultFailure>,
    pub usage: UsageEvidence,
    /// Token counters alone cannot price unsupported billed components.
    pub unsupported_billing: bool,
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
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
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
    let input_details = usage.prompt_tokens_details.unwrap_or_default();
    let output_details = usage.completion_tokens_details.unwrap_or_default();
    // Unknown quantities (including paid cache writes, audio and direct cost)
    // cannot be priced with the current text-token tariff. Preserve the known
    // counters separately; do not assume unknown fields are free or subsets.
    let unsupported = !usage.other.is_empty()
        || !input_details.other.is_empty()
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
            result: Err(ResultFailure::Malformed),
            usage: UsageEvidence::Invalid,
            unsupported_billing: true,
        };
    };
    let (usage, unsupported_billing) = usage(envelope.usage);
    let result = result(envelope.choices);
    let unsupported_billing = unsupported_billing || result == Err(ResultFailure::Unsupported);
    ParsedResponse {
        result,
        usage,
        unsupported_billing,
    }
}
