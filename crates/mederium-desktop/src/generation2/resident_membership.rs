//! Store-wide resident management. These commands never acquire a network permit.
use super::*;
use mederium_domain::configuration::{AgentId, WorldId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{Row, Sqlite, Transaction};
use uuid::Uuid;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResidentDefinitionChange {
    id: String,
    revision: i64,
    name: String,
    markdown: String,
    icon_data_url: Option<String>,
    model_profile_id: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum MembershipChange {
    Unassign,
    World {
        world_id: String,
        world_revision: i64,
    },
    Place {
        destination: crate::resident_transfer::DestinationGuard,
    },
    Unplace,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedResident {
    definition: Value,
    world_id: Option<String>,
    place_id: Option<String>,
    present: bool,
    membership_revision: Option<i64>,
    assessment_state: String,
}

pub(crate) async fn list_in(
    tx: &mut Transaction<'_, Sqlite>,
) -> Result<Vec<ManagedResident>, Error> {
    sqlx::query(
        "SELECT json_object('id',a.id,'revision',a.revision,'worldId',a.world_id,
                    'name',a.data->>'name',
                    'markdown',CASE WHEN a.world_id IS NULL THEN a.data->>'markdown' END,
                    'iconDataUrl',CASE WHEN a.world_id IS NULL THEN a.data->>'iconDataUrl' END,
                    'modelProfileId',a.model_profile_id),
                a.world_id,p.place_id,COALESCE(m.present,0),m.revision,COALESCE(r.state,'Pending')
         FROM agents a LEFT JOIN resource_residents r ON r.agent_id=a.id
         LEFT JOIN memberships m ON m.agent_id=a.id LEFT JOIN resident_placements p ON p.agent_id=a.id
         WHERE NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id)
           AND NOT EXISTS(SELECT 1 FROM resident_deletions x WHERE x.agent_id=a.id)
         ORDER BY a.data->>'name',a.id",
    )
    .fetch_all(&mut **tx).await.map_err(storage)?
    .into_iter().map(|row| Ok(ManagedResident {
        definition: serde_json::from_str(row.try_get(0).map_err(storage)?).map_err(|_| Error::Storage)?,
        world_id: row.try_get(1).map_err(storage)?,
        place_id: row.try_get(2).map_err(storage)?,
        present: row.try_get(3).map_err(storage)?,
        membership_revision: row.try_get(4).map_err(storage)?,
        assessment_state: row.try_get(5).map_err(storage)?,
    })).collect()
}

impl Generation2Store {
    pub(crate) async fn save_managed_resident(
        &self,
        operation: Uuid,
        mut definition: ResidentDefinitionChange,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        if operation.is_nil() || definition.id.is_empty() || definition.revision < 0 {
            return Err(Error::InvalidInput);
        }
        catalog::normalize_resident_definition(
            &mut definition.id,
            &definition.name,
            &definition.markdown,
            definition.revision,
            definition.model_profile_id.as_deref(),
            &mut definition.icon_data_url,
        )?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let kind = "SaveManagedResident";
        let request = fingerprint(&definition)?;
        let operation = operation.to_string();
        if replayed(&mut tx, &operation, kind, &request).await? {
            return Ok(());
        }
        require_quiet(&mut tx).await?;
        let world = if definition.revision == 0 {
            None
        } else {
            let current = resident_in(&mut tx, &definition.id, definition.revision).await?;
            // Body corrections keep the existing review flow and its own version check.
            if current.markdown != definition.markdown {
                return Err(Error::Conflict);
            }
            current.world
        };
        authorize()?;
        let mut data = serde_json::to_value(&definition).map_err(|_| Error::Storage)?;
        data["worldId"] = json!(world);
        if definition.revision == 0 {
            catalog::write_record(&mut tx, Table::Agent, &data).await?;
        } else {
            let previous: i64 = sqlx::query_scalar(
                "SELECT coalesce((SELECT accepted_revision FROM management_targets WHERE target=?),?)",
            ).bind(format!("agent:{}", definition.id)).bind(definition.revision)
                .fetch_one(&mut *tx).await.map_err(storage)?;
            let next = previous
                .max(definition.revision)
                .checked_add(1)
                .ok_or(Error::Overflow)?;
            catalog::write_catalog_record(&mut tx, Table::Agent, data, next).await?;
        }
        management::register_resident(
            &mut tx,
            world.as_deref(),
            &definition.id,
            &definition.markdown,
        )
        .await?;
        if definition.revision != 0 {
            synchronize_definition_target(&mut tx, &definition.id).await?;
        }
        record(&mut tx, &operation, kind, &request, &definition.id).await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn change_resident_membership(
        &self,
        operation: Uuid,
        id: &str,
        revision: i64,
        change: &MembershipChange,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        AgentId::parse(id)?;
        if operation.is_nil() || revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let operation = operation.to_string();
        let kind = "ChangeResidentMembership";
        let request = fingerprint(&(id, revision, change))?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if replayed(&mut tx, &operation, kind, &request).await? {
            return Ok(());
        }
        require_quiet(&mut tx).await?;
        let current = resident_in(&mut tx, id, revision).await?;
        let (world, place) = match change {
            MembershipChange::Unassign => (None, None),
            MembershipChange::World {
                world_id,
                world_revision,
            } => {
                WorldId::parse(world_id)?;
                let matches: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM worlds w WHERE w.id=? AND w.revision=?
                     AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id))",
                )
                .bind(world_id)
                .bind(world_revision)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
                if !matches {
                    return Err(Error::Conflict);
                }
                (Some(world_id.as_str()), None)
            }
            MembershipChange::Place { destination } => {
                // Placement carries the parent world, so a resident may move to a
                // place in another world in one transaction. The current world's
                // revisions still guard the source and can never equal the target.
                let same_world = current.world.as_deref() == Some(destination.world_id.as_str());
                super::resident_transfer::check_scope(&mut tx, destination, false).await?;
                let place_world: Option<(String, i64)> = sqlx::query_as(
                    "SELECT world_id,revision FROM places WHERE id=? AND revision=?",
                )
                .bind(&destination.place_id)
                .bind(destination.place_revision)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
                if place_world.as_ref().map(|(id, _)| id.as_str())
                    != Some(destination.world_id.as_str())
                    || (!same_world && place_world.is_none())
                {
                    return Err(Error::Conflict);
                }
                (
                    Some(destination.world_id.as_str()),
                    Some(destination.place_id.as_str()),
                )
            }
            MembershipChange::Unplace => (current.world.as_deref(), None),
        };
        if world == current.world.as_deref() && place == current.place.as_deref() {
            return Err(Error::Conflict);
        }
        if let Some(source) = &current.world {
            super::resident_capture::check_resident_quiescent(&mut tx, source, id).await?;
        }
        authorize()?;
        if let Some(source_place) = current.place.as_deref() {
            depart_in(
                &mut tx,
                id,
                Some((source_place, &current.name, &operation, &request)),
            )
            .await?;
        }
        set_location_in(&mut tx, id, revision, world, place).await?;
        if let Some(destination) = place {
            // Placement is the participation intent: a placed resident is
            // present again without a separate invitation.
            join_in(
                &mut tx,
                id,
                destination,
                Some((&current.name, &operation, &request)),
            )
            .await?;
        }
        record(&mut tx, &operation, kind, &request, id).await?;
        tx.commit().await.map_err(storage)
    }
}

