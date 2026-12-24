//! Structural frozen text-only payloads. These grant no count, resource or
//! transport authority; native binding must separately prove every capability.
use crate::{resource_ledger::TokenPurpose, responses_payload::ResponsesPayload};
use mederium_domain::{
    resources::{
        model::{InputEstimator, ModelTokenContract},
        usage::ReservationBound,
    },
    Error,
};
use mederium_engine::resource_turn::Context;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub(crate) const DECISION_CORRECTION_VERSION: &str = "decision-v6-activity-kind-correction-v1";
const ACTIVITY_KIND_CORRECTION: &str = "\n現在の行動と同じ説明のまま、activityKind だけを変更してはいけません。今の行動を続ける場合は、currentActivity と activityKind を両方 null にしてください。行動を変える場合は、新しい行動の説明と、それに対応する種別を両方指定してください。その他の出力項目についても、通常の出力仕様に従ってください。";

#[derive(Clone, Copy)]
pub(crate) enum DecisionCorrection {
    ActivityKind,
    OutputLimit(crate::resource_response::OutputLimitBasis),
}

const EXPLICIT_OUTPUT_LIMIT_VERSION: &str = "decision-v6-output-limit-explicit-v1";
const INFERRED_OUTPUT_LIMIT_VERSION: &str = "decision-v6-output-limit-confirmed-usage-v1";
const OUTPUT_LIMIT_INSTRUCTION: &str = "今回の判断では必要以上に複雑な検討を行わず、現在の状況と本人の人格に基づいて簡潔に判断し、規定のJSONを完成させてください。通常の出力仕様と行動に関する制約は引き続き厳守してください。";

impl DecisionCorrection {
    pub(crate) fn for_failure(failure: crate::response_contract::ResultFailure) -> Option<Self> {
        use crate::{
            resource_decision_contract::DecisionFailureCode, response_contract::ResultFailure,
        };
        match failure {
            ResultFailure::DecisionContract(detail)
                if detail.code == DecisionFailureCode::ActivityKindOnlyChange =>
            {
                Some(Self::ActivityKind)
            }
            ResultFailure::OutputTokenLimitReached(evidence) => {
                Some(Self::OutputLimit(evidence.basis))
            }
            _ => None,
        }
    }

    pub(crate) fn version(self) -> &'static str {
        use crate::resource_response::OutputLimitBasis;
        match self {
            Self::ActivityKind => DECISION_CORRECTION_VERSION,
            Self::OutputLimit(OutputLimitBasis::Explicit) => EXPLICIT_OUTPUT_LIMIT_VERSION,
            Self::OutputLimit(OutputLimitBasis::ConfirmedUsage) => INFERRED_OUTPUT_LIMIT_VERSION,
        }
    }

    #[cfg(feature = "diagnostic-dev")]
    pub(crate) fn known_version(value: &str) -> Option<&'static str> {
        [
            DECISION_CORRECTION_VERSION,
            EXPLICIT_OUTPUT_LIMIT_VERSION,
            INFERRED_OUTPUT_LIMIT_VERSION,
            // Historical values are read for diagnostics only.
            "decision-v5-activity-kind-correction-v1",
            "decision-v5-output-limit-explicit-v1",
            "decision-v5-output-limit-confirmed-usage-v1",
        ]
        .into_iter()
        .find(|version| *version == value)
    }

    fn suffix(self) -> String {
        use crate::resource_response::OutputLimitBasis;
        let lead = match self {
            Self::ActivityKind => return ACTIVITY_KIND_CORRECTION.to_owned(),
            Self::OutputLimit(OutputLimitBasis::Explicit) => {
                "前回の生成は、出力トークン上限に達したため完了できませんでした。"
            }
            Self::OutputLimit(OutputLimitBasis::ConfirmedUsage) => {
                "前回の生成は完了せず、報告された出力トークン数が送信時の上限に達しました。"
            }
        };
        format!("\n{lead}\n{OUTPUT_LIMIT_INSTRUCTION}")
    }
}

pub(crate) const COMPATIBLE_PROBE_VERSION: &str = "connection-test-compatible-v1";

/// A nonempty H1 summary must occupy at least this much space on the wire.
pub(crate) fn minimum_pressure_summary() -> mederium_engine::turn::Experience {
    mederium_engine::turn::Experience::MemorySummary("x".into())
}

/// Field declaration order is the wire order: stable context precedes turn data.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConversationInput<'a> {
    name: &'a str,
    soul: &'a str,
    world: &'a str,
    place: &'a str,
    current_activity: Option<&'a str>,
    experiences: Vec<Value>,
    own_decision: Option<Value>,
    participants: Vec<Value>,
}

