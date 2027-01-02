//! Typed resource command acceptance.
//! This prepares durable work only; the G2 boundary applies it separately.
use super::*;
use crate::generation2::Generation2Store;
use mederium_domain::{
    configuration::{AgentId, ObservationScope},
    Error,
};
use serde_json::{json, Value};
use sqlx::{Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
fn encode(value: &impl Serialize) -> Result<String, Error> {
    serde_json::to_string(value).map_err(|_| Error::InvalidInput)
}
impl ResourceChange {
    fn normalize(self) -> Result<Self, Error> {
        Ok(match self {
            Self::World(v) => Self::World(normalize_world(v)?),
            Self::Place(v) => Self::Place(normalize_place(v)?),
            Self::Agent(v) => Self::Agent(normalize_agent(v)?),
            Self::Connection(v) => Self::Connection(normalize_connection(v)?),
            Self::Profile(v) => Self::Profile(normalize_profile(v)?),
            Self::Member {
                agent_id,
                present,
                revision,
            } => {
                AgentId::parse(&agent_id)?;
                if revision < 0 {
                    return Err(Error::InvalidInput);
                }
                Self::Member {
                    agent_id,
                    present,
                    revision,
                }
            }
            Self::Theme { text } => {
                let text = crate::scene_storage::publication_input(&text)?.to_owned();
                Self::Theme { text }
            }
            Self::Scene {
                world_id,
                place_id,
                text,
            } => {
                ObservationScope::parse(&world_id, &place_id)?;
                Self::Scene {
                    world_id,
                    place_id,
                    text: crate::scene_storage::publication_input(&text)?.to_owned(),
                }
            }
        })
    }
    fn record(&self) -> Result<Value, Error> {
        match self {
            Self::World(v) => serde_json::to_value(v),
            Self::Place(v) => serde_json::to_value(v),
            Self::Agent(v) => serde_json::to_value(v),
            Self::Connection(v) => serde_json::to_value(v),
            Self::Profile(v) => serde_json::to_value(v),
            Self::Member {
                agent_id,
                present,
                revision,
            } => Ok(json!({"id":agent_id,"present":present,"revision":revision})),
            Self::Theme { .. } | Self::Scene { .. } => Ok(json!({"id":"append","revision":0})),
        }
        .map_err(|_| Error::InvalidInput)
    }
    fn target(&self, id: &str, command: &str) -> String {
        match self {
            Self::World(_) => format!("world:{id}"),
            Self::Place(_) => format!("place:{id}"),
            Self::Agent(_) => format!("agent:{id}"),
            Self::Connection(_) => format!("connection:{id}"),
            Self::Profile(_) => format!("profile:{id}"),
            Self::Member { .. } => format!("membership:{id}"),
            Self::Theme { .. } => format!("theme:{command}"),
            Self::Scene { .. } => format!("scene:{command}"),
        }
    }
    pub(crate) fn with_revision(&self, next: i64) -> Self {
        let mut copy = self.clone();
        match &mut copy {
            Self::World(v) => v.revision = next,
            Self::Place(v) => v.revision = next,
            Self::Agent(v) => v.revision = next,
            Self::Connection(v) => v.revision = next,
            Self::Profile(v) => v.revision = next,
            Self::Member { revision, .. } => *revision = next,
            Self::Theme { .. } | Self::Scene { .. } => {}
        }
        copy
    }
    fn validate_metadata_change(&self, registered: Option<&Self>) -> Result<(), Error> {
        let bodies = match (self, registered) {
            (Self::World(value), Some(Self::World(old))) => Some((&old.markdown, &value.markdown)),
            (Self::Agent(value), Some(Self::Agent(old))) => Some((&old.markdown, &value.markdown)),
            _ => None,
        };
        if let Some((old, value)) = bodies {
            // Body edits are committed directly by the stopped correction operation.
            // The management queue retains metadata commands and their payloads.
            if old != value {
                return Err(Error::Conflict);
            }
        }
        Ok(())
    }
    async fn initial(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
    ) -> Result<(i64, String), Error> {
        match self {
            Self::Member { agent_id, .. } => {
                let current: Option<(bool, i64)> =
                    sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
                        .bind(agent_id)
                        .fetch_optional(&mut **tx)
                        .await
                        .map_err(storage)?;
                let (present, revision) = current.unwrap_or((false, 0));
                return Ok((
                    revision,
                    encode(&Self::Member {
                        agent_id: agent_id.clone(),
                        present,
                        revision,
                    })?,
                ));
            }
            Self::Theme { .. } | Self::Scene { .. } => return Ok((0, encode(self)?)),
            _ => {}
        }
        let query = match self {
            Self::World(_) => "SELECT revision,data FROM worlds WHERE id=? AND NOT EXISTS(SELECT 1 FROM retired_worlds WHERE id=worlds.id)",
            Self::Place(_) => "SELECT revision,data FROM places WHERE id=?",
            Self::Agent(_) => "SELECT revision,data FROM agents WHERE id=?",
            Self::Connection(_) => "SELECT revision,data FROM connections WHERE id=?",
            Self::Profile(_) => "SELECT revision,data FROM active_model_profiles WHERE id=?",
            _ => return Err(Error::InvalidInput),
        };
        let existing: Option<(i64, String)> = sqlx::query_as(query)
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
        match existing {
            Some((revision, data)) => {
                let value: Value = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
                let mut tagged = serde_json::to_value(self).map_err(|_| Error::InvalidInput)?;
                tagged["value"] = value;
                Ok((revision, encode(&tagged)?))
            }
            None => Ok((0, "null".into())),
        }
    }
}
impl Generation2Store {
    pub async fn accept_resource_change(
        &self,
        id: &str,
        change: ResourceChange,
        expected_accepted: i64,
        expected_applied: i64,
    ) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::accept_resource_change_in(&mut tx, id, change, expected_accepted, expected_applied)
            .await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn accept_resource_change_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        change: ResourceChange,
        expected_accepted: i64,
        expected_applied: i64,
    ) -> Result<(), Error> {
        if id.is_empty() || id.len() > 100 {
            return Err(Error::InvalidInput);
        }
        // Fingerprint the original command before normalization. A replay cannot
        // silently replace either payload or the two caller-observed revisions.
        let fingerprint = encode(
            &json!({"change":change,"accepted":expected_accepted,"applied":expected_applied}),
        )?;
        let existing: Option<String> =
            sqlx::query_scalar("SELECT fingerprint FROM pending_commands WHERE id=?")
                .bind(id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        if let Some(old) = existing {
            return if old == fingerprint {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let change = change.normalize()?;
        let resident = match &change {
            ResourceChange::Agent(agent) => Some(agent.id.as_str()),
            ResourceChange::Member { agent_id, .. } => Some(agent_id.as_str()),
            _ => None,
        };
        if let Some(id) = resident {
            let deleted: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM resident_deletions WHERE agent_id=?)",
            )
            .bind(id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
            if deleted {
                return Err(Error::Conflict);
            }
        }
        match &change {
            ResourceChange::Profile(profile) => ensure_profile_not_retired(tx, &profile.id).await?,
            ResourceChange::Agent(agent) => {
                if let Some(profile) = &agent.model_profile_id {
                    ensure_profile_not_retired(tx, profile).await?;
                }
            }
            ResourceChange::Member {
                agent_id,
                present: true,
                ..
            } => {
                let can_invite: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM resident_placements l WHERE l.agent_id=?
                        AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=l.agent_id))",
                ).bind(agent_id).fetch_one(&mut **tx).await.map_err(storage)?;
                if !can_invite {
                    return Err(Error::Conflict);
                }
            }
            _ => {}
        }
        let record = change.record()?;
        let object_id = record["id"].as_str().ok_or(Error::InvalidInput)?;
        let target = change.target(object_id, id);
        let (initial, payload) = change.initial(tx, object_id).await?;
        sqlx::query(
            "INSERT INTO management_targets VALUES(?,?,?,?,?) ON CONFLICT(target) DO NOTHING",
        )
        .bind(&target)
        .bind(initial)
        .bind(initial)
        .bind(&payload)
        .bind(&payload)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        let scope = match &change {
            ResourceChange::World(world) => Some((world.id.clone(), None)),
            ResourceChange::Place(place) => Some((place.world_id.clone(), None)),
            ResourceChange::Agent(agent) => Some((agent.world_id.clone(), None)),
            ResourceChange::Member { agent_id, .. } => sqlx::query_as(
                "SELECT a.world_id,l.place_id FROM agents a
                    LEFT JOIN resident_placements l ON l.agent_id=a.id
                    WHERE a.id=? AND a.world_id IS NOT NULL AND l.place_id IS NOT NULL",
            )
            .bind(agent_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?,
            ResourceChange::Theme { .. } => {
                sqlx::query_as("SELECT world_id,id FROM selected_observation_place")
                    .fetch_optional(&mut **tx)
                    .await
                    .map_err(storage)?
            }
            ResourceChange::Scene {
                world_id, place_id, ..
            } => Some(
                sqlx::query_as(
                    "SELECT p.world_id,p.id FROM places p
                    WHERE p.world_id=? AND p.id=?
                      AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=p.world_id)",
                )
                .bind(world_id)
                .bind(place_id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?
                .ok_or(Error::Conflict)?,
            ),
            _ => None,
        };
        if let Some((world, place)) = scope {
            // A first-world command may be pending before the catalog row exists.
            sqlx::query(
                "INSERT INTO management_target_scopes(target,world_id,place_id)
                 SELECT ?,id,? FROM worlds WHERE id=? ON CONFLICT(target) DO NOTHING",
            )
            .bind(&target)
            .bind(place as Option<String>)
            .bind(world)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }
        let (accepted, applied, preview): (i64, i64, String) = sqlx::query_as("SELECT accepted_revision,applied_revision,preview FROM management_targets WHERE target=?")
            .bind(&target).fetch_one(&mut **tx).await.map_err(storage)?;
        let pending: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pending_commands WHERE target=? AND status='Accepted'",
        )
        .bind(&target)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        let registered: Option<ResourceChange> = if initial > 0 {
            serde_json::from_str(&payload).map_err(|_| Error::Storage)?
        } else if pending > 0 {
            serde_json::from_str(&preview).map_err(|_| Error::Storage)?
        } else {
            None
        };
        change.validate_metadata_change(registered.as_ref())?;
        let (next, before) = mederium_engine::management::accept_revision(
            accepted,
            applied,
            pending > 0,
            expected_accepted,
            expected_applied,
        )?;
        if record["revision"].as_i64() != Some(before) {
            return Err(Error::Conflict);
        }
        sqlx::query("INSERT INTO pending_commands(id,fingerprint,target,before_revision,after_revision,payload,status) VALUES(?,?,?,?,?,?,'Accepted')")
            .bind(id).bind(fingerprint).bind(&target).bind(before).bind(next).bind(encode(&change)?).execute(&mut **tx).await.map_err(storage)?;
        sqlx::query("UPDATE management_targets SET accepted_revision=?,preview=? WHERE target=?")
            .bind(next)
            .bind(encode(&change.with_revision(next))?)
            .bind(target)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(())
    }
}