struct ResidentState {
    world: Option<String>,
    place: Option<String>,
    name: String,
    markdown: String,
}

async fn resident_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    revision: i64,
) -> Result<ResidentState, Error> {
    let row = sqlx::query(
        "SELECT a.world_id,p.place_id,a.data->>'name',a.data->>'markdown'
         FROM agents a LEFT JOIN resident_placements p ON p.agent_id=a.id
         WHERE a.id=? AND a.revision=?
           AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id)
           AND NOT EXISTS(SELECT 1 FROM resident_deletions x WHERE x.agent_id=a.id)
           AND NOT EXISTS(SELECT 1 FROM place_checkpoints c WHERE c.place_id=p.place_id
               AND (c.lifecycle NOT IN ('Stopped','Paused') OR c.run_intent<>0))",
    )
    .bind(id)
    .bind(revision)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?
    .ok_or(Error::Conflict)?;
    Ok(ResidentState {
        world: row.try_get(0).map_err(storage)?,
        place: row.try_get(1).map_err(storage)?,
        name: row.try_get(2).map_err(storage)?,
        markdown: row.try_get(3).map_err(storage)?,
    })
}

pub(crate) async fn require_quiet(tx: &mut Transaction<'_, Sqlite>) -> Result<(), Error> {
    let ready: bool = sqlx::query_scalar(
        "SELECT lifecycle='Stopped' AND run_intent=0
         AND NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)
         AND NOT EXISTS(SELECT 1 FROM pending_commands WHERE status='Accepted')
         FROM checkpoint WHERE singleton=1",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !ready {
        return Err(Error::GateClosed);
    }
    Ok(())
}

