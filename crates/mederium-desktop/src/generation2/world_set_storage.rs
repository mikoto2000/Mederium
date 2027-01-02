//! One consistent definition capture and one atomic, stopped-world acceptance.
use super::*;
use crate::{
    memory_trait_contract::Basis,
    world_set::{self, InitialProfile, MemoryCapacity, Stamina, TraitAxis},
};
#[cfg(test)]
use crate::{
    resident_portability::Definition,
    world_set::{CheckedPackage, Package, ResidentBody},
};
#[cfg(test)]
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};
#[cfg(test)]
use std::collections::HashMap;
use std::collections::HashSet;
use uuid::Uuid;

#[cfg(test)]
pub(crate) mod initial_memory;
#[cfg(test)]
pub(crate) mod initial_memory_tests;
#[cfg(test)]
mod roster;
#[cfg(test)]
pub(crate) use roster::ExportRoster;

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Scope {
    pub world_id: String,
    pub world_revision: i64,
    pub place_id: String,
    pub place_revision: i64,
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Receipt {
    pub world_id: String,
    pub place_id: String,
    pub world_name: Option<String>,
    pub deleted: bool,
}

#[cfg(test)]
pub(crate) struct Acceptance<'a> {
    pub operation: Uuid,
    pub scope: Option<&'a Scope>,
    pub additional_copy: bool,
    pub name: Option<&'a str>,
}

#[cfg(test)]
pub(crate) struct Capture {
    pub package: Package,
    pub revisions: Vec<(String, i64)>,
    pub memory: initial_memory::ExportedMemory,
}

#[cfg(test)]
struct Intake<'a> {
    definitions: &'a Package,
    fingerprint: &'a str,
    initial_memory: Option<&'a world_set::initial_memory_archive::Decoded>,
}

