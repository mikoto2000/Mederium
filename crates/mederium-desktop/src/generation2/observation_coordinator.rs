use super::*;
use crate::resident_transfer::DestinationGuard;
use mederium_domain::configuration::{ObservationScope, PlaceId, WorldId};
use serde::Serialize;
use sqlx::{Row, Sqlite, Transaction};
use std::collections::HashMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservationWorldOption {
    id: String,
    name: String,
    revision: i64,
    selected_place_id: Option<String>,
    places: Vec<ObservationPlaceOption>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ObservationPlaceOption {
    id: String,
    name: String,
    revision: i64,
    participants: Vec<ObservationParticipant>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ObservationParticipant {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon_data_url: Option<String>,
}

pub(crate) async fn options_in(
    tx: &mut Transaction<'_, Sqlite>,
) -> Result<Vec<ObservationWorldOption>, Error> {
    let rows = sqlx::query(
        "SELECT w.id AS world_id,w.data->>'name' AS world_name,w.revision AS world_revision,
                s.place_id AS selected_place,p.id AS place_id,p.data->>'name' AS place_name,
                p.revision AS place_revision
         FROM worlds w LEFT JOIN world_selected_places s ON s.world_id=w.id
         LEFT JOIN places p ON p.world_id=w.id
         WHERE NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)
         ORDER BY world_name,w.id,place_name,p.id",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut participants: HashMap<String, Vec<ObservationParticipant>> = HashMap::new();
    // The selected world's icons are already included in the same snapshot's catalog.
    for row in sqlx::query(
        "SELECT p.id AS place_id,a.id,a.data->>'name' AS name,
                CASE WHEN w.singleton=1 THEN NULL ELSE a.data->>'iconDataUrl' END AS icon
         FROM memberships m JOIN agents a ON a.id=m.agent_id
         JOIN resident_placements l ON l.agent_id=a.id
         JOIN places p ON p.id=l.place_id AND p.world_id=a.world_id
         JOIN worlds w ON w.id=p.world_id
         WHERE m.present=1
           AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)
           AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)
         ORDER BY p.id,name,a.id",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?
    {
        participants
            .entry(row.get("place_id"))
            .or_default()
            .push(ObservationParticipant {
                id: row.get("id"),
                name: row.get("name"),
                icon_data_url: row.get("icon"),
            });
    }
    let mut worlds: Vec<ObservationWorldOption> = Vec::new();
    for row in rows {
        let world_id: String = row.get("world_id");
        if worlds.last().is_none_or(|world| world.id != world_id) {
            worlds.push(ObservationWorldOption {
                id: world_id,
                name: row.get("world_name"),
                revision: row.get("world_revision"),
                selected_place_id: row.get("selected_place"),
                places: Vec::new(),
            });
        }
        if let Some(id) = row.get::<Option<String>, _>("place_id") {
            worlds
                .last_mut()
                .ok_or(Error::InvariantViolation)?
                .places
                .push(ObservationPlaceOption {
                    participants: participants.remove(&id).unwrap_or_default(),
                    id,
                    name: row.get("place_name"),
                    revision: row.get("place_revision"),
                });
        }
    }
    Ok(worlds)
}

pub(super) async fn record_dormant_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &ObservationScope,
) -> Result<(), Error> {
    sqlx::query(
        "UPDATE place_checkpoints SET lifecycle='Dormant' WHERE place_id=?
         AND EXISTS(SELECT 1 FROM places p WHERE p.id=place_id AND p.world_id=?)",
    )
    .bind(scope.place_id.as_str())
    .bind(scope.world_id.as_str())
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query(
        "UPDATE checkpoint SET lifecycle='Dormant' WHERE singleton=1
         AND EXISTS(SELECT 1 FROM selected_observation_place WHERE id=? AND world_id=?)",
    )
    .bind(scope.place_id.as_str())
    .bind(scope.world_id.as_str())
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(())
}

