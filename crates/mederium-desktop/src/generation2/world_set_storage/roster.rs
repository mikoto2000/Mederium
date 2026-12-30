//! Selection metadata only. The archive limits are applied to the definitions
//! after the caller has chosen the residents to include.
use super::*;

#[derive(PartialEq, Eq)]
pub(crate) struct ExportRoster {
    pub world_name: String,
    pub places: Vec<ExportPlace>,
    pub residents: Vec<ExportResident>,
}

#[derive(PartialEq, Eq)]
pub(crate) struct ExportPlace {
    pub id: String,
    pub name: String,
    revision: i64,
}

#[derive(PartialEq, Eq)]
pub(crate) struct ExportResident {
    id: String,
    pub name: String,
    pub place_id: String,
    revision: i64,
    stamina_revision: Option<i64>,
    memory_revision: Option<i64>,
}

impl ExportRoster {
    pub(crate) fn resident_key(index: usize) -> String {
        local_key(world_set::PLACE_LIMIT + index + 1)
    }

    pub(super) fn selected(
        &self,
        resident_keys: &[String],
    ) -> Result<HashMap<String, String>, Error> {
        if resident_keys.len() > world_set::RESIDENT_LIMIT {
            return Err(Error::InvalidInput);
        }
        let mut requested: HashSet<_> = resident_keys.iter().map(String::as_str).collect();
        if requested.len() != resident_keys.len() {
            return Err(Error::InvalidInput);
        }
        let selected = self
            .residents
            .iter()
            .enumerate()
            .filter_map(|(number, resident)| {
                let key = Self::resident_key(number);
                requested
                    .remove(key.as_str())
                    .then_some((resident.id.clone(), key))
            })
            .collect();
        if !requested.is_empty() {
            return Err(Error::InvalidInput);
        }
        Ok(selected)
    }

    #[cfg(test)]
    pub(super) fn all_keys(&self) -> Vec<String> {
        (0..self.residents.len()).map(Self::resident_key).collect()
    }
}

pub(super) async fn load_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &Scope,
) -> Result<ExportRoster, Error> {
    let world_name = sqlx::query_scalar("SELECT data->>'name' FROM worlds WHERE id=?")
        .bind(&scope.world_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let places: Vec<(String, String, i64)> =
        sqlx::query_as("SELECT id,data->>'name',revision FROM places WHERE world_id=? ORDER BY id")
            .bind(&scope.world_id)
            .fetch_all(&mut **tx)
            .await
            .map_err(storage)?;
    let place_ids: HashSet<_> = places.iter().map(|(id, _, _)| id.as_str()).collect();
    let rows = sqlx::query(
        "SELECT a.id,a.data->>'name' AS name,a.revision,p.place_id,
                r.revision AS stamina_revision,t.revision AS memory_revision
         FROM agents a LEFT JOIN resident_placements p ON p.agent_id=a.id
         LEFT JOIN resource_residents r ON r.agent_id=a.id AND r.world_id=a.world_id
         LEFT JOIN resident_memory_traits t ON t.agent_id=a.id
         WHERE a.world_id=? AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id)
         ORDER BY a.id",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut residents = Vec::with_capacity(rows.len());
    for row in rows {
        let place_id = row
            .get::<Option<String>, _>("place_id")
            .ok_or(Error::Conflict)?;
        if !place_ids.contains(place_id.as_str()) {
            return Err(Error::Conflict);
        }
        residents.push(ExportResident {
            id: row.get("id"),
            name: row.get("name"),
            place_id,
            revision: row.get("revision"),
            stamina_revision: row.get("stamina_revision"),
            memory_revision: row.get("memory_revision"),
        });
    }
    let places = places
        .into_iter()
        .map(|(id, name, revision)| ExportPlace { id, name, revision })
        .collect();
    Ok(ExportRoster {
        world_name,
        places,
        residents,
    })
}
