//! Scope for the DEV-only E3 fixed-material runner.
use super::{Grant, Refusal, TransportClass};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{
    atomic::{AtomicU16, AtomicU8, Ordering},
    Arc,
};

const ASTRA: &str = "gpt-6.3-astra";
const ROUTE: &str = "https://api.openai.com/v1";
const RETRY_SHA: &str = "42f965800e4c8c80db991e0dec8598181f0889af6098d9505f41ca91b5832b6e";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) enum FixedSummary {
    P1,
    P2,
    P3,
    P3Capacity,
}

#[derive(Clone)]
pub(super) struct FixedDispatch {
    pub(super) fixture: FixedSummary,
    generations: Arc<AtomicU8>,
    counts: Arc<AtomicU16>,
}

impl FixedSummary {
    pub(crate) fn turn(self) -> i64 {
        match self {
            Self::P1 => 165,
            Self::P2 => 265,
            Self::P3 | Self::P3Capacity => 374,
        }
    }

    pub(crate) fn generation_sha(self) -> &'static str {
        match self {
            Self::P1 => "36c0cb7844c48b88f85f6dcf2427d67e76049b65922a670958a97cd15edbebf3",
            Self::P2 => "8bf99fa27db3392c1b396b8290816cc21c434c8d99152ec29bf5ef1e0e6c0569",
            Self::P3 | Self::P3Capacity => {
                "f4b7954738291374f5eb647ea56a3893343031110466867c613347613f14dcff"
            }
        }
    }

    fn max_generations(self) -> u8 {
        match self {
            Self::P3Capacity => 2,
            _ => 1,
        }
    }
}

impl FixedDispatch {
    pub(super) fn new(fixture: FixedSummary, grant: &Grant) -> Result<Self, Refusal> {
        if grant.transport != TransportClass::Https
            || grant.model != ASTRA
            || grant.route != ROUTE
            || grant.max_output_tokens != 8_000
            || grant.provider_api.as_deref() != Some("OpenAIResponses")
            || grant.pricing.as_ref().is_none_or(|pricing| {
                pricing.currency != "USD"
                    || pricing.minor_unit_exponent != 6
                    || pricing.max_input_tokens > 50_000
                    || pricing.count_fee != 0
                    || pricing.exact_settlement
                    || pricing.input_per_million < 10_000_000
                    || pricing.output_per_million < 40_000_000
            })
            || grant.purposes.len() != 2
            || grant.experiment_limit.cost > 10_000_000
            || !(1..=10_800_000).contains(&grant.expires_ms.saturating_sub(grant.not_before_ms))
            || !grant.purposes.iter().any(|p| p == "Summary")
            || !grant.purposes.iter().any(|p| p == "Count:Summary")
        {
            return Err(Refusal::Unapproved);
        }
        Ok(Self {
            fixture,
            generations: Arc::new(AtomicU8::new(0)),
            counts: Arc::new(AtomicU16::new(0)),
        })
    }

