//! Private memory persistence and composition. Public management DTOs contain
//! status/IDs/counts only; source text has no Serialize or IPC surface.
mod snapshot;
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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
    pub fn mock(token_pressure: bool) -> Self {
        Self {
            token_pressure,
            mode: "Mock".into(),
            context_limit: 8192,
            target_tokens: 512,
            output_limit: 512,
            measurement_method: "MockScalars-v1".into(),
            max_depth: 16,
            max_steps: 128,
        }
    }
    pub(super) fn validate(&self) -> Result<(), Error> {
        mederium_domain::memory::JobLimits::new(self.max_depth, self.max_steps)?;
        if !matches!(self.mode.as_str(), "Mock" | "Native")
            || self.context_limit == 0
            || self.target_tokens == 0
            || self.target_tokens > self.output_limit
            || self.output_limit >= self.context_limit
            || !matches!(
                self.measurement_method.as_str(),
                "MockScalars-v1" | "OpenAIExactInputTokens" | "UnverifiedUtf8Bytes"
            )
            || (self.mode == "Mock") != (self.measurement_method == "MockScalars-v1")
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct MemoryContext {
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
    pub fn options(&self) -> &MemoryJobOptions {
        &self.context.options
    }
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
