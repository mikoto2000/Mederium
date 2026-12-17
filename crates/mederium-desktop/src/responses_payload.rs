//! Immutable text-only pair; not a reservation or a dispatch authorization.
use crate::resource_model::ReasoningMode;
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use zeroize::Zeroizing;

const MAX_BODY: usize = 1024 * 1024;

/// No Clone/Serialize/Deserialize/Debug: input text stays native and immutable.
/// This structural pair does not assert that a count was sent or verified.
pub struct ResponsesPayload {
    count_body: Zeroizing<Vec<u8>>,
    generation_body: Zeroizing<Vec<u8>>,
    max_output_tokens: u32,
    reasoning_mode: ReasoningMode,
}
#[derive(Serialize)]
struct InputMessage<'a> {
    role: &'static str,
    content: &'a str,
}
#[derive(Serialize)]
struct CountInput<'a> {
    model: &'a str,
    input: [InputMessage<'a>; 2],
    truncation: &'static str,
}
#[derive(Serialize)]
struct Generation<'a, I> {
    #[serde(flatten)]
    input: &'a I,
    max_output_tokens: u32,
    store: bool,
    stream: bool,
    service_tier: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning: Option<Reasoning>,
}
#[derive(Serialize)]
struct Reasoning {
    effort: &'static str,
}
#[derive(Deserialize, Serialize)]
struct FrozenMessages<'a> {
    model: &'a str,
    #[serde(borrow)]
    input: &'a RawValue,
    truncation: &'a str,
}
#[derive(Serialize)]
struct ChatGeneration<'a> {
    model: &'a str,
    messages: &'a RawValue,
    max_tokens: u32,
    stream: bool,
}
impl ResponsesPayload {
    pub fn new(
        model: &str,
        system: &str,
        input: &str,
        max_output_tokens: u32,
    ) -> Result<Self, Error> {
        if model.is_empty()
            || model.len() > 255
            || !model.bytes().all(|byte| byte.is_ascii_graphic())
            || system.is_empty()
            || input.is_empty()
            || max_output_tokens == 0
        {
            return Err(Error::InvalidInput);
        }
        // Reject before allocating two JSON buffers when even the unescaped
        // content cannot fit. This guard is only for outbound wire data.
        if system.len().saturating_add(input.len()) > MAX_BODY {
            return Err(Error::RequestBodyTooLarge);
        }
        let common = CountInput {
            model,
            input: [
                InputMessage {
                    role: "system",
                    content: system,
                },
                InputMessage {
                    role: "user",
                    content: input,
                },
            ],
            truncation: "disabled",
        };
        let count_body =
            Zeroizing::new(serde_json::to_vec(&common).map_err(|_| Error::InvalidInput)?);
        let generation_body =
            Self::encode_generation(&common, max_output_tokens, ReasoningMode::Default)?;
        if count_body.len() > MAX_BODY {
            return Err(Error::RequestBodyTooLarge);
        }
        Ok(Self {
            count_body,
            generation_body,
            max_output_tokens,
            reasoning_mode: ReasoningMode::Default,
        })
    }
    fn encode_generation(
        input: &impl Serialize,
        max_output_tokens: u32,
        reasoning_mode: ReasoningMode,
    ) -> Result<Zeroizing<Vec<u8>>, Error> {
        let body = Zeroizing::new(
            serde_json::to_vec(&Generation {
                input,
                max_output_tokens,
                store: false,
                stream: false,
                service_tier: "default",
                reasoning: reasoning_mode.effort().map(|effort| Reasoning { effort }),
            })
            .map_err(|_| Error::InvalidInput)?,
        );
        if body.len() > MAX_BODY {
            return Err(Error::RequestBodyTooLarge);
        }
        Ok(body)
    }
    pub(crate) fn apply_reasoning(&mut self, mode: ReasoningMode) -> Result<(), Error> {
        // Use the immutable count envelope as the source of system and user
        // messages. The count request itself has no generation parameters.
        let input: FrozenMessages<'_> = serde_json::from_slice(&self.count_body)
            .map_err(|_| Error::ModelReasoningUnavailable)?;
        self.generation_body = Self::encode_generation(&input, self.max_output_tokens, mode)?;
        self.reasoning_mode = mode;
        Ok(())
    }
    pub(crate) fn non_reasoning(&self) -> bool {
        self.reasoning_mode == ReasoningMode::NonReasoning
    }
    pub(crate) fn into_chat_completions(self) -> Result<Self, Error> {
        if self.reasoning_mode != ReasoningMode::Default {
            return Err(Error::ModelReasoningUnavailable);
        }
        let input: FrozenMessages<'_> =
            serde_json::from_slice(&self.count_body).map_err(|_| Error::InvalidInput)?;
        let generation_body = Zeroizing::new(
            serde_json::to_vec(&ChatGeneration {
                model: input.model,
                messages: input.input,
                max_tokens: self.max_output_tokens,
                stream: false,
            })
            .map_err(|_| Error::InvalidInput)?,
        );
        if generation_body.len() > MAX_BODY {
            return Err(Error::RequestBodyTooLarge);
        }
        Ok(Self {
            count_body: Zeroizing::new(Vec::new()),
            generation_body,
            max_output_tokens: self.max_output_tokens,
            reasoning_mode: ReasoningMode::Default,
        })
    }

