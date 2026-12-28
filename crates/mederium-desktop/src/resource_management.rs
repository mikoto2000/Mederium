//! Generation-2 management input: no financial or mock-grant variants.
use crate::catalog::*;
use serde::{Deserialize, Serialize};
mod acceptance;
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
    Scene {
        world_id: String,
        place_id: String,
        text: String,
    },
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingView {
    pub id: String,
    pub target: String,
    pub status: String,
    pub safe_code: Option<String>,
}