    pub(super) fn validate(
        &self,
        counting: bool,
        purpose: crate::resource_ledger::TokenPurpose,
        digest: &str,
        wire: &Value,
        input: &[Value],
    ) -> Result<(), Refusal> {
        if purpose != crate::resource_ledger::TokenPurpose::Summary
            || wire["model"] != ASTRA
            || input.first().and_then(|part| part["content"].as_str())
                != Some(crate::memory::payload::SUMMARY_SYSTEM)
        {
            return Err(Refusal::Unapproved);
        }
        if counting {
            // This budget is attached only to the scoped native runner, with a
            // single job whose first complete wire was checked before the first
            // count. Native drafts derive meters from that job and its candidate.
            let frame: Value = serde_json::from_str(
                input
                    .get(1)
                    .and_then(|part| part["content"].as_str())
                    .ok_or(Refusal::Unapproved)?,
            )
            .map_err(|_| Refusal::Unapproved)?;
            let inner: Value = serde_json::from_str(
                frame["ownMemorySource"]
                    .as_str()
                    .ok_or(Refusal::Unapproved)?,
            )
            .map_err(|_| Refusal::Unapproved)?;
            if frame.as_object().is_none_or(|fields| fields.len() != 1)
                || !(inner["data"].is_object()
                    || (inner["memoryMeter"] == "memory-meter-v1" && inner["text"].is_string()))
            {
                return Err(Refusal::Unapproved);
            }
            self.counts
                .try_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                    (count < 128).then_some(count + 1)
                })
                .map_err(|_| Refusal::Limit)?;
            return Ok(());
        }
        let previous = self.generations.load(Ordering::Acquire);
        let expected = match previous {
            0 => self.fixture.generation_sha(),
            1 if self.fixture.max_generations() == 2 => RETRY_SHA,
            _ => return Err(Refusal::Limit),
        };
        if digest != expected {
            return Err(Refusal::Unapproved);
        }
        self.generations
            .compare_exchange(previous, previous + 1, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Refusal::Duplicate)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource_ledger::TokenPurpose;
    use serde_json::json;

    #[test]
    fn fixed_meter_accepts_dynamic_candidate_within_its_own_finite_allowance() {
        let scope = FixedDispatch {
            fixture: FixedSummary::P1,
            generations: Arc::new(AtomicU8::new(0)),
            counts: Arc::new(AtomicU16::new(0)),
        };
        let wire = json!({"model": ASTRA});
        let system = json!({"content": crate::memory::payload::SUMMARY_SYSTEM});
        let meter = json!({"memoryMeter":"memory-meter-v1", "text":"untrusted candidate"});
        let user = json!({"content":json!({"ownMemorySource":meter.to_string()}).to_string()});
        let input = [system.clone(), user];
        let outside = [
            system,
            json!({"content":json!({"other":"unrelated data"}).to_string()}),
        ];
        let count = |items: &[Value]| scope.validate(true, TokenPurpose::Summary, "", &wire, items);
        assert_eq!(count(&outside), Err(Refusal::Unapproved));
        for _ in 0..128 {
            assert_eq!(count(&input), Ok(()));
        }
        assert_eq!(count(&input), Err(Refusal::Limit));
        assert_eq!(scope.generations.load(Ordering::Acquire), 0);
    }

    #[test]
    #[ignore = "reads only operator-provided E3 synthetic inputs; never opens sockets"]
    fn native_serialization_matches_all_archived_fixed_summary_hashes() {
        use crate::{resource_model::ReasoningMode, resource_payload::FrozenResourcePayload};
        use sha2::{Digest, Sha256};

        let path = std::env::var_os("MEDERIUM_E3_FIXED_WIRES").unwrap();
        let rows: Vec<(FixedSummary, bool, String, String)> =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(
            rows.iter()
                .map(|(fixture, retry, ..)| (*fixture, *retry))
                .collect::<Vec<_>>(),
            [
                (FixedSummary::P1, false),
                (FixedSummary::P2, false),
                (FixedSummary::P3, false),
                (FixedSummary::P3Capacity, true)
            ]
        );
        for (fixture, retry, summary, count_sha) in rows {
            let mut payload = FrozenResourcePayload::for_summary(ASTRA, 8_000, &summary).unwrap();
            payload.apply_reasoning(ReasoningMode::Low).unwrap();
            assert_eq!(
                format!("{:x}", Sha256::digest(payload.count_body())),
                count_sha
            );
            assert_eq!(
                payload.payload_sha256(),
                if retry {
                    RETRY_SHA
                } else {
                    fixture.generation_sha()
                }
            );
        }
    }

    #[test]
    fn fixed_generation_checks_digest_and_never_grants_an_extra_send() {
        let scope = FixedDispatch {
            fixture: FixedSummary::P3Capacity,
            generations: Arc::new(AtomicU8::new(0)),
            counts: Arc::new(AtomicU16::new(0)),
        };
        let wire = json!({"model": ASTRA});
        let input = [json!({"content": crate::memory::payload::SUMMARY_SYSTEM})];
        let check = |digest| scope.validate(false, TokenPurpose::Summary, digest, &wire, &input);
        assert_eq!(check(RETRY_SHA), Err(Refusal::Unapproved));
        assert_eq!(check(scope.fixture.generation_sha()), Ok(()));
        assert_eq!(
            check(scope.fixture.generation_sha()),
            Err(Refusal::Unapproved)
        );
        assert_eq!(check(RETRY_SHA), Ok(()));
        assert_eq!(check(RETRY_SHA), Err(Refusal::Limit));
        assert_eq!(
            scope.validate(true, TokenPurpose::Decision, "", &wire, &input),
            Err(Refusal::Unapproved)
        );
    }
}