    pub(crate) fn with_system_suffix(&self, model: &str, suffix: &str) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Message {
            content: String,
        }
        #[derive(Deserialize)]
        struct Messages {
            #[serde(alias = "messages")]
            input: [Message; 2],
        }
        let Messages {
            input: [system, user],
        } = serde_json::from_slice(&self.generation_body).map_err(|_| Error::InvalidInput)?;
        let mut system = Zeroizing::new(system.content);
        let user = Zeroizing::new(user.content);
        system.push_str(suffix);
        let mut corrected = Self::new(model, &system, &user, self.max_output_tokens)?;
        if self.reasoning_mode != ReasoningMode::Default {
            corrected.apply_reasoning(self.reasoning_mode)?;
        }
        if self.count_body.is_empty() {
            corrected.into_chat_completions()
        } else {
            Ok(corrected)
        }
    }

    pub fn count_body(&self) -> &[u8] {
        &self.count_body
    }
    pub fn generation_body(&self) -> &[u8] {
        &self.generation_body
    }
    pub fn max_output_tokens(&self) -> u32 {
        self.max_output_tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn count_and_generation_share_identical_model_and_complete_messages() {
        let draft =
            ResponsesPayload::new("sample-model", "system: 守る", "本文\n\"花\"🕊️", 1024).unwrap();
        let count: Value = serde_json::from_slice(draft.count_body()).unwrap();
        let generation: Value = serde_json::from_slice(draft.generation_body()).unwrap();
        assert_eq!(count["model"], generation["model"]);
        assert_eq!(count["input"], generation["input"]);
        assert_eq!(count["input"][0]["role"], "system");
        assert_eq!(count["input"][0]["content"], "system: 守る");
        assert_eq!(count["input"][1]["role"], "user");
        assert_eq!(count["input"][1]["content"], "本文\n\"花\"🕊️");
        assert_eq!(count["truncation"], "disabled");
        assert_eq!(generation["truncation"], "disabled");
        assert_eq!(generation["max_output_tokens"], 1024);
        assert_eq!(generation["store"], false);
        assert_eq!(generation["stream"], false);
        assert_eq!(generation["service_tier"], "default");
        assert!(count.get("max_output_tokens").is_none());
        assert_eq!(count.as_object().unwrap().len(), 3);
        assert_eq!(generation.as_object().unwrap().len(), 7);
        assert_eq!(draft.max_output_tokens(), 1024);
    }

    #[test]
    fn payload_pair_rejects_invalid_or_oversized_inputs_before_sending() {
        for (model, system, input, max_output) in [
            ("", "system", "input", 1),
            ("sample-model\r\n", "system", "input", 1),
            ("sample-model", "", "input", 1),
            ("sample-model", "system", "", 1),
            ("sample-model", "system", "input", 0),
        ] {
            assert!(ResponsesPayload::new(model, system, input, max_output).is_err());
        }
        // Escaping can expand a small source input beyond the serialized limit.
        assert_eq!(
            ResponsesPayload::new("sample-model", "system", &"\0".repeat(200_000), 1).err(),
            Some(Error::RequestBodyTooLarge)
        );
        assert!(
            ResponsesPayload::new("sample-model", "system", &"a".repeat(1024 * 1024 + 1), 1)
                .is_err()
        );
    }
}

#[cfg(test)]
mod reasoning_contract {
    use super::*;
    use serde_json::Value;

    #[test]
    fn decision_correction_keeps_reasoning_and_count_stays_generation_free() {
        let make = || ResponsesPayload::new("fixture", "system", "input", 64).unwrap();
        let mut selected = make();
        let default = make();
        selected
            .apply_reasoning(ReasoningMode::NonReasoning)
            .unwrap();
        assert_eq!(selected.count_body(), default.count_body());

        let corrected = selected
            .with_system_suffix("fixture", "\ncorrection")
            .unwrap();
        let corrected_default = default
            .with_system_suffix("fixture", "\ncorrection")
            .unwrap();
        let mut actual: Value = serde_json::from_slice(corrected.generation_body()).unwrap();
        let old: Value = serde_json::from_slice(corrected_default.generation_body()).unwrap();
        assert_eq!(
            actual.as_object_mut().unwrap().remove("reasoning").unwrap(),
            serde_json::json!({"effort":"none"})
        );
        assert_eq!(actual, old);
        assert_eq!(corrected.count_body(), corrected_default.count_body());
        assert!(matches!(
            selected.into_chat_completions(),
            Err(Error::ModelReasoningUnavailable)
        ));
    }
}

#[cfg(test)]
mod explicit_effort_tests {
    use super::*;

    #[test]
    fn astra_low_keeps_count_and_correction_bound_to_the_same_messages() {
        let mut request = ResponsesPayload::new("gpt-6.3-astra", "system", "memory", 8000).unwrap();
        let count = request.count_body().to_vec();
        request.apply_reasoning(ReasoningMode::Low).unwrap();
        assert_eq!(count, request.count_body());
        assert_eq!(request.generation_body(), br#"{"model":"gpt-6.3-astra","input":[{"role":"system","content":"system"},{"role":"user","content":"memory"}],"truncation":"disabled","max_output_tokens":8000,"store":false,"stream":false,"service_tier":"default","reasoning":{"effort":"low"}}"#);
        let correction = request
            .with_system_suffix("gpt-6.3-astra", " corrected")
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(correction.generation_body()).unwrap()
                ["reasoning"]["effort"],
            "low"
        );
        assert!(!request.non_reasoning());
        assert!(request.into_chat_completions().is_err());
    }
}