#[cfg(test)]
impl Generation2Store {
    pub(crate) async fn preview_world_set_roster(
        &self,
        scope: &Scope,
    ) -> Result<ExportRoster, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        check_boundary(&mut tx, Some(scope)).await?;
        let result = roster::load_in(&mut tx, scope).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }

    #[cfg(test)]
    pub(crate) async fn capture_world_set(
        &self,
        scope: &Scope,
        package_id: Uuid,
    ) -> Result<Capture, Error> {
        let roster = self.preview_world_set_roster(scope).await?;
        self.capture_selected_world_set(scope, package_id, &roster, &roster.all_keys())
            .await
    }

    #[cfg(test)]
    pub(crate) async fn capture_selected_world_set(
        &self,
        scope: &Scope,
        package_id: Uuid,
        previewed: &ExportRoster,
        resident_keys: &[String],
    ) -> Result<Capture, Error> {
        self.capture_world_set_selection(scope, package_id, previewed, resident_keys, &[])
            .await
    }

    pub(crate) async fn capture_world_set_selection(
        &self,
        scope: &Scope,
        package_id: Uuid,
        previewed: &ExportRoster,
        resident_keys: &[String],
        memory_keys: &[String],
    ) -> Result<Capture, Error> {
        let selected = previewed.selected(resident_keys)?;
        let memory_selection = previewed.selected(memory_keys)?;
        if memory_selection.keys().any(|id| !selected.contains_key(id)) {
            return Err(Error::InvalidInput);
        }
        let selected_ids = serde_json::to_string(&selected.keys().collect::<Vec<_>>())
            .map_err(|_| Error::Storage)?;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        check_boundary(&mut tx, Some(scope)).await?;
        if roster::load_in(&mut tx, scope).await? != *previewed {
            return Err(Error::Conflict);
        }
        let world: WorldDto = sqlx::query_scalar::<_, String>("SELECT data FROM worlds WHERE id=?")
            .bind(&scope.world_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)
            .and_then(|data| serde_json::from_str(&data).map_err(|_| Error::Storage))?;
        // Bound source reads before materializing any collection of definition bodies.
        let sizes: (i64, i64, i64, i64, i64) = sqlx::query_as(
            "WITH selected_places AS (
                SELECT length(CAST(data->>'markdown' AS BLOB)) AS bytes FROM places WHERE world_id=?1
             ), selected_agents AS (
                SELECT length(CAST(data->>'markdown' AS BLOB)) AS bytes,
                       COALESCE(length(data->>'iconDataUrl'),0) AS icon_bytes FROM agents a
                WHERE a.world_id=?1 AND a.id IN (SELECT value FROM json_each(?2))
                  AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)
             )
             SELECT (SELECT count(*) FROM selected_places),(SELECT count(*) FROM selected_agents),
                    (SELECT COALESCE(sum(bytes),0) FROM selected_places)
                      +(SELECT COALESCE(sum(bytes+icon_bytes),0) FROM selected_agents),
                    MAX((SELECT COALESCE(max(bytes),0) FROM selected_places),
                        (SELECT COALESCE(max(bytes),0) FROM selected_agents)),
                    (SELECT COALESCE(max(icon_bytes),0) FROM selected_agents)",
        ).bind(&scope.world_id).bind(&selected_ids).fetch_one(&mut *tx).await.map_err(storage)?;
        if !(1..=world_set::PLACE_LIMIT as i64).contains(&sizes.0)
            || sizes.1 > world_set::RESIDENT_LIMIT as i64
            || sizes.2 > world_set::FILE_LIMIT as i64 + 12 * 1024 * 1024
            || sizes.3 > world_set::BODY_LIMIT as i64
            || sizes.4
                > (4 * (128 * 1024_usize).div_ceil(3) + "data:image/png;base64,".len()) as i64
            || world.markdown.len() > world_set::BODY_LIMIT
        {
            return Err(Error::InvalidInput);
        }

        let rows: Vec<String> =
            sqlx::query_scalar("SELECT data FROM places WHERE world_id=? ORDER BY id")
                .bind(&scope.world_id)
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?;
        let mut places = Vec::with_capacity(rows.len());
        let mut place_texts = Vec::with_capacity(rows.len());
        let mut revisions = vec![(world.id.clone(), world.revision)];
        let mut keys = HashMap::new();
        for (index, data) in rows.into_iter().enumerate() {
            let dto: PlaceDto = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
            let key = local_key(index + 1);
            places.push(world_set::Place {
                place_key: key.clone(),
                name: dto.name,
            });
            place_texts.push(dto.markdown);
            revisions.push((dto.id.clone(), dto.revision));
            keys.insert(dto.id, key);
        }

        let rows = sqlx::query(
            "SELECT a.id,a.revision,a.data->>'name' AS name,a.data->>'markdown' AS soul,
                    a.data->>'iconDataUrl' AS icon,p.place_id,r.state,r.soul_sha256 AS stamina_hash,
                    s.stamina_level,s.capacity,s.policy_version,
                    t.origin AS trait_state,t.soul_hash,t.evaluation_version,t.table_version,
                    t.short_level,t.long_level,t.short_basis,t.long_basis,t.short_capacity,t.long_capacity
             FROM agents a JOIN resident_placements p ON p.agent_id=a.id
             LEFT JOIN resource_residents r ON r.agent_id=a.id AND r.world_id=a.world_id
             LEFT JOIN resident_assessments s ON s.agent_id=r.agent_id
             LEFT JOIN resident_memory_traits t ON t.agent_id=a.id
             WHERE a.world_id=?1 AND a.id IN (SELECT value FROM json_each(?2))
               AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id)
             ORDER BY a.id",
        ).bind(&scope.world_id).bind(&selected_ids).fetch_all(&mut *tx).await.map_err(storage)?;
        if rows.len() != selected.len() || rows.len() != sizes.1 as usize {
            return Err(Error::Conflict);
        }
        let mut residents = Vec::with_capacity(rows.len());
        let mut bodies = Vec::with_capacity(rows.len());
        for row in rows {
            let resident_id: String = row.get("id");
            let resident_key = selected.get(&resident_id).ok_or(Error::Conflict)?.clone();
            let name: String = row.get("name");
            let soul: String = row.get("soul");
            let definition = Definition::from_data_url(&name, &soul, row.get("icon"))?;
            let place = keys
                .get(row.get::<&str, _>("place_id"))
                .ok_or(Error::Conflict)?;
            let initial_profile = capture_profile(&row, &soul)?;
            revisions.push((resident_id, row.get("revision")));
            residents.push(world_set::Resident {
                resident_key,
                name,
                place_key: place.clone(),
                has_icon: definition.icon_png.is_some(),
                initial_profile,
            });
            bodies.push(ResidentBody {
                soul,
                icon: definition.icon_png,
            });
        }
        let initial_place_key = keys.remove(&scope.place_id).ok_or(Error::Conflict)?;
        let package = Package {
            id: package_id.to_string(),
            metadata: world_set::Metadata {
                name: world.name,
                interval_seconds: world.interval_seconds,
                initial_place_key,
                places,
                residents,
            },
            world: world.markdown,
            places: place_texts,
            residents: bodies,
        };
        let memory = initial_memory::capture_selected_in(&mut tx, scope, &memory_selection).await?;
        tx.commit().await.map_err(storage)?;
        Ok(Capture {
            package,
            revisions,
            memory,
        })
    }

    pub(crate) async fn preview_world_set(
        &self,
        package: &CheckedPackage,
        scope: Option<&Scope>,
    ) -> Result<(bool, Option<Receipt>), Error> {
        self.inspect_world_set(&package.package, &package.fingerprint, scope)
            .await
    }

    pub(super) async fn inspect_world_set(
        &self,
        package: &Package,
        fingerprint: &str,
        scope: Option<&Scope>,
    ) -> Result<(bool, Option<Receipt>), Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        check_boundary(&mut tx, scope).await?;
        let same_name = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM worlds w WHERE w.data->>'name'=? AND
                 NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id))",
        )
        .bind(&package.metadata.name)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let previous = first_receipt(&mut tx, &package.id, fingerprint).await?;
        tx.commit().await.map_err(storage)?;
        Ok((same_name, previous))
    }

    pub(crate) async fn world_set_operation_receipt(
        &self,
        operation: Uuid,
    ) -> Result<Option<Receipt>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        receipt(&mut tx, &operation.to_string()).await
    }

    pub(crate) async fn accept_world_set(
        &self,
        package: &CheckedPackage,
        acceptance: Acceptance<'_>,
        new_id: impl FnMut() -> Uuid + Send,
        authorize: impl Fn() -> Result<(), Error> + Send,
    ) -> Result<Receipt, Error> {
        self.accept_world_set_intake(
            Intake {
                definitions: &package.package,
                fingerprint: &package.fingerprint,
                initial_memory: None,
            },
            acceptance,
            new_id,
            authorize,
        )
        .await
    }

    async fn accept_world_set_intake(
        &self,
        intake: Intake<'_>,
        acceptance: Acceptance<'_>,
        mut new_id: impl FnMut() -> Uuid + Send,
        authorize: impl Fn() -> Result<(), Error> + Send,
    ) -> Result<Receipt, Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let operation = acceptance.operation.to_string();
        if let Some((previous_package, previous_hash, was_copy)) = sqlx::query_as::<_, (String, String, bool)>(
            "SELECT package_id,fingerprint,additional_copy FROM world_set_receipts WHERE operation_id=?"
        ).bind(&operation).fetch_optional(&mut *tx).await.map_err(storage)? {
            if previous_package != intake.definitions.id || previous_hash != intake.fingerprint || was_copy != acceptance.additional_copy {
                return Err(Error::Conflict);
            }
            return receipt(&mut tx, &operation).await?.ok_or(Error::InvariantViolation);
        }

        check_boundary(&mut tx, acceptance.scope).await?;
        authorize()?;
        match (
            first_receipt(&mut tx, &intake.definitions.id, intake.fingerprint).await?,
            acceptance.additional_copy,
        ) {
            (Some(existing), false) => return Ok(existing),
            (None, true) => return Err(Error::Conflict),
            _ => {}
        }
        let package = intake.definitions;
        let package_id = &package.id;
        let metadata = &package.metadata;
        let mut allocated = HashSet::from([package_id.clone()]);
        allocated.extend(metadata.places.iter().map(|place| place.place_key.clone()));
        allocated.extend(
            metadata
                .residents
                .iter()
                .map(|resident| resident.resident_key.clone()),
        );
        let world_id = fresh_id(&mut tx, &mut new_id, &mut allocated).await?;
        let world = catalog::normalize_world(WorldDto {
            id: world_id.clone(),
            name: acceptance.name.unwrap_or(&metadata.name).to_owned(),
            markdown: package.world.clone(),
            revision: 0,
            interval_seconds: metadata.interval_seconds,
        })?;
        // Ordinary world creation auto-selects the first world. An import always
        // leaves the user in the scope they reviewed, including an empty scope.
        let mut data = serde_json::to_value(&world).map_err(|_| Error::Storage)?;
        data["revision"] = 1.into();
        sqlx::query("INSERT INTO worlds(id,revision,singleton,data) VALUES(?,1,NULL,?)")
            .bind(&world_id)
            .bind(data.to_string())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;

        let mut places = HashMap::new();
        for (place, body) in metadata.places.iter().zip(&package.places) {
            let id = fresh_id(&mut tx, &mut new_id, &mut allocated).await?;
            catalog::write_record(
                &mut tx,
                Table::Place,
                &PlaceDto {
                    id: id.clone(),
                    world_id: world_id.clone(),
                    name: place.name.clone(),
                    markdown: body.clone(),
                    revision: 0,
                },
            )
            .await?;
            places.insert(place.place_key.as_str(), id);
        }
        let initial_place = places
            .get(metadata.initial_place_key.as_str())
            .ok_or(Error::InvariantViolation)?;
        sqlx::query("UPDATE world_selected_places SET place_id=? WHERE world_id=?")
            .bind(initial_place)
            .bind(&world_id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO world_set_receipts VALUES(?,?,?,?,?,?)")
            .bind(&operation)
            .bind(package_id)
            .bind(intake.fingerprint)
            .bind(&world_id)
            .bind(initial_place)
            .bind(acceptance.additional_copy)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;

        for (resident, body) in metadata.residents.iter().zip(&package.residents) {
            let id = fresh_id(&mut tx, &mut new_id, &mut allocated).await?;
            let definition = Definition {
                name: resident.name.clone(),
                soul: body.soul.clone(),
                icon_png: body.icon.clone(),
            };
            let agent = AgentDto {
                id,
                world_id: world_id.clone(),
                name: definition.name.clone(),
                markdown: definition.soul.clone(),
                revision: 0,
                icon_data_url: definition.icon_data_url(),
                model_profile_id: None,
            };
            catalog::write_record(&mut tx, Table::Agent, &agent).await?;
            super::management::register_agent(&mut tx, &agent).await?;
            let place = places
                .get(resident.place_key.as_str())
                .ok_or(Error::InvariantViolation)?;
            super::management::place_agent(&mut tx, &agent.id, place).await?;
            install_profile(&mut tx, &operation, &agent, &resident.initial_profile).await?;
            if let Some(text) = intake
                .initial_memory
                .and_then(|archive| archive.body(&resident.resident_key))
            {
                super::initial_memory_storage::insert_world_seed_in(
                    &mut tx,
                    &operation,
                    &agent,
                    &resident.resident_key,
                    text,
                )
                .await?;
            }
        }
        authorize()?;
        tx.commit().await.map_err(storage)?;
        Ok(Receipt {
            world_id,
            place_id: initial_place.clone(),
            world_name: Some(world.name),
            deleted: false,
        })
    }
}

