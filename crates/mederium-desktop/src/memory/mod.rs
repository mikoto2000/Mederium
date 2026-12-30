//! Private memory persistence and composition. Public management DTOs contain
//! status/IDs/counts only; source text has no Serialize or IPC surface.
#[cfg(feature = "experiment-dev")]
pub(crate) use snapshot::project as experiment_projection;
mod candidates;
mod commit;
mod frontier;
pub(crate) mod h1;
#[cfg(feature = "memory-inspector")]
pub mod inspector;
pub(crate) mod payload;
pub mod player;
mod recovery_choice;
pub use recovery_choice::MemoryRecoveryChoice;
pub(crate) mod resource_recovery;
pub use resource_recovery::{
    ActiveResourceMemoryRecovery, ApprovedResourceMemoryRecovery, PreparedResourceMemoryRecovery,
    ResourceMemoryRecoveryGrant, ResourceMemoryRecoveryReceipt, ResourceMemoryRecoveryReview,
};
pub(crate) mod resource;
pub(crate) mod resource_count;
pub mod resource_runner;
pub use resource::{ResourceMemoryWave, ResourceMemoryWaveAttempt, ResourceMemoryWaveFailure};
pub use resource_count::MemoryCountPreparation;
mod runner;
pub use runner::{run_memory_job, MemoryBackend, MemoryRunOutcome, MemoryWorkError};
pub(crate) mod snapshot;
mod steps;
pub(crate) mod transfer_snapshot;
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub(crate) const RESOURCE_SUMMARY_REVISION: &str = "resource-summary-capacity-v1";

impl MemoryJob {
    pub(crate) fn is_h1(&self) -> bool {
        self.context.prompt_revision == h1::REVISION
    }

