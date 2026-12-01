//! Generation-2 management input: no financial or mock-grant variants.
use crate::{catalog::*, management::Change};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ResourceChange {
    World(WorldDto),
    Place(PlaceDto),
    Agent(AgentDto),
    Connection(ConnectionDto),
    Profile(ProfileDto),
    Member {
        agent_id: String,
        present: bool,
        revision: i64,
    },
    Theme {
        text: String,
    },
}
impl From<ResourceChange> for Change {
    fn from(value: ResourceChange) -> Self {
        match value {
            ResourceChange::World(v) => Self::World(v),
            ResourceChange::Place(v) => Self::Place(v),
            ResourceChange::Agent(v) => Self::Agent(v),
            ResourceChange::Connection(v) => Self::Connection(v),
            ResourceChange::Profile(v) => Self::Profile(v),
            ResourceChange::Member {
                agent_id,
                present,
                revision,
            } => Self::Member {
                agent_id,
                present,
                revision,
            },
            ResourceChange::Theme { text } => Self::Theme { text },
        }
    }
}
