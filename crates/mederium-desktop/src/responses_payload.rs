//! Immutable text-only pair; not a reservation or a dispatch authorization.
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
struct Generation<'a> {
    #[serde(flatten)]
    input: &'a CountInput<'a>,
    max_output_tokens: u32,
    store: bool,
    stream: bool,
    service_tier: &'static str,
}
#[derive(Deserialize)]
struct FrozenMessages<'a> {
    model: &'a str,
    #[serde(borrow)]
    input: &'a RawValue,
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
            || system.len() > MAX_BODY
            || input.is_empty()
            || input.len() > MAX_BODY
            || max_output_tokens == 0
        {
            return Err(Error::InvalidInput);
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
        let generation_body = Zeroizing::new(
            serde_json::to_vec(&Generation {
                input: &common,
                max_output_tokens,
                store: false,
                stream: false,
                service_tier: "default",
            })
            .map_err(|_| Error::InvalidInput)?,
        );
        if count_body.len() > MAX_BODY || generation_body.len() > MAX_BODY {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            count_body,
            generation_body,
            max_output_tokens,
        })
    }
    #[cfg(test)]
    pub(crate) fn apply_phase3_reasoning_none(&mut self) -> Result<(), Error> {
        let suffix = br#","reasoning":{"effort":"none"}}"#;
        if self.count_body.is_empty()
            || self.generation_body.len() + suffix.len() - 1 > MAX_BODY
            || self.generation_body.last() != Some(&b'}')
        {
            return Err(Error::InvalidInput);
        }
        self.generation_body.pop();
        self.generation_body.extend_from_slice(suffix);
        Ok(())
    }

    pub(crate) fn into_chat_completions(self) -> Result<Self, Error> {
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
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            count_body: Zeroizing::new(Vec::new()),
            generation_body,
            max_output_tokens: self.max_output_tokens,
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
        let corrected = Self::new(model, &system, &user, self.max_output_tokens)?;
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
        assert!(ResponsesPayload::new("sample-model", "system", &"\0".repeat(200_000), 1).is_err());
        assert!(
            ResponsesPayload::new("sample-model", "system", &"a".repeat(1024 * 1024 + 1), 1)
                .is_err()
        );
    }
}