/// No Clone, Debug or Serialize: private input is kept in zeroizing wire buffers.
pub struct FrozenResourcePayload {
    payload: ResponsesPayload,
    model: String,
    version: &'static str,
    purpose: TokenPurpose,
}
impl FrozenResourcePayload {
    pub fn for_context(
        model: &str,
        max_output: u32,
        purpose: TokenPurpose,
        context: &Context,
    ) -> Result<Self, Error> {
        Self::context_payload(model, max_output, purpose, context, &context.experiences)
    }

    pub(crate) fn context_payload<'a>(
        model: &str,
        max_output: u32,
        purpose: TokenPurpose,
        context: &Context,
        included_experiences: impl IntoIterator<Item = &'a mederium_engine::turn::Experience>,
    ) -> Result<Self, Error> {
        let (version, system) = match purpose {
            TokenPurpose::Decision if context.own_decision.is_none() => (
                crate::resource_decision_contract::DECISION_VERSION,
                crate::resource_decision_contract::decision_system(context.fatigue),
            ),
            TokenPurpose::Utterance if context.own_decision.is_some() => (
                crate::resource_decision_contract::UTTERANCE_VERSION,
                crate::resource_decision_contract::utterance_system(context.fatigue),
            ),
            _ => return Err(Error::InvalidInput),
        };
        let experiences: Vec<_> = included_experiences
            .into_iter()
            .map(|e| crate::scene_storage::experience_payload(e).1)
            .collect();
        let decision = context
            .own_decision
            .as_ref()
            .map(|d| json!({"wantsToSpeak":d.wants,"speakingDesire":d.desire,"reason":d.reason}));
        let input = serde_json::to_string(&ConversationInput {
            name: &context.name,
            soul: &context.soul,
            world: &context.world,
            place: &context.place,
            current_activity: context.current_activity.as_deref(),
            experiences,
            own_decision: decision,
            participants: context
                .participants
                .iter()
                .map(|p| json!({"name":p.name,"currentActivity":p.current_activity}))
                .collect(),
        })
        .map_err(|_| Error::InvalidInput)?;
        Ok(Self {
            model: model.into(),
            payload: ResponsesPayload::new(model, &system, &input, max_output)?,
            version,
            purpose,
        })
    }
    #[cfg(any(feature = "app-shell", test))]
    pub(crate) fn for_format_check(
        model: &str,
        max_output: u32,
        attempt: crate::resource_probe::FormatTrial,
    ) -> Result<Self, Error> {
        use crate::resource_probe::FormatTrial;
        let mut payload = Self::for_compatible_probe(model, max_output)?;
        match attempt {
            FormatTrial::Responses => Ok(payload),
            FormatTrial::ChatCompletions => payload.for_chat_completions(),
            FormatTrial::ResponsesNone => {
                payload.apply_reasoning(crate::resource_model::ReasoningMode::NonReasoning)?;
                Ok(payload)
            }
        }
    }

    /// Fixed public connection test. It accepts no WORLD/SOUL/Memory or user
    /// content, and its payload is bound to a separately approved finite scope.
    pub fn for_probe(model: &str, max_output: u32) -> Result<Self, Error> {
        Ok(Self {
            model: model.into(),
            payload: ResponsesPayload::new(
                model,
                crate::resource_probe::PROBE_SYSTEM,
                crate::resource_probe::PROBE_INPUT,
                max_output,
            )?,
            version: "connection-test-v2",
            purpose: TokenPurpose::ConnectionTest,
        })
    }
    pub(crate) fn for_compatible_probe(model: &str, max_output: u32) -> Result<Self, Error> {
        let mut payload = Self::for_probe(model, max_output)?;
        payload.version = COMPATIBLE_PROBE_VERSION;
        Ok(payload)
    }
    pub fn for_stamina(model: &str, max_output: u32, soul: &str) -> Result<Self, Error> {
        let prompt = crate::stamina_contract::stamina_prompt(soul)?;
        let input = json!({"soul":prompt.soul()}).to_string();
        Ok(Self {
            model: model.into(),
            payload: ResponsesPayload::new(model, prompt.system(), &input, max_output)?,
            version: prompt.version(),
            purpose: TokenPurpose::Stamina,
        })
    }
    pub fn for_memory_traits(model: &str, max_output: u32, soul: &str) -> Result<Self, Error> {
        use crate::memory_trait_contract::{SYSTEM, VERSION};
        let input = json!({"soul": soul}).to_string();
        Ok(Self {
            model: model.into(),
            payload: ResponsesPayload::new(model, SYSTEM, &input, max_output)?,
            version: VERSION,
            purpose: TokenPurpose::MemoryTraits,
        })
    }
    /// Source text must be the selected immutable Memory step, verified again
    /// by the native job/coverage adapter before any reservation or dispatch.
    pub fn for_summary(model: &str, max_output: u32, own_source: &str) -> Result<Self, Error> {
        use crate::memory::payload::SUMMARY_SYSTEM;

        let system = SUMMARY_SYSTEM;
        #[cfg(test)]
        let system = if PHASE3C_SUMMARY_CANDIDATE.get().is_some() {
            PHASE3C_CANDIDATE_SYSTEM.trim_end()
        } else {
            system
        };
        Self::for_summary_with_system(model, max_output, own_source, system)
    }

    pub(crate) fn for_memory_job(
        model: &str,
        max_output: u32,
        input: &str,
        ratings: bool,
    ) -> Result<Self, Error> {
        if !ratings {
            return Self::for_summary(model, max_output, input);
        }
        Ok(Self {
            model: model.into(),
            payload: ResponsesPayload::new(model, crate::memory::h1::SYSTEM, input, max_output)?,
            version: crate::memory::h1::VERSION,
            purpose: TokenPurpose::Summary,
        })
    }

    #[cfg(all(test, feature = "experiment-dev"))]
    pub(crate) fn with_test_h1_system(mut self, system: &str, input: &str) -> Self {
        self.payload =
            ResponsesPayload::new(&self.model, system, input, self.max_output_tokens()).unwrap();
        self
    }

    fn for_summary_with_system(
        model: &str,
        max_output: u32,
        own_source: &str,
        system: &str,
    ) -> Result<Self, Error> {
        if own_source.trim().is_empty() {
            return Err(Error::InvalidInput);
        }
        use crate::memory::payload::SUMMARY_VERSION;

        let input = json!({"ownMemorySource":own_source}).to_string();
        Ok(Self {
            model: model.into(),
            payload: ResponsesPayload::new(model, system, &input, max_output)?,
            version: SUMMARY_VERSION,
            purpose: TokenPurpose::Summary,
        })
    }
    pub(crate) fn correct_decision(&self, correction: DecisionCorrection) -> Result<Self, Error> {
        if self.version != crate::resource_decision_contract::DECISION_VERSION
            || self.purpose != TokenPurpose::Decision
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            payload: self
                .payload
                .with_system_suffix(&self.model, &correction.suffix())?,
            model: self.model.clone(),
            version: correction.version(),
            purpose: self.purpose,
        })
    }

    pub(crate) fn apply_reasoning(
        &mut self,
        mode: crate::resource_model::ReasoningMode,
    ) -> Result<(), Error> {
        self.payload.apply_reasoning(mode)
    }

    pub(crate) fn non_reasoning(&self) -> bool {
        self.payload.non_reasoning()
    }

    #[cfg(test)]
    pub(crate) fn apply_phase3_reasoning_override(
        &mut self,
        connection: &str,
        selected_connection: &str,
        selected_model: &str,
    ) -> Result<(), Error> {
        if self.purpose == TokenPurpose::Summary
            && connection == selected_connection
            && self.model == selected_model
        {
            self.apply_reasoning(crate::resource_model::ReasoningMode::NonReasoning)?;
        }
        Ok(())
    }

    pub fn for_chat_completions(mut self) -> Result<Self, Error> {
        self.payload = self.payload.into_chat_completions()?;
        Ok(self)
    }
    pub(crate) fn endpoint(&self) -> crate::transport::ModelEndpoint {
        if self.count_body().is_empty() {
            crate::transport::ModelEndpoint::ChatCompletions
        } else {
            crate::transport::ModelEndpoint::Responses
        }
    }
    pub fn model_id(&self) -> &str {
        &self.model
    }
    pub fn version(&self) -> &'static str {
        self.version
    }
    pub fn purpose(&self) -> TokenPurpose {
        self.purpose
    }
    pub fn count_body(&self) -> &[u8] {
        self.payload.count_body()
    }
    pub fn generation_body(&self) -> &[u8] {
        self.payload.generation_body()
    }
    pub(crate) fn fits_context(&self, limit: u32) -> Result<bool, Error> {
        let total = self
            .generation_body()
            .len()
            .div_ceil(4)
            .checked_add(self.max_output_tokens() as usize)
            .ok_or(Error::Overflow)?;
        Ok(total <= limit as usize)
    }

    pub fn max_output_tokens(&self) -> u32 {
        self.payload.max_output_tokens()
    }
    pub fn payload_sha256(&self) -> String {
        format!("{:x}", Sha256::digest(self.generation_body()))
    }
    pub fn reservation(
        &self,
        contract: &ModelTokenContract,
        estimator: &impl InputEstimator,
    ) -> Result<ReservationBound, Error> {
        contract.reservation(
            self.generation_body(),
            i64::from(self.payload.max_output_tokens()),
            estimator,
        )
    }
}

