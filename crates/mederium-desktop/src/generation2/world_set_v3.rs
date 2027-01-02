//! Store-wide selection and atomic acceptance of independent definitions.
use super::*;
use crate::{
    resident_portability::Definition,
    resident_transfer::{
        AssessmentKind, DefinitionPackage, PackageCopy, ResidentDefinition, ResidentIntake,
        ResidentOrigin,
    },
    world_set::{
        self,
        v3::{self, Checked, Item, Kind, Memory, Package, Profile, Selection},
    },
};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use sqlx::{Row, Sqlite, Transaction};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const OPERATION: &str = "AcceptWorldSetSelection";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Source {
    pub item: Item,
    id: String,
    revision: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Receipt {
    operation_id: Uuid,
    pub items: Vec<Received>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Received {
    pub key: String,
    pub id: String,
    pub kind: Kind,
    pub name: Option<String>,
    pub world_id: Option<String>,
    pub deleted: bool,
}

// Persist only identifiers. A deleted definition must not survive in a receipt.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordedReceipt {
    operation_id: Uuid,
    items: Vec<RecordedItem>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordedItem {
    key: String,
    id: String,
    kind: Kind,
    world_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    package: String,
    fingerprint: String,
    selection: Selection,
    additional_copy: bool,
}

impl Request {
    fn new(package: &Checked, selection: Selection, additional_copy: bool) -> Self {
        Self {
            package: package.package.id.clone(),
            fingerprint: package.fingerprint.clone(),
            selection,
            additional_copy,
        }
    }
}

impl Generation2Store {
    pub(crate) async fn world_set_sources(&self) -> Result<Vec<Source>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        super::resident_membership::require_quiet(&mut tx).await?;
        let sources = sources_in(&mut tx).await?;
        tx.commit().await.map_err(storage)?;
        Ok(sources)
    }

    pub(crate) async fn capture_world_set_v3(
        &self,
        id: Uuid,
        sources: &[Source],
        selection: &Selection,
    ) -> Result<Package, Error> {
        selection.validate(
            &sources
                .iter()
                .map(|source| source.item.clone())
                .collect::<Vec<_>>(),
        )?;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        super::resident_membership::require_quiet(&mut tx).await?;
        if sources_in(&mut tx).await? != sources {
            return Err(Error::Conflict);
        }
        let mut package = Package {
            id: id.to_string(),
            ..Package::default()
        };
        let selected: Vec<_> = sources
            .iter()
            .filter(|s| selection.definitions.contains(&s.item.key))
            .collect();
        check_capture_size(&mut tx, &selected).await?;
        let mut memory_bytes = 0;
        for source in selected {
            let Item {
                key, name, parent, ..
            } = &source.item;
            match source.item.kind {
                Kind::World => {
                    let dto: WorldDto =
                        serde_json::from_str(&read_definition(&mut tx, source).await?)
                            .map_err(|_| Error::Storage)?;
                    package.worlds.push((
                        v3::WorldEntry {
                            key: key.clone(),
                            name: name.clone(),
                            interval_seconds: dto.interval_seconds,
                        },
                        dto.markdown,
                    ));
                }
                Kind::Place => {
                    let dto: PlaceDto =
                        serde_json::from_str(&read_definition(&mut tx, source).await?)
                            .map_err(|_| Error::Storage)?;
                    package.places.push((
                        v3::PlaceEntry {
                            key: key.clone(),
                            name: name.clone(),
                            world: parent.clone().ok_or(Error::Conflict)?,
                        },
                        dto.markdown,
                    ));
                }
                Kind::Resident => {
                    let (entry, body, memory) =
                        capture_resident(&mut tx, source, selection.memory.contains(key)).await?;
                    if let Some(memory) = &memory {
                        let size = serde_json::to_vec(memory)
                            .map_err(|_| Error::Storage)?
                            .len();
                        memory_bytes += size;
                        if size > v3::MEMORY_LIMIT || memory_bytes > world_set::FILE_LIMIT {
                            return Err(Error::InvalidInput);
                        }
                    }
                    package.residents.push((entry, body, memory));
                }
            }
        }
        package.validate()?;
        tx.commit().await.map_err(storage)?;
        Ok(package)
    }

    pub(crate) async fn inspect_world_set_v3(
        &self,
        package: &Checked,
        selection: &Selection,
        sample: bool,
    ) -> Result<Option<Receipt>, Error> {
        selection.validate(&package.package.items())?;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        super::resident_membership::require_quiet(&mut tx).await?;
        let request = Request::new(package, selection.clone(), false);
        let recorded = existing_in(&mut tx, &request, package, sample).await?;
        match recorded {
            Some(recorded) => Ok(Some(receipt_status(&mut tx, recorded).await?)),
            None => Ok(None),
        }
    }

    pub(crate) async fn world_set_v3_operation(
        &self,
        operation: Uuid,
    ) -> Result<Option<Receipt>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let previous: Option<String> =
            sqlx::query_scalar("SELECT receipt FROM resource_commands WHERE id=? AND operation=?")
                .bind(operation.to_string())
                .bind(OPERATION)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        // Read current deletion flags even when replaying an old operation ID.
        match previous {
            Some(data) => Ok(Some(
                receipt_status(
                    &mut tx,
                    serde_json::from_str(&data).map_err(|_| Error::Storage)?,
                )
                .await?,
            )),
            None => Ok(None),
        }
    }

    pub(crate) async fn accept_world_set_v3(
        &self,
        operation: Uuid,
        package: &Checked,
        selection: Selection,
        (sample, additional_copy): (bool, bool),
        mut new_id: impl FnMut() -> Uuid + Send,
        authorize: impl Fn() -> Result<(), Error> + Send,
    ) -> Result<Receipt, Error> {
        selection.validate(&package.package.items())?;
        let request = Request::new(package, selection, additional_copy);
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let saved: Option<(String, String, String)> =
            sqlx::query_as("SELECT operation,request,receipt FROM resource_commands WHERE id=?")
                .bind(operation.to_string())
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some((kind, prior, receipt)) = saved {
            if kind != OPERATION
                || serde_json::from_str::<Request>(&prior).map_err(|_| Error::Storage)? != request
            {
                return Err(Error::Conflict);
            }
            return receipt_status(
                &mut tx,
                serde_json::from_str(&receipt).map_err(|_| Error::Storage)?,
            )
            .await;
        }
        super::resident_membership::require_quiet(&mut tx).await?;
        authorize()?;
        let existing = existing_in(&mut tx, &request, package, sample).await?;
        let receipt = match (existing, additional_copy) {
            (Some(receipt), false) => receipt,
            (None, true) => return Err(Error::Conflict),
            _ => install_in(&mut tx, operation, package, &request.selection, &mut new_id).await?,
        };
        sqlx::query("INSERT INTO resource_commands VALUES(?,?,?,?)")
            .bind(operation.to_string())
            .bind(OPERATION)
            .bind(serde_json::to_string(&request).map_err(|_| Error::Storage)?)
            .bind(serde_json::to_string(&receipt).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let receipt = receipt_status(&mut tx, receipt).await?;
        authorize()?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
}

async fn sources_in(tx: &mut Transaction<'_, Sqlite>) -> Result<Vec<Source>, Error> {
    let rows: Vec<(i64, String, String, i64, Option<String>, bool)> = sqlx::query_as(
        "SELECT 0,w.id,w.data->>'name',w.revision,NULL,0 FROM worlds w
           WHERE NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)
         UNION ALL
         SELECT 1,p.id,p.data->>'name',p.revision,p.world_id,0 FROM places p
           WHERE NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=p.world_id)
         UNION ALL
         SELECT 2,a.id,a.data->>'name',a.revision,NULL,
           EXISTS(SELECT 1 FROM world_set_initial_memory s WHERE s.agent_id=a.id)
           OR EXISTS(SELECT 1 FROM resident_transfer_initial_memory s WHERE s.agent_id=a.id)
           OR EXISTS(SELECT 1 FROM memory_heads h WHERE h.agent_id=a.id AND h.compacted_through>0)
           OR EXISTS(SELECT 1 FROM resident_memory_turns t WHERE t.agent_id=a.id AND t.outcome IS NOT NULL)
         FROM agents a WHERE a.data->>'name' IS NOT NULL
           AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)
           AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=a.world_id)
         ORDER BY 1,2",
    ).fetch_all(&mut **tx).await.map_err(storage)?;
    let mut worlds = HashMap::new();
    let mut sources = Vec::with_capacity(rows.len());
    for (index, (kind, id, name, revision, world, has_memory)) in rows.into_iter().enumerate() {
        let key = super::world_set_storage::local_key(index + 1);
        let kind = match kind {
            0 => {
                worlds.insert(id.clone(), key.clone());
                Kind::World
            }
            1 => Kind::Place,
            _ => Kind::Resident,
        };
        let parent = world
            .map(|id| worlds.get(&id).cloned().ok_or(Error::Storage))
            .transpose()?;
        sources.push(Source {
            item: Item {
                key,
                name,
                kind,
                parent,
                has_memory,
            },
            id,
            revision,
        });
    }
    Ok(sources)
}

