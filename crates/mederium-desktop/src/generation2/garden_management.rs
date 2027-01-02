use super::*;
use crate::resource_ledger::WorldVigorView;
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct GardenTarget {
    pub world_id: String,
    pub place_id: Option<String>,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct GardenVersions {
    pub accepted_revision: i64,
    pub applied_revision: i64,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct GardenDeletionDefinition {
    pub id: String,
    pub name: String,
    pub versions: GardenVersions,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct GardenDeletionGuard {
    pub world: GardenDeletionDefinition,
    pub place: Option<GardenDeletionDefinition>,
    places: Vec<(String, i64)>,
    residents: Vec<(String, i64, Option<String>, bool)>,
}

impl GardenDeletionGuard {
    pub(super) fn target(&self) -> GardenTarget {
        GardenTarget {
            world_id: self.world.id.clone(),
            place_id: self.place.as_ref().map(|place| place.id.clone()),
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all_fields = "camelCase", deny_unknown_fields)]
pub(crate) enum GardenEdit {
    World { name: String, interval_seconds: u32 },
    Place { name: String, markdown: String },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GardenDetail {
    pub world: WorldDto,
    pub place: Option<PlaceDto>,
    pub versions: GardenVersions,
    pub deletion: GardenDeletionGuard,
    pub pending: bool,
    pub place_count: i64,
    pub vigor: WorldVigorView,
    residents: Vec<GardenResident>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GardenResident {
    id: String,
    #[serde(skip)]
    revision: i64,
    name: String,
    place_id: Option<String>,
    present: bool,
    icon_data_url: Option<String>,
}

pub(super) struct GardenRecords {
    world: WorldDto,
    place: Option<PlaceDto>,
    pub deletion: GardenDeletionGuard,
    versions: GardenVersions,
    pending: bool,
    place_count: i64,
    residents: Vec<GardenResident>,
}

pub(crate) async fn garden_definitions_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &GardenTarget,
) -> Result<Option<(WorldDto, Option<PlaceDto>)>, Error> {
    use mederium_domain::configuration::{PlaceId, WorldId};
    WorldId::parse(&target.world_id)?;
    let world: Option<String> = sqlx::query_scalar(
        "SELECT data FROM worlds WHERE id=? AND NOT EXISTS(SELECT 1 FROM retired_worlds WHERE id=worlds.id)",
    )
    .bind(&target.world_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let Some(world) = world else {
        return Ok(None);
    };
    let world = serde_json::from_str(&world).map_err(|_| Error::Storage)?;
    let place = if let Some(id) = &target.place_id {
        PlaceId::parse(id)?;
        let row: Option<String> =
            sqlx::query_scalar("SELECT data FROM places WHERE id=? AND world_id=?")
                .bind(id)
                .bind(&target.world_id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        let Some(row) = row else {
            return Ok(None);
        };
        Some(serde_json::from_str(&row).map_err(|_| Error::Storage)?)
    } else {
        None
    };
    Ok(Some((world, place)))
}

pub(crate) async fn garden_versions_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &str,
    revision: i64,
) -> Result<(GardenVersions, bool), Error> {
    let row = sqlx::query_as::<_, (i64, i64, bool)>(
        "SELECT accepted_revision,applied_revision,
         EXISTS(SELECT 1 FROM pending_commands p WHERE p.target=t.target AND p.status='Accepted')
         FROM management_targets t WHERE t.target=?",
    )
    .bind(target)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let (accepted_revision, applied_revision, pending) = row.unwrap_or((revision, revision, false));
    if applied_revision != revision {
        return Err(Error::Conflict);
    }
    Ok((
        GardenVersions {
            accepted_revision,
            applied_revision,
        },
        pending,
    ))
}

impl Generation2Store {
    pub(crate) async fn garden_detail(
        &self,
        target: &GardenTarget,
    ) -> Result<Option<GardenDetail>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let Some(records) = garden_records_in(&mut tx, target, true).await? else {
            return Ok(None);
        };
        let GardenRecords {
            world,
            place,
            deletion,
            versions,
            pending,
            place_count,
            residents,
        } = records;
        let (value, revision) = sqlx::query_as::<_, (String, i64)>(
            "SELECT value,revision FROM world_vigor WHERE world_id=?",
        )
        .bind(&world.id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .unwrap_or_else(|| ("Moderate".into(), 0));
        let vigor = WorldVigorView {
            world_id: world.id.clone(),
            value,
            revision,
        };
        tx.commit().await.map_err(storage)?;
        Ok(Some(GardenDetail {
            world,
            place,
            versions,
            deletion,
            pending,
            place_count,
            vigor,
            residents,
        }))
    }
}

pub(super) async fn garden_records_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &GardenTarget,
    include_icons: bool,
) -> Result<Option<GardenRecords>, Error> {
    let Some((world, place)) = garden_definitions_in(tx, target).await? else {
        return Ok(None);
    };
    let (world_versions, world_pending) =
        garden_versions_in(tx, &format!("world:{}", world.id), world.revision).await?;
    let (place_guard, versions, pending) = if let Some(place) = &place {
        let (versions, pending) =
            garden_versions_in(tx, &format!("place:{}", place.id), place.revision).await?;
        (
            Some(GardenDeletionDefinition {
                id: place.id.clone(),
                name: place.name.clone(),
                versions,
            }),
            versions,
            pending,
        )
    } else {
        (None, world_versions, world_pending)
    };
    let mut places: Vec<(String, i64)> =
        sqlx::query_as("SELECT id,revision FROM places WHERE world_id=? ORDER BY id")
            .bind(&world.id)
            .fetch_all(&mut **tx)
            .await
            .map_err(storage)?;
    let place_count = places.len() as i64;
    if place.is_some() {
        places.clear();
    }
    let residents: Vec<_> = sqlx::query_as::<_, (String, i64, String, Option<String>, bool, Option<String>)>(
        "SELECT a.id,a.revision,a.data->>'name',p.id,m.present IS 1 AND p.id IS NOT NULL,
                CASE WHEN ? AND m.present=1 AND p.id IS NOT NULL THEN a.data->>'iconDataUrl' END
         FROM agents a LEFT JOIN memberships m ON m.agent_id=a.id
         LEFT JOIN resident_placements l ON l.agent_id=a.id
         LEFT JOIN places p ON p.id=l.place_id AND p.world_id=a.world_id
         WHERE a.world_id=? AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)
           AND (? IS NULL OR p.id=?)
         ORDER BY a.data->>'name',a.id",
    )
    .bind(include_icons)
    .bind(&world.id)
    .bind(&target.place_id)
    .bind(&target.place_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?
    .into_iter()
    .map(|(id, revision, name, place_id, present, icon_data_url)| GardenResident {
        id, revision, name, place_id, present, icon_data_url,
    })
    .collect();
    let deletion = GardenDeletionGuard {
        world: GardenDeletionDefinition {
            id: world.id.clone(),
            name: world.name.clone(),
            versions: world_versions,
        },
        place: place_guard,
        places,
        residents: residents
            .iter()
            .map(|resident| {
                (
                    resident.id.clone(),
                    resident.revision,
                    resident.place_id.clone(),
                    resident.present,
                )
            })
            .collect(),
    };
    Ok(Some(GardenRecords {
        world,
        place,
        deletion,
        versions,
        pending,
        place_count,
        residents,
    }))
}