#[cfg(test)]
mod correction_tests {
    use super::*;

    #[test]
    fn correction_preserves_frozen_user_input_and_only_adds_a_fixed_instruction() {
        for chat in [false, true] {
            let payload = FrozenResourcePayload {
                payload: ResponsesPayload::new("model", "system", "frozen user", 256).unwrap(),
                model: "model".into(),
                version: crate::resource_decision_contract::DECISION_VERSION,
                purpose: TokenPurpose::Decision,
            };
            let payload = if chat {
                payload.for_chat_completions().unwrap()
            } else {
                payload
            };
            let corrected = payload
                .correct_decision(DecisionCorrection::ActivityKind)
                .unwrap();
            assert_eq!(corrected.version(), DECISION_CORRECTION_VERSION);
            let body: serde_json::Value =
                serde_json::from_slice(corrected.generation_body()).unwrap();
            let messages = &body[if chat { "messages" } else { "input" }];
            assert_eq!(messages[1]["content"], "frozen user");
            assert_eq!(
                messages[0]["content"]
                    .as_str()
                    .unwrap()
                    .matches("activityKind")
                    .count(),
                2
            );
            assert!(corrected
                .correct_decision(DecisionCorrection::ActivityKind)
                .is_err());
        }
    }
}

#[cfg(test)]
mod phase3_reasoning_contract {
    use super::*;
    use serde_json::Value;