async fn check_capture_size(
    tx: &mut Transaction<'_, Sqlite>,
    selected: &[&Source],
) -> Result<(), Error> {
    for (kind, limit) in [
        (Kind::World, v3::WORLD_LIMIT),
        (Kind::Place, world_set::PLACE_LIMIT),
        (Kind::Resident, world_set::RESIDENT_LIMIT),
    ] {
        if selected.iter().filter(|s| s.item.kind == kind).count() > limit {
            return Err(Error::InvalidInput);
        }
    }
    let ids: Vec<_> = selected.iter().map(|source| &source.id).collect();
    let (sum, body, icon): (i64, i64, i64) = sqlx::query_as(
        "WITH ids AS (SELECT value AS id FROM json_each(?)),
         definitions AS (
             SELECT w.data FROM worlds w JOIN ids ON ids.id=w.id
             UNION ALL SELECT p.data FROM places p JOIN ids ON ids.id=p.id
             UNION ALL SELECT a.data FROM agents a JOIN ids ON ids.id=a.id
         ), sizes AS (
             SELECT length(CAST(data->>'markdown' AS BLOB)) AS bytes,
                    COALESCE(length(data->>'iconDataUrl'),0) AS icon_bytes FROM definitions
         )
         SELECT COALESCE(SUM(bytes+icon_bytes),0),COALESCE(MAX(bytes),0),COALESCE(MAX(icon_bytes),0)
         FROM sizes",
    )
    .bind(serde_json::to_string(&ids).map_err(|_| Error::Storage)?)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if body > world_set::BODY_LIMIT as i64
        || icon > (4 * (128 * 1024_usize).div_ceil(3) + 22) as i64
        || sum > (world_set::FILE_LIMIT + 12 * 1024 * 1024) as i64
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

async fn read_definition(
    tx: &mut Transaction<'_, Sqlite>,
    source: &Source,
) -> Result<String, Error> {
    let sql = match source.item.kind {
        Kind::World => "SELECT data FROM worlds WHERE id=? AND revision=?",
        Kind::Place => "SELECT data FROM places WHERE id=? AND revision=?",
        Kind::Resident => return Err(Error::InvariantViolation),
    };
    sqlx::query_scalar(sql)
        .bind(&source.id)
        .bind(source.revision)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)
}

