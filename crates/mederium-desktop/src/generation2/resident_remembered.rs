use super::*;
use crate::resident_transfer::{AssessedState, RememberedResident, TransferMemoryTraits};
use mederium_domain::resources::energy::Energy;
use serde_json::json;
use sqlx::{Sqlite, Transaction};

pub(super) async fn install_remembered_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    acceptance_id: &str,
    resident: &RememberedResident,
    energy: Energy,
) -> Result<(), Error> {
    let assessment = &resident.assessment;
    let stamina_origin =
        serde_json::to_string(&assessment.stamina_origin).map_err(|_| Error::Storage)?;
    let (memory_origin, trait_origin) = match &assessment.traits {
        TransferMemoryTraits::Provisional => ("Provisional", None),
        TransferMemoryTraits::Assessed { origin, .. } => (
            "Assessed",
            Some(serde_json::to_string(origin).map_err(|_| Error::Storage)?),
        ),
    };
    let snapshot = serde_json::to_string(&resident.memory).map_err(|_| Error::Storage)?;
    sqlx::query("INSERT INTO resident_remembered_transfers VALUES(?,?,?,?,?)")
        .bind(agent)
        .bind(acceptance_id)
        .bind(stamina_origin)
        .bind(trait_origin)
        .bind(snapshot)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO resident_assessments VALUES(?,NULL,?,?,1,NULL)")
        .bind(agent)
        .bind(i64::from(energy.level().value()))
        .bind(energy.capacity())
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO resident_energy VALUES(?,?,?,0,1)")
        .bind(agent)
        .bind(energy.capacity())
        .bind(energy.raw())
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    let (short_level, long_level, short_basis, long_basis, soul_hash, evaluation_version) =
        match &assessment.traits {
            TransferMemoryTraits::Provisional => (None, None, None, None, None, None),
            TransferMemoryTraits::Assessed { axes, origin } => (
                Some(i64::from(axes.short.level.get())),
                Some(i64::from(axes.long.level.get())),
                Some(axes.short.basis.storage()),
                Some(axes.long.basis.storage()),
                Some(hex(origin.soul_sha256())),
                Some(origin.version()),
            ),
        };
    sqlx::query("INSERT INTO resident_memory_traits VALUES(?,1,?,?,?,?,?,?,?,?,?,?,NULL)")
        .bind(agent)
        .bind(memory_origin)
        .bind(i64::try_from(assessment.short_capacity.get()).map_err(|_| Error::Overflow)?)
        .bind(i64::try_from(assessment.long_capacity.get()).map_err(|_| Error::Overflow)?)
        .bind(short_level)
        .bind(long_level)
        .bind(short_basis)
        .bind(long_basis)
        .bind(soul_hash)
        .bind(evaluation_version)
        .bind(&assessment.memory_table_version)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    install_memory_head_in(tx, agent, &resident.memory).await?;
    sqlx::query("UPDATE resource_residents SET state='Assessed',revision=revision+1 WHERE agent_id=? AND state='Pending'")
        .bind(agent).execute(&mut **tx).await.map_err(storage)?;
    Ok(())
}

pub(super) async fn install_memory_head_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
    memory: &crate::resident_transfer::H1Snapshot,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO resident_memory_cursors VALUES(?,?)")
        .bind(agent)
        .bind(memory.high_water)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO memory_heads(agent_id,revision,compacted_through) VALUES(?,1,?)")
        .bind(agent)
        .bind(memory.compacted_through)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

pub(super) fn fingerprint_material(resident: &RememberedResident) -> serde_json::Value {
    let AssessedState {
        stamina,
        stamina_origin,
        energy_capacity,
        raw_energy,
        memory_table_version,
        short_capacity,
        long_capacity,
        traits,
    } = &resident.assessment;
    let traits = match traits {
        TransferMemoryTraits::Provisional => json!("Provisional"),
        TransferMemoryTraits::Assessed { axes, origin } => json!([
            axes.short.level.get(),
            axes.short.basis.storage(),
            axes.long.level.get(),
            axes.long.basis.storage(),
            origin,
        ]),
    };
    json!([
        stamina.value(),
        stamina_origin,
        energy_capacity,
        raw_energy,
        memory_table_version,
        short_capacity.get(),
        long_capacity.get(),
        traits,
        resident.memory,
    ])
}

fn hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