    #[test]
    fn experimental_reasoning_none_only_rewrites_the_bound_responses_summary() {
        let summary = |connection: &str, model: &str| {
            let mut payload =
                FrozenResourcePayload::for_summary(model, 50000, "diagnostic").unwrap();
            payload
                .apply_phase3_reasoning_override(connection, "707e-fixture", "test-model")
                .unwrap();
            serde_json::from_slice::<Value>(payload.generation_body()).unwrap()
        };
        let mut reasoning_off = summary("707e-fixture", "test-model");
        assert_eq!(
            reasoning_off.as_object_mut().unwrap().remove("reasoning"),
            Some(json!({"effort":"none"}))
        );
        assert_eq!(reasoning_off, summary("other-fixture", "test-model"));
        assert!(summary("707e-fixture", "other-model")
            .get("reasoning")
            .is_none());
        let mut normal = FrozenResourcePayload::for_probe("test-model", 100).unwrap();
        normal
            .apply_phase3_reasoning_override("707e-fixture", "707e-fixture", "test-model")
            .unwrap();
        assert!(serde_json::from_slice::<Value>(normal.generation_body())
            .unwrap()
            .get("reasoning")
            .is_none());
        let mut chat = FrozenResourcePayload::for_summary("test-model", 50000, "diagnostic")
            .unwrap()
            .for_chat_completions()
            .unwrap();
        assert!(chat
            .apply_phase3_reasoning_override("707e-fixture", "707e-fixture", "test-model")
            .is_err());
    }
}

#[cfg(test)]
pub(crate) static PHASE3C_SUMMARY_CANDIDATE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
#[cfg(test)]
pub(crate) const PHASE3C_CANDIDATE_SYSTEM: &str =
    include_str!("memory/resource_runner/tests/phase3c-candidate.txt");

#[cfg(test)]
mod phase3c_prompt_contract {
    use super::*;
    use serde_json::Value;

    #[test]
    fn candidate_prompt_changes_only_the_summary_system_message() {
        let normal =
            FrozenResourcePayload::for_summary("local-model", 500, "frozen-input").unwrap();
        let candidate = FrozenResourcePayload::for_summary_with_system(
            "local-model",
            500,
            "frozen-input",
            PHASE3C_CANDIDATE_SYSTEM.trim_end(),
        )
        .unwrap();
        let mut actual: Value = serde_json::from_slice(candidate.generation_body()).unwrap();
        let expected: Value = serde_json::from_slice(normal.generation_body()).unwrap();
        assert_eq!(
            actual["input"][0]["content"],
            PHASE3C_CANDIDATE_SYSTEM.trim_end()
        );
        assert_ne!(
            actual["input"][0]["content"],
            expected["input"][0]["content"]
        );
        actual["input"][0]["content"] = expected["input"][0]["content"].clone();
        assert_eq!(actual, expected);
        assert_ne!(candidate.payload_sha256(), normal.payload_sha256());
    }
}