    pub(super) async fn require_pressure_target_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    ) -> Result<(), Error> {
        if self.is_h1() && self.options().token_pressure {
            super::generation2::require_memory_pressure_target_in(tx, &self.agent_id).await?;
        }
        Ok(())
    }

    pub(super) fn require_current_summary_revision(&self) -> Result<(), Error> {
        if !self.is_h1() && self.context.prompt_revision != RESOURCE_SUMMARY_REVISION {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
}

pub(super) fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
pub(super) fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryJobOptions {
    pub token_pressure: bool,
    pub mode: String,
    pub context_limit: u32,
    pub target_tokens: u32,
    pub output_limit: u32,
    pub measurement_method: String,
    pub max_depth: u8,
    pub max_steps: u16,
}
impl MemoryJobOptions {
    pub(super) fn validate(&self) -> Result<(), Error> {
        mederium_domain::memory::JobLimits::new(self.max_depth, self.max_steps)?;
        if self.mode != "Native"
            || self.context_limit == 0
            || self.target_tokens == 0
            || self.target_tokens > self.output_limit
            || self.output_limit >= self.context_limit
            || !matches!(
                self.measurement_method.as_str(),
                "OpenAIExactInputTokens" | "LocalApproximation"
            )
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct FrozenMemoryCapacity {
    revision: i64,
    short: u64,
    long: u64,
    meter: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct MemoryContext {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<FrozenMemoryCapacity>,
    pub options: MemoryJobOptions,
    pub name: String,
    pub soul: String,
    pub world: String,
    pub place: String,
    pub participants: Vec<String>,
    pub agent_revision: i64,
    pub world_revision: i64,
    pub profile_id: Option<String>,
    pub profile_revision: Option<i64>,
    pub contract_revision: Option<i64>,
    pub prompt_revision: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    h1_candidates: Vec<h1::Candidate>,
    #[cfg(test)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    initial_memory: Option<crate::generation2::world_set_storage::initial_memory::InitialMemory>,
}
pub struct MemorySource {
    pub id: String,
    pub kind: String,
    pub turn_number: i64,
    pub text: String,
    pub content_hash: String,
}
pub struct MemoryJob {
    pub id: String,
    pub agent_id: String,
    pub generation: i64,
    pub expected_head_revision: i64,
    pub source_turn_count: i64,
    pub compacted_through: i64,
    pub sources: Vec<MemorySource>,
    pub(super) context: MemoryContext,
}
impl MemoryJob {
    pub(super) fn long_capacity(&self) -> Result<mederium_domain::memory::MemoryUnits, Error> {
        let capacity = self.context.capacity.as_ref().ok_or(Error::Conflict)?;
        Ok(mederium_domain::memory::MemoryUnits::new(capacity.long))
    }

    pub fn options(&self) -> &MemoryJobOptions {
        &self.context.options
    }
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryRange {
    pub source_id: String,
    pub start: usize,
    pub end: usize,
}
pub struct MemoryStep {
    pub job_generation: i64,
    pub ordinal: i64,
    pub id: String,
    pub job_id: String,
    pub generation: i64,
    pub depth: u8,
    pub status: String,
    pub ranges: Vec<MemoryRange>,
    pub input: String,
    pub output_source: Option<String>,
    pub output_limit: u32,
    pub source_tokens: Option<u64>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct MemoryNode {
    pub range: MemoryRange,
    pub depth: u8,
    pub ready: bool,
}
pub struct MemoryFrontier {
    pub revision: i64,
    pub nodes: Vec<MemoryNode>,
}
#[derive(Clone)]
pub struct MemoryAttempt {
    job_id: String,
    step_id: String,
    execution_id: String,
    job_generation: i64,
    step_generation: i64,
    fresh: bool,
    postprocess: bool,
}
pub struct MemoryCandidate {
    pub text: String,
    pub attempt: MemoryAttempt,
}
impl MemoryAttempt {
    pub fn execution_id(&self) -> &str {
        &self.execution_id
    }
    pub fn is_fresh(&self) -> bool {
        self.fresh
    }
}
pub struct MemoryMeasured {
    key: String,
    content_hash: String,
    tokens: u64,
}
impl MemoryMeasured {
    pub fn tokens(&self) -> u64 {
        self.tokens
    }
    /// Progress/target metric only; never a fee/token budget authorization.
    pub(crate) fn without_frame(mut self, baseline: Self) -> Result<Self, Error> {
        if self.key != baseline.key || baseline.content_hash != hash("") {
            return Err(Error::InvalidInput);
        }
        self.tokens = self.tokens.saturating_sub(baseline.tokens);
        Ok(self)
    }
}
#[derive(Clone, Copy, Debug)]
pub enum MemoryFailure {
    ResultMissing,
    BudgetWaiting,
    NoProgress,
    SummaryValidationFailed,
    LongCapacityExceeded,
    LegacyCapacityJob,
    LimitReached,
    ConfigurationBlocked,
    ProviderContextExceeded,
    SourceRangeLimit,
    Interrupted,
    ProviderFailed,
    InputCountUnavailable,
}
impl MemoryFailure {
    pub fn code(self) -> &'static str {
        match self {
            Self::ResultMissing => "MemoryResultMissing",
            Self::BudgetWaiting => "MemoryBudgetWaiting",
            Self::NoProgress => "MemoryNoProgress",
            Self::SummaryValidationFailed => "MemorySummaryValidationFailed",
            Self::LongCapacityExceeded => "MemoryLongCapacityExceeded",
            Self::LegacyCapacityJob => "MemoryLegacyCapacityJob",
            Self::LimitReached => "MemoryLimitReached",
            Self::ProviderContextExceeded => "ProviderContextExceeded",
            Self::ConfigurationBlocked => "MemoryConfigurationBlocked",
            Self::SourceRangeLimit => "MemorySourceRangeLimit",
            Self::Interrupted => "MemoryInterrupted",
            Self::ProviderFailed => "MemoryProviderFailed",
            Self::InputCountUnavailable => "MemoryInputCountUnavailable",
        }
    }
    fn status(self) -> &'static str {
        match self {
            Self::BudgetWaiting | Self::InputCountUnavailable => "BudgetWaiting",
            Self::NoProgress => "NoProgress",
            Self::LimitReached => "LimitReached",
            Self::ProviderContextExceeded
            | Self::ConfigurationBlocked
            | Self::SourceRangeLimit
            | Self::LongCapacityExceeded
            | Self::LegacyCapacityJob => "ConfigurationBlocked",
            _ => "ResultMissing",
        }
    }
}
pub struct ActiveMemory {
    pub(crate) experience_turn_ends: Vec<(i64, usize)>,
    pub summary: String,
    pub experiences: Vec<mederium_engine::turn::Experience>,
    pub retained_turns: i64,
}
pub struct MemoryHead {
    pub revision: i64,
    pub compacted_through: i64,
    pub summary: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStatus {
    pub agent_id: String,
    pub head_revision: i64,
    pub retained_turns: i64,
    pub compacted_through: i64,
    pub job_id: Option<String>,
    pub status: String,
    pub started_steps: i64,
    pub failure: Option<String>,
}
