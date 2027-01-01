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

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct GardenVersions {
    pub accepted_revision: i64,
    pub applied_revision: i64,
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
    pub pending: bool,
    pub place_count: i64,
    pub vigor: WorldVigorView,
    residents: Vec<GardenResident>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GardenResident {
    id: String,
    name: String,
    place_id: Option<String>,
    present: bool,
    icon_data_url: Option<String>,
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
        let Some((world, place)) = garden_definitions_in(&mut tx, target).await? else {
            return Ok(None);
        };
        let (key, revision) = match &place {
            Some(place) => (format!("place:{}", place.id), place.revision),
            None => (format!("world:{}", world.id), world.revision),
        };
        let (versions, pending) = garden_versions_in(&mut tx, &key, revision).await?;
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
        let place_count = sqlx::query_scalar("SELECT count(*) FROM places WHERE world_id=?")
            .bind(&world.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        let residents = sqlx::query_as::<_, (String, String, Option<String>, bool, Option<String>)>(
            "SELECT a.id,a.data->>'name',p.id,m.present IS 1 AND p.id IS NOT NULL,
                    CASE WHEN m.present=1 AND p.id IS NOT NULL THEN a.data->>'iconDataUrl' END
             FROM agents a LEFT JOIN memberships m ON m.agent_id=a.id
             LEFT JOIN resident_placements l ON l.agent_id=a.id
             LEFT JOIN places p ON p.id=l.place_id AND p.world_id=a.world_id
             WHERE a.world_id=? AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)
               AND (? IS NULL OR p.id=?)
             ORDER BY a.data->>'name',a.id",
        )
        .bind(&world.id)
        .bind(&target.place_id)
        .bind(&target.place_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?
        .into_iter()
        .map(|(id, name, place_id, present, icon_data_url)| GardenResident { id, name, place_id, present, icon_data_url })
        .collect();
        tx.commit().await.map_err(storage)?;
        Ok(Some(GardenDetail {
            world,
            place,
            versions,
            pending,
            place_count,
            vigor,
            residents,
        }))
    }
}