#[cfg(test)]
async fn check_boundary(
    tx: &mut Transaction<'_, Sqlite>,
    scope: Option<&Scope>,
) -> Result<(), Error> {
    let stopped: bool = sqlx::query_scalar(
        "SELECT lifecycle='Stopped' AND run_intent=0
         AND NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)
         AND NOT EXISTS(SELECT 1 FROM pending_commands WHERE status='Accepted')
         FROM checkpoint WHERE singleton=1",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !stopped {
        return Err(Error::GateClosed);
    }
    let selected: Option<(String, i64, String, i64)> = sqlx::query_as(
        "SELECT w.id,w.revision,p.id,p.revision FROM worlds w JOIN selected_observation_place p ON p.world_id=w.id
         WHERE w.singleton=1"
    ).fetch_optional(&mut **tx).await.map_err(storage)?;
    match (scope, selected) {
        (None, None) => Ok(()),
        (Some(scope), Some((world_id, world_revision, place_id, place_revision)))
            if scope.world_id == world_id
                && scope.world_revision == world_revision
                && scope.place_id == place_id
                && scope.place_revision == place_revision =>
        {
            Ok(())
        }
        _ => Err(Error::Conflict),
    }
}

pub(super) fn local_key(number: usize) -> String {
    // Package-local keys are deterministic for a single source ordering and
    // carry no identifiers from the source database.
    Uuid::from_u128((0x4000_u128 << 64) | (0x8000_u128 << 48) | number as u128).to_string()
}