async fn capture_resident(
    tx: &mut Transaction<'_, Sqlite>,
    source: &Source,
    selected_memory: bool,
) -> Result<(v3::ResidentEntry, world_set::ResidentBody, Option<Memory>), Error> {
    let row = sqlx::query(
        "SELECT a.world_id,a.data->>'markdown' AS soul,a.data->>'iconDataUrl' AS icon,
                r.state,r.soul_sha256 AS stamina_hash,s.stamina_level,s.capacity,s.policy_version,
                s.execution_id, se.world_id AS stamina_world, p.stamina_origin, p.trait_origin,
                t.origin AS trait_state,t.soul_hash,t.evaluation_version,t.table_version,
                t.short_level,t.long_level,t.short_basis,t.long_basis,t.short_capacity,t.long_capacity,
                t.execution_id AS trait_execution_id,te.world_id AS trait_world,identity.id AS store_id
         FROM agents a CROSS JOIN resource_store_identity identity
         LEFT JOIN resource_residents r ON r.agent_id=a.id
         LEFT JOIN resident_assessments s ON s.agent_id=a.id
         LEFT JOIN resident_memory_traits t ON t.agent_id=a.id
         LEFT JOIN resource_executions se ON se.id=s.execution_id
         LEFT JOIN resource_executions te ON te.id=t.execution_id
         LEFT JOIN resident_remembered_transfers p ON p.agent_id=a.id
         WHERE a.id=? AND a.revision=? AND identity.singleton=1",
    ).bind(&source.id).bind(source.revision).fetch_one(&mut **tx).await.map_err(storage)?;
    let world: Option<&str> = row.get("world_id");
    super::resident_capture::check_resident_quiescent(tx, world.unwrap_or(""), &source.id).await?;
    let store_id = uuid(row.get("store_id"))?;
    let origin = ResidentOrigin {
        store_id,
        world_id: world.map(uuid).transpose()?.unwrap_or(store_id),
        place_id: None,
        resident_id: uuid(&source.id)?,
    };
    let soul: String = row.get("soul");
    let definition = Definition::from_data_url(&source.item.name, &soul, row.get("icon"))?;
    let values = super::world_set_storage::capture_profile(&row, &soul)?;
    let legacy = super::resident_capture::static_profile_in(
        tx,
        &origin,
        &world_set::sha256(soul.as_bytes()),
    )
    .await?;
    let hash = sha2::Sha256::digest(soul.as_bytes()).into();
    let stamina_origin = match &values.stamina {
        world_set::Stamina::Unassessed => None,
        world_set::Stamina::Assessed {
            evaluation_version, ..
        } => Some(super::resident_capture::provenance(
            &origin,
            row.get("execution_id"),
            row.get("stamina_world"),
            row.get("stamina_origin"),
            evaluation_version,
            hash,
            legacy
                .as_ref()
                .filter(|(_, stamina, _)| *stamina)
                .map(|(source, _, _)| (source, AssessmentKind::Stamina)),
        )?),
    };
    let trait_origin = match &values.memory {
        world_set::MemoryCapacity::Provisional => None,
        world_set::MemoryCapacity::Assessed {
            evaluation_version, ..
        } => Some(super::resident_capture::provenance(
            &origin,
            row.get("trait_execution_id"),
            row.get("trait_world"),
            row.get("trait_origin"),
            evaluation_version,
            hash,
            legacy
                .as_ref()
                .filter(|(_, _, traits)| *traits)
                .map(|(source, _, _)| (source, AssessmentKind::MemoryTraits)),
        )?),
    };
    let memory = if selected_memory {
        let head =
            crate::memory::transfer_snapshot::capture_in(tx, &source.id, &origin, true).await?;
        Some(Memory {
            owner: source.item.key.clone(),
            experience: head.memory,
            initial: head.initial,
        })
    } else {
        None
    };
    Ok((
        v3::ResidentEntry {
            key: source.item.key.clone(),
            name: source.item.name.clone(),
            has_icon: definition.icon_png.is_some(),
            has_memory: memory.is_some(),
            profile: Profile {
                values,
                stamina_origin,
                trait_origin,
            },
        },
        world_set::ResidentBody {
            soul,
            icon: definition.icon_png,
        },
        memory,
    ))
}