pub(super) async fn depart_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    publication: Option<(&str, &str, &str, &str)>,
) -> Result<(), Error> {
    for statement in [
        "DELETE FROM current_activity_kinds WHERE agent_id=?",
        "DELETE FROM current_activities WHERE agent_id=?",
    ] {
        sqlx::query(statement)
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    let present: Option<bool> =
        sqlx::query_scalar("SELECT present FROM memberships WHERE agent_id=?")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    if let Some((place, name, command, request)) = publication.filter(|_| present == Some(true)) {
        crate::scene_storage::save_receipt(tx, command, request).await?;
        let sequence: i64 = sqlx::query_scalar(
            "INSERT INTO publication_pending(command_id,kind,text,subject_agent_id)
             VALUES(?,'AgentLeft',?,?) RETURNING sequence",
        )
        .bind(command)
        .bind(name)
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        sqlx::query(
            "INSERT INTO management_receipt_scopes(command_id,world_id)
            SELECT ?,world_id FROM places WHERE id=?
            ON CONFLICT(command_id) DO UPDATE SET world_id=excluded.world_id",
        )
        .bind(command)
        .bind(place)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        sqlx::query("UPDATE publication_places SET place_id=? WHERE sequence=?")
            .bind(place)
            .bind(sequence)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    if present.is_some() {
        let target = format!("membership:{id}");
        let revision: i64 = sqlx::query_scalar(
            "UPDATE memberships SET present=0,
             revision=1+max(revision,COALESCE((SELECT accepted_revision FROM management_targets WHERE target=?),0))
             WHERE agent_id=? RETURNING revision",
        ).bind(&target).bind(id).fetch_one(&mut **tx).await.map_err(storage)?;
        let change =
            json!({"kind":"Member","value":{"agentId":id,"present":false,"revision":revision}});
        sync_target_in(tx, &target, revision, change).await?;
    }
    sqlx::query("DELETE FROM resident_placements WHERE agent_id=?")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

/// A placed resident participates without a separate invitation. The row is
/// created for unaffiliated intake residents and only flipped to present.
pub(super) async fn join_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    place: &str,
    publication: Option<(&str, &str, &str)>,
) -> Result<(), Error> {
    let row: Option<(i64, bool)> =
        sqlx::query_as("SELECT revision,present FROM memberships WHERE agent_id=?")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    let Some((_, present)) = row else {
        return Ok(());
    };
    if present {
        return Ok(());
    }
    let target = format!("membership:{id}");
    let revision: i64 = sqlx::query_scalar(
        "UPDATE memberships SET present=1,
         revision=1+max(revision,COALESCE((SELECT accepted_revision FROM management_targets WHERE target=?),0))
         WHERE agent_id=? RETURNING revision",
    )
    .bind(&target)
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some((name, command, request)) = publication {
        let command = format!("{command}:joined");
        let command = command.as_str();
        crate::scene_storage::save_receipt(tx, command, request).await?;
        let sequence: i64 = sqlx::query_scalar(
            "INSERT INTO publication_pending(command_id,kind,text,subject_agent_id)
             VALUES(?,'AgentJoined',?,?) RETURNING sequence",
        )
        .bind(command)
        .bind(name)
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        sqlx::query(
            "INSERT INTO management_receipt_scopes(command_id,world_id)
            SELECT ?,world_id FROM places WHERE id=?
            ON CONFLICT(command_id) DO UPDATE SET world_id=excluded.world_id",
        )
        .bind(command)
        .bind(place)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        sqlx::query("UPDATE publication_places SET place_id=? WHERE sequence=?")
            .bind(place)
            .bind(sequence)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    let change =
        json!({"kind":"Member","value":{"agentId":id,"present":true,"revision":revision}});
    sync_target_in(tx, &target, revision, change).await?;
    Ok(())
}

pub(super) async fn set_location_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    revision: i64,
    world: Option<&str>,
    place: Option<&str>,
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO resident_memory_cursors(agent_id,high_water)
        SELECT ?1,coalesce((SELECT max(t.number) FROM experienced_turns x
            JOIN simulation_turns t ON t.id=x.turn_id WHERE x.agent_id=?1),0)
        WHERE NOT EXISTS(SELECT 1 FROM resident_memory_cursors WHERE agent_id=?1)",
    )
    .bind(id)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    let target = format!("agent:{id}");
    let updated = sqlx::query(
        "UPDATE agents SET revision=1+max(revision,COALESCE((SELECT accepted_revision FROM management_targets WHERE target=?1),0)),
            world_id=?2, data=json_set(data,'$.worldId',?2,'$.revision',
                1+max(revision,COALESCE((SELECT accepted_revision FROM management_targets WHERE target=?1),0)))
         WHERE id=?3 AND revision=?4",
    ).bind(&target).bind(world).bind(id).bind(revision).execute(&mut **tx).await.map_err(storage)?;
    if updated.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    synchronize_definition_target(tx, id).await?;
    if let Some(place) = place {
        management::place_agent(tx, id, place).await?;
    }
    sqlx::query("DELETE FROM management_target_scopes WHERE target IN (?1,'membership:'||?2)")
        .bind(&target)
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    if let Some(world) = world {
        sqlx::query(
            "INSERT INTO management_target_scopes
             SELECT target,?1,?2 FROM management_targets WHERE target IN (?3,'membership:'||?4)",
        )
        .bind(world)
        .bind(place)
        .bind(target)
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    }
    Ok(())
}

async fn synchronize_definition_target(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> Result<(), Error> {
    let (revision, data): (i64, String) =
        sqlx::query_as("SELECT revision,data FROM agents WHERE id=?")
            .bind(id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    let data: Value = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
    sync_target_in(
        tx,
        &format!("agent:{id}"),
        revision,
        json!({"kind":"Agent","value":data}),
    )
    .await
}

async fn sync_target_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &str,
    revision: i64,
    change: Value,
) -> Result<(), Error> {
    sqlx::query(
        "UPDATE management_targets SET accepted_revision=?1,applied_revision=?1,
         applied_payload=?2,preview=?2 WHERE target=?3",
    )
    .bind(revision)
    .bind(change.to_string())
    .bind(target)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(())
}

pub(super) fn fingerprint(value: &impl Serialize) -> Result<String, Error> {
    Ok(json!({"fingerprint": super::scene::hash(value)?}).to_string())
}

pub(super) async fn replayed(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    kind: &str,
    request: &str,
) -> Result<bool, Error> {
    let previous: Option<(String, String)> =
        sqlx::query_as("SELECT operation,request FROM resource_commands WHERE id=?")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    if let Some((operation, recorded)) = previous {
        return if operation == kind && recorded == request {
            Ok(true)
        } else {
            Err(Error::Conflict)
        };
    }
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM local_resident_transfers WHERE id=?1)
            OR EXISTS(SELECT 1 FROM pending_commands WHERE id=?1)
            OR EXISTS(SELECT 1 FROM management_receipts WHERE id=?1)",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if used {
        return Err(Error::Conflict);
    }
    Ok(false)
}

pub(super) async fn record(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    kind: &str,
    request: &str,
    resident: &str,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO resource_commands VALUES(?,?,?,?)")
        .bind(id)
        .bind(kind)
        .bind(request)
        .bind(json!({"agentId":resident}).to_string())
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
