//! Isolated storage contract. There is no product migration or Native command
//! for this record. The candidate uses the same acceptance transaction as v1.
use super::*;
use crate::resident_transfer::initial_memory::Placement;
use crate::world_set::initial_memory_archive::Decoded;
use mederium_domain::memory::MemoryUnits;
use std::collections::BTreeMap;

pub(crate) struct ExportedMemory {
    pub bodies: BTreeMap<String, String>,
    pub revisions: BTreeMap<String, i64>,
}

pub(super) async fn capture_selected_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &Scope,
    selected: &HashMap<String, String>,
) -> Result<ExportedMemory, Error> {
    let mut bodies = BTreeMap::new();
    let mut revisions = BTreeMap::new();
    let mut total = 0;
    for (owner, key) in selected {
        crate::generation2::resident_capture::check_resident_quiescent(tx, &scope.world_id, owner)
            .await?;
        let (revision, body) =
            crate::memory::transfer_snapshot::committed_body_in(tx, owner).await?;
        if body.len() > world_set::BODY_LIMIT {
            return Err(Error::InvalidInput);
        }
        total += body.len();
        if total > world_set::FILE_LIMIT {
            return Err(Error::InvalidInput);
        }
        revisions.insert(key.clone(), revision);
        if !body.is_empty() {
            bodies.insert(key.clone(), body);
        }
    }
    Ok(ExportedMemory { bodies, revisions })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InitialMemoryOrigin {
    store_id: String,
    operation_id: String,
    world_id: String,
    resident_id: String,
    resident_key: String,
    body_sha256: String,
}

impl InitialMemoryOrigin {
    pub(crate) fn same_world_set_acceptance(
        &self,
        receipt: &crate::resident_transfer::WorldSetAssessmentReceipt,
    ) -> bool {
        self.store_id == receipt.store_id.to_string()
            && self.world_id == receipt.world_id.to_string()
            && self.resident_id == receipt.resident_id.to_string()
            && self.operation_id == receipt.acceptance_id.to_string()
    }

    pub(crate) fn world_id(&self) -> &str {
        &self.world_id
    }

    pub(crate) fn operation_id(&self) -> &str {
        &self.operation_id
    }

    pub(crate) fn resident_id(&self) -> &str {
        &self.resident_id
    }

    pub(crate) fn resident_key(&self) -> &str {
        &self.resident_key
    }

    pub(crate) fn body_sha256(&self) -> &str {
        &self.body_sha256
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InitialMemory {
    origin: InitialMemoryOrigin,
    body: String,
}

impl InitialMemory {
    pub(crate) fn from_portable(origin: InitialMemoryOrigin, body: String) -> Result<Self, Error> {
        if [
            &origin.store_id,
            &origin.operation_id,
            &origin.world_id,
            &origin.resident_id,
            &origin.resident_key,
        ]
        .into_iter()
        .any(|value| {
            !Uuid::parse_str(value).is_ok_and(|id| !id.is_nil() && id.to_string() == *value)
        }) || body.trim().is_empty()
            || body.len() > 1024 * 1024
            || world_set::sha256(body.as_bytes()) != origin.body_sha256
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self { origin, body })
    }

    pub(crate) fn origin(&self) -> &InitialMemoryOrigin {
        &self.origin
    }

    pub(crate) fn body(&self) -> &str {
        &self.body
    }
}

pub(crate) async fn install_fixture(store: &Generation2Store) -> Result<(), Error> {
    sqlx::raw_sql(
        "CREATE TABLE world_set_initial_memory (
            agent_id TEXT PRIMARY KEY REFERENCES agents(id) ON DELETE CASCADE,
            operation_id TEXT NOT NULL,
            world_id TEXT NOT NULL,
            resident_key TEXT NOT NULL,
            body TEXT NOT NULL CHECK(length(CAST(body AS BLOB)) BETWEEN 1 AND 1048576),
            body_sha256 TEXT NOT NULL CHECK(length(body_sha256)=64 AND body_sha256 NOT GLOB '*[^0-9a-f]*'),
            UNIQUE(operation_id,resident_key),
            FOREIGN KEY(operation_id,world_id) REFERENCES world_set_receipts(operation_id,world_id)
        ) STRICT;
        CREATE TRIGGER world_set_initial_memory_owner BEFORE INSERT ON world_set_initial_memory
        WHEN NOT EXISTS (
            SELECT 1 FROM agents a JOIN memberships m ON m.agent_id=a.id
            WHERE a.id=NEW.agent_id AND a.world_id=NEW.world_id AND a.model_profile_id IS NULL
              AND m.present=0
              AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)
        )
        BEGIN SELECT RAISE(ABORT,'WorldSetInitialMemoryOwnerRequired'); END;
        CREATE TRIGGER world_set_initial_memory_immutable BEFORE UPDATE ON world_set_initial_memory
        BEGIN SELECT RAISE(ABORT,'WorldSetInitialMemoryImmutable'); END;
        CREATE TABLE resident_transfer_initial_memory (
            agent_id TEXT PRIMARY KEY REFERENCES resident_remembered_transfers(agent_id) ON DELETE CASCADE,
            acceptance_id TEXT NOT NULL UNIQUE REFERENCES resident_transfer_acceptances(id),
            placement TEXT NOT NULL CHECK(json_valid(placement))
        ) STRICT;
        CREATE TRIGGER resident_transfer_initial_memory_owner BEFORE INSERT ON resident_transfer_initial_memory
        WHEN NOT EXISTS (
            SELECT 1 FROM resident_remembered_transfers t JOIN resident_transfer_acceptances a ON a.id=t.acceptance_id
            JOIN agents owner ON owner.id=a.resident_id AND owner.world_id=a.world_id
            WHERE t.agent_id=NEW.agent_id AND owner.id=t.agent_id AND a.id=NEW.acceptance_id
        )
        BEGIN SELECT RAISE(ABORT,'ResidentTransferInitialMemoryOwnerRequired'); END;
        CREATE TRIGGER resident_transfer_initial_memory_immutable BEFORE UPDATE ON resident_transfer_initial_memory
        BEGIN SELECT RAISE(ABORT,'ResidentTransferInitialMemoryImmutable'); END;",
    )
    .execute(&store.resources().pool)
    .await
    .map_err(storage)?;
    Ok(())
}