async fn existing_in(
    tx: &mut Transaction<'_, Sqlite>,
    request: &Request,
    package: &Checked,
    sample: bool,
) -> Result<Option<RecordedReceipt>, Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT request,receipt FROM resource_commands
         WHERE operation=? AND json_extract(request,'$.package')=?",
    )
    .bind(OPERATION)
    .bind(&request.package)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    for (prior, receipt) in rows {
        let prior: Request = serde_json::from_str(&prior).map_err(|_| Error::Storage)?;
        if prior.fingerprint != request.fingerprint {
            return Err(Error::Conflict);
        }
        if !prior.additional_copy && prior.selection == request.selection {
            return Ok(Some(
                serde_json::from_str(&receipt).map_err(|_| Error::Storage)?,
            ));
        }
    }
    if sample && request.selection.definitions.len() == package.package.items().len() {
        // Old bundled samples already present in this store keep their own records.
        let legacy: Option<(String, String, String)> = sqlx::query_as(
            "SELECT operation_id,world_id,initial_place_id FROM world_set_receipts
             WHERE package_id=? AND additional_copy=0",
        )
        .bind(&request.package)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        if let Some((operation, world, place)) = legacy {
            let mut items = Vec::new();
            for (entry, _) in &package.package.worlds {
                items.push(RecordedItem {
                    key: entry.key.clone(),
                    id: world.clone(),
                    kind: Kind::World,
                    world_id: None,
                });
            }
            if let Some((entry, _)) = package.package.places.first() {
                items.push(RecordedItem {
                    key: entry.key.clone(),
                    id: place,
                    kind: Kind::Place,
                    world_id: Some(world),
                });
            }
            return Ok(Some(RecordedReceipt {
                operation_id: uuid(&operation)?,
                items,
            }));
        }
    }
    Ok(None)
}