pub(super) async fn fresh_id(
    tx: &mut Transaction<'_, Sqlite>,
    random: &mut (impl FnMut() -> Uuid + Send),
    allocated: &mut HashSet<String>,
) -> Result<String, Error> {
    for _ in 0..8 {
        let id = random().to_string();
        if allocated.contains(&id) {
            continue;
        }
        let existing: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM worlds WHERE id=?1)
             OR EXISTS(SELECT 1 FROM places WHERE id=?1)
             OR EXISTS(SELECT 1 FROM agents WHERE id=?1)
             OR EXISTS(SELECT 1 FROM retired_world_entities WHERE id=?1)",
        )
        .bind(&id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if !existing {
            allocated.insert(id.clone());
            return Ok(id);
        }
    }
    Err(Error::Conflict)
}

#[cfg(test)]
async fn first_receipt(
    tx: &mut Transaction<'_, Sqlite>,
    package_id: &str,
    fingerprint: &str,
) -> Result<Option<Receipt>, Error> {
    let existing: Option<(String, String)> = sqlx::query_as(
        "SELECT operation_id,fingerprint FROM world_set_receipts WHERE package_id=? AND additional_copy=0"
    ).bind(package_id).fetch_optional(&mut **tx).await.map_err(storage)?;
    let Some((operation, hash)) = existing else {
        return Ok(None);
    };
    if hash != fingerprint {
        return Err(Error::Conflict);
    }
    receipt(tx, &operation).await
}

