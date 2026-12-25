use crate::resource_ledger::TokenPurpose;
use mederium_domain::Error;
use serde_json::{json, Value};

const PURPOSES: [TokenPurpose; 5] = [
    TokenPurpose::Stamina,
    TokenPurpose::MemoryTraits,
    TokenPurpose::Decision,
    TokenPurpose::Utterance,
    TokenPurpose::Summary,
];
const ATTEMPTS: u32 = 4;

#[derive(Clone, Copy)]
pub(super) struct TrialLimits {
    primary: [u32; 5],
    primary_limit: u32,
    pub context: u32,
}
impl TrialLimits {
    pub(super) fn single(turns: u16, context: u32) -> Result<Self, Error> {
        Self::validate(turns, context)?;
        let turns = u32::from(turns);
        Ok(Self {
            primary: [1, 1, turns, turns, 4 * turns + 6],
            primary_limit: 4 * turns + 8,
            context,
        })
    }

    pub(super) fn comparison(turns: u16, context: u32, memory: u32) -> Result<Self, Error> {
        Self::validate(turns, context)?;
        if memory > 128 {
            return Err(Error::InvalidInput);
        }
        let turns = u32::from(turns);
        let primary = [3, 3, 3 * turns, turns, memory];
        Ok(Self {
            primary_limit: primary.iter().sum(),
            primary,
            context,
        })
    }

    fn validate(turns: u16, context: u32) -> Result<(), Error> {
        if (1..=100).contains(&turns) && context != 0 {
            Ok(())
        } else {
            Err(Error::InvalidInput)
        }
    }

    pub(super) fn primary_limit(self) -> u32 {
        self.primary_limit
    }
    pub(super) fn primary(self, purpose: TokenPurpose) -> Result<u32, Error> {
        PURPOSES
            .iter()
            .position(|p| *p == purpose)
            .map(|i| self.primary[i])
            .ok_or(Error::SendingDisabled)
    }
    pub(super) fn purpose_requests(self, purpose: TokenPurpose) -> Result<u32, Error> {
        Ok(ATTEMPTS * self.primary(purpose)?)
    }

    pub(super) fn requests(self) -> u32 {
        ATTEMPTS * self.primary_limit
    }
    pub(super) fn tokens(self) -> u64 {
        u64::from(self.requests()) * u64::from(self.context)
    }
    pub(super) fn seconds(self, turns: u16, interval: u32, timeout: u16) -> u64 {
        u64::from(turns) * u64::from(interval)
            + u64::from(self.requests()) * u64::from(timeout)
            + 100 * u64::from(self.primary_limit)
            + 120
    }
    pub(super) fn policy(self) -> Value {
        let purposes: serde_json::Map<String, Value> = PURPOSES
            .into_iter()
            .zip(self.primary)
            .map(|(purpose, primary_limit)| {
                (
                    purpose.value().into(),
                    json!({
                        "primaryLimit": primary_limit,
                        "requestLimit": ATTEMPTS * primary_limit,
                    }),
                )
            })
            .collect();
        json!({
            "version": 1,
            "maxRetries": ATTEMPTS - 1,
            "waitSeconds": super::intake::RETRY_DELAYS,
            "limitFormulaVersion": 1,
            "primaryLimit": self.primary_limit,
            "requestLimit": self.requests(),
            "purposes": purposes,
        })
    }
}