pub(crate) async fn install_transferred_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    acceptance: &str,
    placement: &Placement,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO resident_transfer_initial_memory VALUES(?,?,?)")
        .bind(agent)
        .bind(acceptance)
        .bind(serde_json::to_string(placement).map_err(|_| Error::Storage)?)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

pub(super) async fn insert_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation: &str,
    owner: &AgentDto,
    resident_key: &str,
    body: &str,
) -> Result<(), Error> {
    let capacity: i64 =
        sqlx::query_scalar("SELECT long_capacity FROM resident_memory_traits WHERE agent_id=?")
            .bind(&owner.id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    let capacity = MemoryUnits::new(u64::try_from(capacity).map_err(|_| Error::Storage)?);
    if !MemoryUnits::from_text(body).fits_within(capacity) {
        return Err(Error::MemoryCapacityExceeded);
    }
    sqlx::query("INSERT INTO world_set_initial_memory VALUES(?,?,?,?,?,?)")
        .bind(&owner.id)
        .bind(operation)
        .bind(&owner.world_id)
        .bind(resident_key)
        .bind(body)
        .bind(world_set::sha256(body.as_bytes()))
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

impl Generation2Store {
    pub(crate) async fn inspect_initial_world_set(
        &self,
        package: &Decoded,
        scope: Option<&Scope>,
    ) -> Result<(bool, Option<Receipt>), Error> {
        self.inspect_world_set(package.package(), package.fingerprint(), scope)
            .await
    }

    pub(crate) async fn accept_initial_world_set(
        &self,
        package: &Decoded,
        acceptance: Acceptance<'_>,
        new_id: impl FnMut() -> Uuid + Send,
        authorize: impl Fn() -> Result<(), Error> + Send,
    ) -> Result<Receipt, Error> {
        self.accept_world_set_intake(
            Intake {
                definitions: package.package(),
                fingerprint: package.fingerprint(),
                initial_memory: Some(package),
            },
            acceptance,
            new_id,
            authorize,
        )
        .await
    }

    pub(crate) async fn read_initial_world_memory(
        &self,
        world_id: &str,
        resident_id: &str,
    ) -> Result<Option<InitialMemory>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        read_in(&mut tx, world_id, resident_id).await
    }
}

pub(crate) async fn pending_in(
    tx: &mut Transaction<'_, Sqlite>,
    resident_id: &str,
) -> Result<Option<InitialMemory>, Error> {
    Ok(pending_placement_in(tx, resident_id)
        .await?
        .map(|placement| placement.seed))
}

pub(crate) async fn pending_placement_in(
    tx: &mut Transaction<'_, Sqlite>,
    resident_id: &str,
) -> Result<Option<Placement>, Error> {
    let fixture_installed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='world_set_initial_memory')",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !fixture_installed {
        return Ok(None);
    }
    let world: Option<String> = sqlx::query_scalar(
        "SELECT a.world_id FROM agents a WHERE a.id=?
         AND NOT EXISTS(SELECT 1 FROM memory_heads h WHERE h.agent_id=a.id AND h.summary_source_id IS NOT NULL)",
    )
    .bind(resident_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let Some(world) = world else {
        return Ok(None);
    };
    if let Some(placement) = transferred_in(tx, &world, resident_id).await? {
        return Ok(Some(placement));
    }
    Ok(read_in(tx, &world, resident_id)
        .await?
        .map(|seed| Placement { seed, slot: 0 }))
}