#[cfg(test)]
async fn receipt(
    tx: &mut Transaction<'_, Sqlite>,
    operation: &str,
) -> Result<Option<Receipt>, Error> {
    let row: Option<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT r.world_id,r.initial_place_id,w.data->>'name' FROM world_set_receipts r
         JOIN worlds w ON w.id=r.world_id WHERE r.operation_id=?",
    )
    .bind(operation)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(row.map(|(world_id, place_id, world_name)| Receipt {
        world_id,
        place_id,
        deleted: world_name.is_none(),
        world_name,
    }))
}

pub(super) fn capture_profile(
    row: &sqlx::sqlite::SqliteRow,
    soul: &str,
) -> Result<InitialProfile, Error> {
    let hash = world_set::sha256(soul.as_bytes());
    let mut profile = InitialProfile {
        stamina: Stamina::Unassessed,
        memory: MemoryCapacity::Provisional,
    };
    if row.get::<Option<&str>, _>("state") == Some("Assessed")
        && row.get::<Option<&str>, _>("stamina_hash") == Some(&hash)
    {
        profile.stamina = Stamina::Assessed {
            level: u8::try_from(row.get::<i64, _>("stamina_level")).map_err(|_| Error::Storage)?,
            capacity: row.get::<i64, _>("capacity").to_string(),
            evaluation_version: crate::stamina_contract::VERSION.into(),
            policy_version: u32::try_from(row.get::<i64, _>("policy_version"))
                .map_err(|_| Error::Storage)?,
            soul_sha256: hash.clone(),
        };
        if profile.validate(soul).is_err() {
            profile.stamina = Stamina::Unassessed;
        }
    }
    if row.get::<Option<&str>, _>("trait_state") == Some("Assessed")
        && row.get::<Option<&str>, _>("soul_hash") == Some(&hash)
    {
        profile.memory = MemoryCapacity::Assessed {
            short: axis(
                row.get("short_level"),
                row.get("short_basis"),
                row.get("short_capacity"),
            )?,
            long: axis(
                row.get("long_level"),
                row.get("long_basis"),
                row.get("long_capacity"),
            )?,
            evaluation_version: row.get("evaluation_version"),
            table_version: row.get("table_version"),
            soul_sha256: hash,
        };
        if profile.validate(soul).is_err() {
            profile.memory = MemoryCapacity::Provisional;
        }
    }
    Ok(profile)
}

