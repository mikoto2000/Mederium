//! Atomic resource catalog/Pending identity and safe-boundary management.
use super::*;
use crate::{catalog::*, resource_management::ResourceChange};
use mederium_domain::configuration::AgentId;
use serde_json::json;
use sqlx::{Row, Sqlite, Transaction};
#[derive(Clone, Copy, serde::Deserialize)]
pub enum DefinitionTarget {
    World,
    Soul,
}

impl Generation2Store {
    pub(crate) async fn correct_definition(
        &self,
        kind: DefinitionTarget,
        id: &str,
        revision: i64,
        markdown: &str,
    ) -> Result<(), Error> {
        self.correct_definition_guarded(kind, id, revision, markdown, None, || Ok(()))
            .await
    }

    pub(crate) async fn correct_definition_guarded(
        &self,
        kind: DefinitionTarget,
        id: &str,
        revision: i64,
        markdown: &str,
        garden_accepted: Option<i64>,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let stopped: bool = sqlx::query_scalar(
            "SELECT lifecycle='Stopped' AND run_intent=0 AND NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL) FROM checkpoint WHERE singleton=1",
        ).fetch_one(&mut *tx).await.map_err(storage)?;
        if !stopped {
            return Err(Error::GateClosed);
        }
        let (table, query, target) = match kind {
            DefinitionTarget::World => (
                Table::World,
                if garden_accepted.is_some() {
                    "SELECT data FROM worlds WHERE id=? AND revision=? AND NOT EXISTS(SELECT 1 FROM retired_worlds WHERE id=worlds.id)"
                } else {
                    "SELECT data FROM worlds WHERE singleton=1 AND id=? AND revision=?"
                },
                format!("world:{id}"),
            ),
            DefinitionTarget::Soul => (
                Table::Agent,
                "SELECT a.data FROM agents a
                 WHERE a.id=? AND a.revision=?
                   AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id)
                   AND NOT EXISTS(SELECT 1 FROM resident_deletions x WHERE x.agent_id=a.id)",
                format!("agent:{id}"),
            ),
        };
        let row: String = sqlx::query_scalar(query)
            .bind(id)
            .bind(revision)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::Conflict)?;
        let mut value: serde_json::Value =
            serde_json::from_str(&row).map_err(|_| Error::Storage)?;
        let unchanged = value["markdown"].as_str() == Some(markdown);
        if unchanged && garden_accepted.is_none() {
            return Ok(());
        }
        value["markdown"] = markdown.into();
        let change_kind = match kind {
            DefinitionTarget::World => {
                normalize_world(
                    serde_json::from_value(value.clone()).map_err(|_| Error::Storage)?,
                )?;
                "World"
            }
            DefinitionTarget::Soul => {
                let mut id = id.to_owned();
                let mut icon = value["iconDataUrl"].as_str().map(str::to_owned);
                normalize_resident_definition(
                    &mut id,
                    value["name"].as_str().ok_or(Error::Storage)?,
                    markdown,
                    revision,
                    value["modelProfileId"].as_str(),
                    &mut icon,
                )?;
                "Agent"
            }
        };
        let versions: Option<(i64, i64, bool)> = sqlx::query_as(
            "SELECT accepted_revision, applied_revision, EXISTS(SELECT 1 FROM pending_commands p WHERE p.target=t.target AND p.status='Accepted') FROM management_targets t WHERE target=?",
        ).bind(&target).fetch_optional(&mut *tx).await.map_err(storage)?;
        let accepted = match versions {
            Some((accepted, applied, false)) if applied == revision => accepted,
            Some(_) => return Err(Error::Conflict),
            None => revision,
        };
        if garden_accepted.is_some_and(|expected| expected != accepted) {
            return Err(Error::Conflict);
        }
        authorize()?;
        if unchanged {
            return Ok(());
        }
        let next = accepted.checked_add(1).ok_or(Error::Overflow)?;
        write_catalog_record(&mut tx, table, value.clone(), next).await?;
        if versions.is_some() {
            value["revision"] = next.into();
            let payload = json!({"kind":change_kind,"value":value}).to_string();
            sqlx::query("UPDATE management_targets SET accepted_revision=?,applied_revision=?,preview=?,applied_payload=? WHERE target=?")
                .bind(next).bind(next).bind(&payload).bind(&payload).bind(target)
                .execute(&mut *tx).await.map_err(storage)?;
        }
        tx.commit().await.map_err(storage)
    }

    pub async fn register_samples(&self, draft: SampleDraft) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let replacement: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM retired_worlds)")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        let sample_id = |first: &str| {
            if replacement {
                uuid::Uuid::new_v4().to_string()
            } else {
                first.to_owned()
            }
        };
        let world = normalize_world(WorldDto {
            id: sample_id("11111111-1111-4111-8111-111111111111"),
            name: draft.world.name,
            markdown: draft.world.markdown,
            revision: 0,
            interval_seconds: 180,
        })?;
        let place = normalize_place(PlaceDto {
            id: sample_id("22222222-2222-4222-8222-222222222222"),
            world_id: world.id.clone(),
            name: draft.place.name,
            markdown: draft.place.markdown,
            revision: 0,
        })?;
        let agents = draft
            .agents
            .into_iter()
            .zip([
                "33333333-3333-4333-8333-333333333333",
                "44444444-4444-4444-8444-444444444444",
                "55555555-5555-4555-8555-555555555555",
            ])
            .map(|(d, id)| {
                normalize_agent(AgentDto {
                    id: sample_id(id),
                    world_id: world.id.clone(),
                    name: d.name,
                    markdown: d.markdown,
                    revision: 0,
                    icon_data_url: None,
                    model_profile_id: None,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::register_definitions_in(&mut tx, world, place, agents).await?;
        tx.commit().await.map_err(storage)
    }

    #[cfg(all(test, feature = "experiment-dev"))]
    pub(crate) async fn register_definitions(
        &self,
        world: WorldDto,
        place: PlaceDto,
        agents: Vec<AgentDto>,
    ) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::register_definitions_in(&mut tx, world, place, agents).await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn register_definitions_in(
        tx: &mut Transaction<'_, Sqlite>,
        world: WorldDto,
        place: PlaceDto,
        agents: Vec<AgentDto>,
    ) -> Result<(), Error> {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds WHERE singleton=1")
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        if count != 0 {
            return Err(Error::Conflict);
        }
        write_record(tx, Table::World, &world).await?;
        write_record(tx, Table::Place, &place).await?;
        for agent in agents {
            write_record(tx, Table::Agent, &agent).await?;
            register_agent(tx, &agent).await?;
            place_agent(tx, &agent.id, &place.id).await?;
        }
        Ok(())
    }
    pub async fn apply_resource_management_boundary(&self) -> Result<(), Error> {
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::apply_resource_management_boundary_in(&mut tx).await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn apply_resource_management_boundary_in(
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<(), Error> {
        Self::apply_management_targets_in(tx, None).await
    }

    pub(crate) async fn apply_management_targets_in(
        tx: &mut Transaction<'_, Sqlite>,
        only_target: Option<&str>,
    ) -> Result<(), Error> {
        let active: i64 =
            sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE outcome IS NULL")
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        if active != 0 {
            return Err(Error::Conflict);
        }
        let rows=sqlx::query("SELECT id,target,before_revision,after_revision,payload FROM pending_commands WHERE status='Accepted' AND (? IS NULL OR target=?) ORDER BY accept_sequence").bind(only_target).bind(only_target).fetch_all(&mut **tx).await.map_err(storage)?;
        for row in rows {
            let id: String = row.get(0);
            let target: String = row.get(1);
            let before: i64 = row.get(2);
            let next: i64 = row.get(3);
            let payload: String = row.get(4);
            let applied: i64 = sqlx::query_scalar(
                "SELECT applied_revision FROM management_targets WHERE target=?",
            )
            .bind(&target)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
            let (status, code) = if applied != before {
                ("DependencyFailed", Some("Conflict"))
            } else {
                sqlx::raw_sql("SAVEPOINT apply_command")
                    .execute(&mut **tx)
                    .await
                    .map_err(storage)?;
                let change: ResourceChange =
                    serde_json::from_str(&payload).map_err(|_| Error::Storage)?;
                match apply(tx, &change, &id, next).await {
                    Ok(()) => {
                        sqlx::query("UPDATE management_targets SET applied_revision=?,applied_payload=? WHERE target=?")
                            .bind(next).bind(serde_json::to_string(&change.with_revision(next)).map_err(|_| Error::Storage)?).bind(&target).execute(&mut **tx).await.map_err(storage)?;
                        sqlx::raw_sql("RELEASE apply_command")
                            .execute(&mut **tx)
                            .await
                            .map_err(storage)?;
                        ("Applied", None)
                    }
                    Err(Error::Conflict | Error::InvalidInput | Error::Overflow) => {
                        sqlx::raw_sql("ROLLBACK TO apply_command; RELEASE apply_command")
                            .execute(&mut **tx)
                            .await
                            .map_err(storage)?;
                        ("Rejected", Some("Conflict"))
                    }
                    Err(error) => return Err(error),
                }
            };
            sqlx::query("UPDATE pending_commands SET status=?,safe_code=? WHERE id=?")
                .bind(status)
                .bind(code)
                .bind(&id)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        // Completed failed chains retain their accepted history, but preview rebases
        // to the effective applied value. A new command must name both revisions.
        sqlx::query("UPDATE management_targets SET preview=applied_payload WHERE (? IS NULL OR target=?) AND NOT EXISTS(SELECT 1 FROM pending_commands p WHERE p.target=management_targets.target AND p.status='Accepted')")
            .bind(only_target).bind(only_target).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }
}
pub(super) async fn register_agent(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &AgentDto,
) -> Result<(), Error> {
    register_resident(tx, Some(&agent.world_id), &agent.id, &agent.markdown).await
}
pub(super) async fn register_resident(
    tx: &mut Transaction<'_, Sqlite>,
    world: Option<&str>,
    id: &str,
    markdown: &str,
) -> Result<(), Error> {
    ResourceLedger::register_resident_in(tx, world, id, markdown).await?;
    sqlx::query("INSERT INTO memberships VALUES(?,0,1) ON CONFLICT(agent_id) DO NOTHING")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
pub(super) async fn place_agent(
    tx: &mut Transaction<'_, Sqlite>,
    resident: &str,
    place: &str,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO resident_placements(agent_id,place_id) VALUES(?,?)")
        .bind(resident)
        .bind(place)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
async fn apply(
    tx: &mut Transaction<'_, Sqlite>,
    change: &ResourceChange,
    id: &str,
    next: i64,
) -> Result<(), Error> {
    match change {
        ResourceChange::Theme { text } => crate::scene_storage::apply_theme(tx, id, text).await,
        ResourceChange::Scene {
            world_id,
            place_id,
            text,
        } => crate::scene_storage::apply_scene(tx, id, world_id, place_id, text).await,
        ResourceChange::Member {
            agent_id,
            present,
            revision,
        } => apply_member(tx, id, agent_id, *present, *revision, next).await,
        ResourceChange::World(v) => write_record_at(tx, Table::World, v, next).await,
        ResourceChange::Place(v) => write_record_at(tx, Table::Place, v, next).await,
        ResourceChange::Connection(v) => write_record_at(tx, Table::Connection, v, next).await,
        ResourceChange::Profile(v) => write_record_at(tx, Table::Profile, v, next).await,
        ResourceChange::Agent(v) => {
            write_record_at(tx, Table::Agent, v, next).await?;
            register_agent(tx, v).await
        }
    }
}
async fn apply_member(
    tx: &mut Transaction<'_, Sqlite>,
    command: &str,
    agent: &str,
    present: bool,
    revision: i64,
    next: i64,
) -> Result<(), Error> {
    AgentId::parse(agent)?;
    if revision < 0 || command.is_empty() {
        return Err(Error::InvalidInput);
    }
    let fingerprint = serde_json::to_string(
        &json!({"agent":agent,"present":present,"revision":revision,"next":next}),
    )
    .map_err(|_| Error::Storage)?;
    if crate::scene_storage::receipt_exists(tx, command, &fingerprint).await? {
        return Ok(());
    }

    let row: Option<(bool, i64)> =
        sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
            .bind(agent)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    if row.map(|r| r.1).unwrap_or(0) != revision {
        return Err(Error::Conflict);
    }
    let name: String = sqlx::query_scalar(
        "SELECT a.data->>'name' FROM agents a WHERE a.id=?
                AND (NOT ? OR EXISTS(SELECT 1 FROM resident_placements l WHERE l.agent_id=a.id))
                AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)",
    )
    .bind(agent)
    .bind(present)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?
    .ok_or(Error::InvalidInput)?;
    if next <= revision {
        return Err(Error::Conflict);
    }
    sqlx::query("INSERT INTO memberships VALUES(?,?,?) ON CONFLICT(agent_id) DO UPDATE SET present=excluded.present,revision=excluded.revision")
            .bind(agent).bind(present).bind(next).execute(&mut **tx).await.map_err(storage)?;
    crate::scene_storage::save_receipt(tx, command, &fingerprint).await?;
    if row.map(|r| r.0).unwrap_or(false) != present {
        sqlx::query("INSERT INTO publication_pending(command_id,kind,text,subject_agent_id) VALUES(?,?,?,?)")
                .bind(command).bind(if present {"AgentJoined"} else {"AgentLeft"}).bind(name).bind(agent).execute(&mut **tx).await.map_err(storage)?;
    }
    Ok(())
}