pub(crate) async fn read_in(
    tx: &mut Transaction<'_, Sqlite>,
    world_id: &str,
    resident_id: &str,
) -> Result<Option<InitialMemory>, Error> {
    if let Some(placement) = transferred_in(tx, world_id, resident_id).await? {
        return Ok(Some(placement.seed));
    }
    let row: Option<(String, String, String, String, String)> = sqlx::query_as(
            "SELECT store.id,m.operation_id,m.resident_key,m.body,m.body_sha256
             FROM world_set_initial_memory m JOIN agents a ON a.id=m.agent_id AND a.world_id=m.world_id
             CROSS JOIN resource_store_identity store
             WHERE m.world_id=? AND m.agent_id=? AND store.singleton=1
               AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=m.world_id)
               AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=m.agent_id)",
        )
        .bind(world_id)
        .bind(resident_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
    let Some((store_id, operation_id, resident_key, body, body_sha256)) = row else {
        return Ok(None);
    };
    if body.trim().is_empty() || world_set::sha256(body.as_bytes()) != body_sha256 {
        return Err(Error::Storage);
    }
    Ok(Some(InitialMemory {
        origin: InitialMemoryOrigin {
            store_id,
            operation_id,
            world_id: world_id.to_owned(),
            resident_id: resident_id.to_owned(),
            resident_key,
            body_sha256,
        },
        body,
    }))
}

async fn transferred_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    agent: &str,
) -> Result<Option<Placement>, Error> {
    let value: Option<String> = sqlx::query_scalar(
        "SELECT s.placement FROM resident_transfer_initial_memory s
         JOIN resident_transfer_acceptances t ON t.id=s.acceptance_id AND t.resident_id=s.agent_id
         JOIN agents a ON a.id=t.resident_id AND a.world_id=t.world_id
         WHERE a.world_id=? AND a.id=?
           AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=a.world_id)
           AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)",
    )
    .bind(world)
    .bind(agent)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    value
        .map(|value| {
            let Placement { seed, slot } =
                serde_json::from_str(&value).map_err(|_| Error::Storage)?;
            Ok(Placement {
                seed: InitialMemory::from_portable(seed.origin, seed.body)
                    .map_err(|_| Error::Storage)?,
                slot,
            })
        })
        .transpose()
}

pub(crate) async fn owned_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<Option<InitialMemory>, Error> {
    let world: Option<String> = sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
        .bind(agent)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
    match world {
        Some(world) => read_in(tx, &world, agent).await,
        None => Ok(None),
    }
}