/// The coordinator projects one resting place into the current runtime.
pub(crate) struct SelectedRun {
    pub lifecycle: String,
    pub interval_ms: u64,
}

impl Generation2Store {
    pub(crate) async fn create_observation_world(
        &self,
        world: WorldDto,
        place: PlaceDto,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        if world.id.is_empty()
            || world.id != place.world_id
            || world.revision != 0
            || place.revision != 0
        {
            return Err(Error::InvalidInput);
        }
        let world = catalog::normalize_world(world)?;
        let place = catalog::normalize_place(place)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        crate::storage::ensure_stopped_in(&mut tx).await?;
        authorize()?;
        catalog::write_record(&mut tx, Table::World, &world).await?;
        catalog::write_record(&mut tx, Table::Place, &place).await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn create_observation_place(
        &self,
        world_id: &str,
        world_revision: i64,
        place: PlaceDto,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        if place.revision != 0 || place.world_id != world_id {
            return Err(Error::InvalidInput);
        }
        let place = catalog::normalize_place(place)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let writable: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                 SELECT 1 FROM worlds w WHERE w.id=? AND w.revision=?
                   AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)
             ) AND NOT EXISTS(
                 SELECT 1 FROM pending_commands WHERE target=? AND status='Accepted'
             )",
        )
        .bind(world_id)
        .bind(world_revision)
        .bind(format!("place:{}", place.id))
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if !writable {
            return Err(Error::Conflict);
        }
        authorize()?;
        catalog::write_record(&mut tx, Table::Place, &place).await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn select_observation_scope(
        &self,
        destination: &DestinationGuard,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<Option<SelectedRun>, Error> {
        WorldId::parse(&destination.world_id)?;
        PlaceId::parse(&destination.place_id)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let explicitly_stopped: bool =
            sqlx::query_scalar("SELECT lifecycle='Stopped' FROM checkpoint WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if !explicitly_stopped {
            return Err(Error::GateClosed);
        }
        let pending: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pending_commands WHERE status='Accepted')",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if pending {
            return Err(Error::Conflict);
        }
        let (lifecycle, intent, opened, selected, interval): (String, bool, bool, bool, u64) = sqlx::query_as(
            "SELECT c.lifecycle,c.run_intent,c.opened_once,
                    EXISTS(SELECT 1 FROM selected_observation_place s WHERE s.id=p.id),
                    w.data->>'intervalSeconds'
             FROM places p JOIN worlds w ON w.id=p.world_id JOIN place_checkpoints c ON c.place_id=p.id
             WHERE w.id=? AND w.revision=? AND p.id=? AND p.revision=?
               AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)",
        )
        .bind(&destination.world_id)
        .bind(destination.world_revision)
        .bind(&destination.place_id)
        .bind(destination.place_revision)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(Error::Conflict)?;
        if selected {
            return Ok(None);
        }
        if intent || !matches!(lifecycle.as_str(), "Stopped" | "Paused") || interval == 0 {
            return Err(Error::GateClosed);
        }
        let interval_ms = interval.checked_mul(1000).ok_or(Error::Overflow)?;
        authorize()?;
        sqlx::query("UPDATE worlds SET singleton=NULL WHERE singleton=1 AND id<>?")
            .bind(&destination.world_id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("UPDATE worlds SET singleton=1 WHERE id=? AND singleton IS NULL")
            .bind(&destination.world_id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query(
            "INSERT INTO world_selected_places(world_id,place_id) VALUES(?,?)
            ON CONFLICT(world_id) DO UPDATE SET place_id=excluded.place_id",
        )
        .bind(&destination.world_id)
        .bind(&destination.place_id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query(
            "UPDATE checkpoint SET lifecycle=?,run_intent=0,opened_once=? WHERE singleton=1",
        )
        .bind(&lifecycle)
        .bind(opened)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(Some(SelectedRun {
            lifecycle,
            interval_ms,
        }))
    }
}
