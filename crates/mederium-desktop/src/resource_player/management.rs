//! Only the current resource change vocabulary crosses the player boundary.
use super::*;
use crate::{
    resource_management::{PendingView, ResourceChange},
    scene_storage::ThemeNotice,
};
use sqlx::{Sqlite, Transaction};
#[derive(Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PlayerChange {
    World(WorldDto),
    Place(PlaceDto),
    Agent(AgentDto),
    Connection(ConnectionDto),
    Profile(PlayerProfile),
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
impl From<PlayerChange> for ResourceChange {
    fn from(value: PlayerChange) -> Self {
        match value {
            PlayerChange::World(v) => Self::World(v),
            PlayerChange::Place(v) => Self::Place(v),
            PlayerChange::Agent(v) => Self::Agent(v),
            PlayerChange::Connection(v) => Self::Connection(v),
            PlayerChange::Profile(v) => Self::Profile(v.into()),
            PlayerChange::Member {
                agent_id,
                present,
                revision,
            } => Self::Member {
                agent_id,
                present,
                revision,
            },
            PlayerChange::Theme { text } => Self::Theme { text },
            PlayerChange::Scene {
                world_id,
                place_id,
                text,
            } => Self::Scene {
                world_id,
                place_id,
                text,
            },
        }
    }
}
impl From<ResourceChange> for PlayerChange {
    fn from(value: ResourceChange) -> Self {
        match value {
            ResourceChange::World(v) => Self::World(v),
            ResourceChange::Place(v) => Self::Place(v),
            ResourceChange::Agent(v) => Self::Agent(v),
            ResourceChange::Connection(v) => Self::Connection(v),
            ResourceChange::Profile(v) => Self::Profile(v.into()),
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
            ResourceChange::Scene {
                world_id,
                place_id,
                text,
            } => Self::Scene {
                world_id,
                place_id,
                text,
            },
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerTarget {
    pub target: String,
    pub accepted_revision: i64,
    pub applied_revision: i64,
    pub preview: Option<PlayerChange>,
}
const OBSERVATION_THEME_LIMIT: usize = 20;

pub(super) struct ManagementProjection {
    pub editing_catalog: PlayerCatalog,
    pub editing_memberships: Vec<Membership>,
    pub targets: Vec<PlayerTarget>,
    pub pending: Vec<PendingView>,
    pub themes: Vec<ThemeNotice>,
    pub themes_omitted: bool,
}
fn apply_preview(
    catalog: &mut PlayerCatalog,
    members: &mut Vec<Membership>,
    change: &PlayerChange,
) {
    match change {
        PlayerChange::World(v) => catalog.world = Some(v.clone()),
        PlayerChange::Place(v) => catalog.place = Some(v.clone()),
        PlayerChange::Agent(v) => {
            if let Some(old) = catalog.agents.iter_mut().find(|a| a.id == v.id) {
                *old = v.clone();
            } else {
                catalog.agents.push(v.clone());
            }
        }
        PlayerChange::Connection(v) => {
            if let Some(old) = catalog.connections.iter_mut().find(|c| c.id == v.id) {
                *old = v.clone();
            } else {
                catalog.connections.push(v.clone());
            }
        }
        PlayerChange::Profile(v) => {
            if let Some(old) = catalog.profiles.iter_mut().find(|p| p.id == v.id) {
                *old = v.clone();
            } else {
                catalog.profiles.push(v.clone());
            }
        }
        PlayerChange::Member {
            agent_id,
            present,
            revision,
        } => {
            let value = Membership {
                agent_id: agent_id.clone(),
                present: *present,
                revision: *revision,
            };
            if let Some(old) = members.iter_mut().find(|m| m.agent_id == *agent_id) {
                *old = value;
            } else {
                members.push(value);
            }
        }
        PlayerChange::Theme { .. } | PlayerChange::Scene { .. } => {}
    }
}
pub(super) async fn project_in(
    tx: &mut Transaction<'_, Sqlite>,
    catalog: &PlayerCatalog,
    memberships: &[Membership],
) -> Result<ManagementProjection, Error> {
    let rows=sqlx::query("SELECT target,accepted_revision,applied_revision,preview FROM management_targets WHERE target NOT LIKE 'theme:%'
      AND target NOT LIKE 'scene:%'
      AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE target IN ('agent:'||r.agent_id,'membership:'||r.agent_id))
      AND NOT EXISTS(SELECT 1 FROM agents a WHERE a.world_id IS NULL AND target IN ('agent:'||a.id,'membership:'||a.id))
      AND NOT EXISTS(SELECT 1 FROM retired_worlds w WHERE target='world:'||w.id)
      AND NOT EXISTS(SELECT 1 FROM retired_world_entities r WHERE r.kind='Place' AND target='place:'||r.id)
      ORDER BY target").fetch_all(&mut **tx).await.map_err(storage)?;
    let mut targets = Vec::new();
    let mut editing_catalog = catalog.clone();
    let mut editing_memberships = memberships.to_vec();
    for row in rows {
        let preview: Option<ResourceChange> = decode(row.get("preview"))?;
        let preview = preview.map(Into::<PlayerChange>::into);
        if let Some(value) = &preview {
            let visible = match value {
                PlayerChange::World(world) => catalog
                    .world
                    .as_ref()
                    .is_none_or(|current| current.id == world.id),
                PlayerChange::Place(place) => {
                    editing_catalog
                        .world
                        .as_ref()
                        .is_some_and(|world| world.id == place.world_id)
                        && catalog
                            .place
                            .as_ref()
                            .is_none_or(|current| current.id == place.id)
                }
                PlayerChange::Agent(agent) => editing_catalog
                    .world
                    .as_ref()
                    .is_some_and(|world| world.id == agent.world_id),
                PlayerChange::Member { agent_id, .. } => memberships
                    .iter()
                    .any(|member| member.agent_id == *agent_id),
                _ => true,
            };
            if !visible {
                continue;
            }
            apply_preview(&mut editing_catalog, &mut editing_memberships, value);
        }
        targets.push(PlayerTarget {
            target: row.get("target"),
            accepted_revision: row.get("accepted_revision"),
            applied_revision: row.get("applied_revision"),
            preview,
        });
    }
    let pending=sqlx::query("SELECT id,target,status,safe_code FROM pending_commands WHERE target NOT LIKE 'scene:%' ORDER BY accept_sequence DESC LIMIT 100").fetch_all(&mut **tx).await.map_err(storage)?.into_iter().map(|r|PendingView{id:r.get("id"),target:r.get("target"),status:r.get("status"),safe_code:r.get("safe_code")}).collect();
    let mut theme_rows = sqlx::query(
        "SELECT id,text FROM (
             SELECT c.id,json_extract(c.payload,'$.value.text') text,c.accept_sequence ordering
             FROM pending_commands c JOIN management_target_scopes o ON o.target=c.target
             JOIN selected_observation_place s ON s.id=o.place_id
             WHERE c.status='Accepted' AND c.target LIKE 'theme:%'
               AND json_extract(payload,'$.kind')='Theme'
             UNION ALL
             SELECT p.command_id,p.text,COALESCE(c.accept_sequence,p.sequence)
             FROM selected_publication_pending p LEFT JOIN pending_commands c ON c.id=p.command_id
             WHERE p.kind='ThemeIntroduced'
         ) ORDER BY ordering DESC, id DESC LIMIT ?",
    )
    .bind((OBSERVATION_THEME_LIMIT + 1) as i64)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let themes_omitted = theme_rows.len() > OBSERVATION_THEME_LIMIT;
    theme_rows.truncate(OBSERVATION_THEME_LIMIT);
    let themes = theme_rows
        .into_iter()
        .rev()
        .map(|r| ThemeNotice {
            id: r.get("id"),
            text: r.get("text"),
        })
        .collect();
    Ok(ManagementProjection {
        editing_catalog,
        editing_memberships,
        targets,
        pending,
        themes,
        themes_omitted,
    })
}
