//! Shared explicit recovery choice; contains no accounting policy.
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum MemoryRecoveryChoice {
    Continue { max_steps: u16 },
    Reevaluate,
}