async fn receipt_status(
    tx: &mut Transaction<'_, Sqlite>,
    recorded: RecordedReceipt,
) -> Result<Receipt, Error> {
    let mut items = Vec::with_capacity(recorded.items.len());
    for item in recorded.items {
        let sql = match item.kind {
            Kind::World => "SELECT w.data->>'name' FROM worlds w WHERE w.id=?1 AND NOT EXISTS(SELECT 1 FROM retired_worlds WHERE id=?1)",
            Kind::Place => "SELECT p.data->>'name' FROM places p WHERE p.id=?1 AND NOT EXISTS(SELECT 1 FROM retired_worlds WHERE id=p.world_id)",
            Kind::Resident => "SELECT a.data->>'name' FROM agents a WHERE a.id=?1 AND a.data->>'name' IS NOT NULL AND NOT EXISTS(SELECT 1 FROM resident_retirements WHERE agent_id=?1)",
        };
        let name: Option<String> = sqlx::query_scalar(sql)
            .bind(&item.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
        items.push(Received {
            key: item.key,
            id: item.id,
            kind: item.kind,
            world_id: item.world_id,
            deleted: name.is_none(),
            name,
        });
    }
    Ok(Receipt {
        operation_id: recorded.operation_id,
        items,
    })
}

async fn install_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation_id: Uuid,
    checked: &Checked,
    selection: &Selection,
    new_id: &mut (impl FnMut() -> Uuid + Send),
) -> Result<RecordedReceipt, Error> {
    let package = &checked.package;
    let mut receipt = RecordedReceipt {
        operation_id,
        items: Vec::new(),
    };
    let mut worlds = HashMap::new();
    let mut allocated = HashSet::new();
    for (entry, body) in &package.worlds {
        if !selection.definitions.contains(&entry.key) {
            continue;
        }
        let id = super::world_set_storage::fresh_id(tx, new_id, &mut allocated).await?;
        let world = WorldDto {
            id: id.clone(),
            name: entry.name.clone(),
            markdown: body.clone(),
            interval_seconds: entry.interval_seconds,
            revision: 1,
        };
        sqlx::query("INSERT INTO worlds(id,revision,singleton,data) VALUES(?,1,NULL,?)")
            .bind(&id)
            .bind(serde_json::to_string(&world).map_err(|_| Error::Storage)?)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        worlds.insert(&entry.key, id.clone());
        receipt.items.push(RecordedItem {
            key: entry.key.clone(),
            id,
            kind: Kind::World,
            world_id: None,
        });
    }
    for (entry, body) in &package.places {
        if !selection.definitions.contains(&entry.key) {
            continue;
        }
        let id = super::world_set_storage::fresh_id(tx, new_id, &mut allocated).await?;
        let world_id = worlds.get(&entry.world).ok_or(Error::Conflict)?.clone();
        catalog::write_record(
            tx,
            Table::Place,
            &PlaceDto {
                id: id.clone(),
                world_id: world_id.clone(),
                name: entry.name.clone(),
                markdown: body.clone(),
                revision: 0,
            },
        )
        .await?;
        receipt.items.push(RecordedItem {
            key: entry.key.clone(),
            id,
            kind: Kind::Place,
            world_id: Some(world_id),
        });
    }
    for id in worlds.values() {
        sqlx::query("DELETE FROM world_selected_places WHERE world_id=?")
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    for (entry, body, memory) in &package.residents {
        if !selection.definitions.contains(&entry.key) {
            continue;
        }
        let resident_operation = new_id();
        let package_id = uuid(&package.id)?;
        let definition = Definition {
            name: entry.name.clone(),
            soul: body.soul.clone(),
            icon_png: body.icon.clone(),
        };
        let accepted = super::resident_transfer::accept_unaffiliated_in(
            tx,
            resident_operation,
            ResidentIntake::Definition(&DefinitionPackage {
                origin: ResidentOrigin {
                    store_id: package_id,
                    world_id: package_id,
                    place_id: None,
                    resident_id: uuid(&entry.key)?,
                },
                package_id: resident_operation,
                fingerprint: sha2::Sha256::digest(checked.fingerprint.as_bytes()).into(),
                definition: ResidentDefinition {
                    icon_data_url: definition.icon_data_url(),
                    name: entry.name.clone(),
                    soul: body.soul.clone(),
                },
            }),
            PackageCopy::Existing,
            || Ok(()),
        )
        .await?;
        let memory = memory
            .as_ref()
            .filter(|_| selection.memory.contains(&entry.key));
        install_resident_details(
            tx,
            &accepted.resident_id,
            &resident_operation.to_string(),
            &entry.profile,
            memory,
        )
        .await?;
        receipt.items.push(RecordedItem {
            key: entry.key.clone(),
            id: accepted.resident_id,
            kind: Kind::Resident,
            world_id: None,
        });
    }
    Ok(receipt)
}

async fn install_resident_details(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    acceptance: &str,
    profile: &Profile,
    memory: Option<&Memory>,
) -> Result<(), Error> {
    if profile.stamina_origin.is_some() || profile.trait_origin.is_some() || memory.is_some() {
        let snapshot = match memory {
            Some(memory) => serde_json::to_value(&memory.experience).map_err(|_| Error::Storage)?,
            None => serde_json::json!({
                "revision": crate::resident_transfer::H1_REVISION,
                "selection": crate::resident_transfer::H1_SELECTION,
                "canonical": "", "blocks": [], "compacted_through": 0, "high_water": 0, "recent": [],
            }),
        };
        sqlx::query("INSERT INTO resident_remembered_transfers VALUES(?,?,?,?,?)")
            .bind(id)
            .bind(acceptance)
            .bind(serde_json::to_string(&profile.stamina_origin).map_err(|_| Error::Storage)?)
            .bind(
                profile
                    .trait_origin
                    .as_ref()
                    .map(serde_json::to_string)
                    .transpose()
                    .map_err(|_| Error::Storage)?,
            )
            .bind(snapshot.to_string())
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    super::world_set_storage::install_profile_values(tx, id, &profile.values).await?;
    if let Some(memory) = memory {
        super::resident_remembered::install_memory_head_in(tx, id, &memory.experience).await?;
        if let Some(initial) = &memory.initial {
            super::initial_memory_storage::install_transferred_in(tx, id, acceptance, initial)
                .await?;
        }
    }
    Ok(())
}

fn uuid(value: &str) -> Result<Uuid, Error> {
    Uuid::parse_str(value).map_err(|_| Error::Storage)
}
