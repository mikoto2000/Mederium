//! Owner-bound initial memory and its immutable acceptance provenance.
#[cfg(any(test, all(windows, feature = "app-shell")))]
use super::AgentDto;
use super::{storage, Error};
use crate::resident_transfer::initial_memory::Placement;
#[cfg(any(test, all(windows, feature = "app-shell")))]
use mederium_domain::memory::MemoryUnits;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

fn digest_body(body: &str) -> String {
    format!("{:x}", Sha256::digest(body.as_bytes()))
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

    #[cfg(test)]
    pub(crate) fn world_id(&self) -> &str {
        &self.world_id
    }

    #[cfg(test)]
    pub(crate) fn operation_id(&self) -> &str {
        &self.operation_id
    }

    #[cfg(test)]
    pub(crate) fn resident_id(&self) -> &str {
        &self.resident_id
    }

    #[cfg(test)]
    pub(crate) fn resident_key(&self) -> &str {
        &self.resident_key
    }

    #[cfg(test)]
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
            || digest_body(&body) != origin.body_sha256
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

#[cfg(any(test, all(windows, feature = "app-shell")))]
pub(super) async fn insert_world_seed_in(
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
        .bind(digest_body(body))
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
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
    let world: Option<Option<String>> = sqlx::query_scalar(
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
    if let Some(placement) = transferred_in(tx, world.as_deref(), resident_id).await? {
        return Ok(Some(placement));
    }
    Ok(read_world_seed_in(tx, world.as_deref(), resident_id)
        .await?
        .map(|seed| Placement { seed, slot: 0 }))
}

pub(crate) async fn read_in(
    tx: &mut Transaction<'_, Sqlite>,
    world_id: &str,
    resident_id: &str,
) -> Result<Option<InitialMemory>, Error> {
    read_current_in(tx, Some(world_id), resident_id).await
}

async fn read_current_in(
    tx: &mut Transaction<'_, Sqlite>,
    world_id: Option<&str>,
    resident_id: &str,
) -> Result<Option<InitialMemory>, Error> {
    if let Some(placement) = transferred_in(tx, world_id, resident_id).await? {
        return Ok(Some(placement.seed));
    }
    read_world_seed_in(tx, world_id, resident_id).await
}

async fn read_world_seed_in(
    tx: &mut Transaction<'_, Sqlite>,
    world_id: Option<&str>,
    resident_id: &str,
) -> Result<Option<InitialMemory>, Error> {
    let row: Option<(String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT store.id,m.operation_id,m.resident_key,m.body,m.body_sha256,m.world_id
             FROM world_set_initial_memory m JOIN agents a ON a.id=m.agent_id
             CROSS JOIN resource_store_identity store
             WHERE a.world_id IS ? AND m.agent_id=? AND store.singleton=1
               AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=m.agent_id)",
    )
    .bind(world_id)
    .bind(resident_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let Some((store_id, operation_id, resident_key, body, body_sha256, original_world)) = row
    else {
        return Ok(None);
    };
    if body.trim().is_empty() || digest_body(&body) != body_sha256 {
        return Err(Error::Storage);
    }
    Ok(Some(InitialMemory {
        origin: InitialMemoryOrigin {
            store_id,
            operation_id,
            world_id: original_world,
            resident_id: resident_id.to_owned(),
            resident_key,
            body_sha256,
        },
        body,
    }))
}

async fn transferred_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: Option<&str>,
    agent: &str,
) -> Result<Option<Placement>, Error> {
    let value: Option<String> = sqlx::query_scalar(
        "SELECT s.placement FROM resident_transfer_initial_memory s
         JOIN resident_transfer_acceptances t ON t.id=s.acceptance_id AND t.resident_id=s.agent_id
         JOIN agents a ON a.id=t.resident_id
         WHERE a.world_id IS ? AND a.id=?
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
    let world: Option<Option<String>> =
        sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
            .bind(agent)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    match world {
        Some(world) => read_current_in(tx, world.as_deref(), agent).await,
        None => Ok(None),
    }
}