fn axis(level: i64, basis: &str, capacity: i64) -> Result<TraitAxis, Error> {
    Ok(TraitAxis {
        level: level.try_into().map_err(|_| Error::Storage)?,
        basis: match basis {
            "Supported" => Basis::Supported,
            "InsufficientEvidence" => Basis::InsufficientEvidence,
            "Indeterminate" => Basis::Indeterminate,
            _ => return Err(Error::Storage),
        },
        capacity: capacity.to_string(),
    })
}

#[cfg(test)]
async fn install_profile(
    tx: &mut Transaction<'_, Sqlite>,
    operation: &str,
    agent: &AgentDto,
    profile: &InitialProfile,
) -> Result<(), Error> {
    let stamina = matches!(profile.stamina, Stamina::Assessed { .. });
    let traits = matches!(profile.memory, MemoryCapacity::Assessed { .. });
    if stamina || traits {
        sqlx::query("INSERT INTO world_set_profile_origins VALUES(?,?,?,?,?,?)")
            .bind(&agent.id)
            .bind(operation)
            .bind(&agent.world_id)
            .bind(world_set::sha256(agent.markdown.as_bytes()))
            .bind(stamina)
            .bind(traits)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    install_profile_values(tx, &agent.id, profile).await
}

pub(super) async fn install_profile_values(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    profile: &InitialProfile,
) -> Result<(), Error> {
    if let Stamina::Assessed { level, .. } = profile.stamina {
        let capacity = mederium_domain::resources::energy::StaminaLevel::new(level)?.capacity();
        sqlx::query("INSERT INTO resident_assessments VALUES(?,NULL,?,?,1,NULL)")
            .bind(agent)
            .bind(i64::from(level))
            .bind(capacity)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resident_energy VALUES(?,?,?,0,1)")
            .bind(agent)
            .bind(capacity)
            .bind(capacity)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("UPDATE resource_residents SET state='Assessed',revision=2 WHERE agent_id=?")
            .bind(agent)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    if let MemoryCapacity::Assessed {
        short,
        long,
        evaluation_version,
        table_version,
        soul_sha256,
    } = &profile.memory
    {
        sqlx::query(
            "INSERT INTO resident_memory_traits VALUES(?,1,'Assessed',?,?,?,?,?,?,?,?,?,NULL)",
        )
        .bind(agent)
        .bind(
            short
                .capacity
                .parse::<i64>()
                .map_err(|_| Error::InvalidInput)?,
        )
        .bind(
            long.capacity
                .parse::<i64>()
                .map_err(|_| Error::InvalidInput)?,
        )
        .bind(i64::from(short.level))
        .bind(i64::from(long.level))
        .bind(short.basis.storage())
        .bind(long.basis.storage())
        .bind(soul_sha256)
        .bind(evaluation_version)
        .bind(table_version)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    } else {
        let default_level =
            mederium_domain::memory::MemoryLevel::try_from(world_set::PROVISIONAL_MEMORY_LEVEL)?;
        sqlx::query("INSERT INTO resident_memory_traits(agent_id,revision,origin,short_capacity,long_capacity,table_version)
                     VALUES(?,1,'Provisional',?,?,?)")
            .bind(agent)
            .bind(default_level.short_capacity().get() as i64)
            .bind(default_level.long_capacity().get() as i64)
            .bind(mederium_domain::memory::MEMORY_CAPACITY_TABLE_VERSION)
            .execute(&mut **tx).await.map_err(storage)?;
    }
    Ok(())
}
