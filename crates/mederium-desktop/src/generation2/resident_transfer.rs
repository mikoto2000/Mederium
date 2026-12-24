use super::*;
use crate::resident_transfer::{
    AcceptanceReceipt, DefinitionPackage, DestinationGuard, PackageCopy, RememberedPackage,
    RememberedResident,
};
use mederium_domain::configuration::{PlaceId, WorldId};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

const ACCEPT_DEFINITION: &str = "AcceptResidentDefinition";
const ACCEPT_REMEMBERED: &str = "AcceptRememberedResident";

impl Generation2Store {
    pub(crate) async fn accept_definition_package(
        &self,
        operation_id: Uuid,
        package: &DefinitionPackage,
        destination: &DestinationGuard,
        copy: PackageCopy,
        authorize: impl FnOnce() -> Result<(), Error>,
    ) -> Result<AcceptanceReceipt, Error> {
        self.accept_package(operation_id, package, None, destination, copy, authorize)
            .await
    }

    pub(crate) async fn accept_remembered_package(
        &self,
        operation_id: Uuid,
        package: &RememberedPackage,
        destination: &DestinationGuard,
        copy: PackageCopy,
        authorize: impl FnOnce() -> Result<(), Error>,
    ) -> Result<AcceptanceReceipt, Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let receipt = accept_remembered_in(
            &mut tx,
            operation_id,
            package,
            (destination, true),
            copy,
            authorize,
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }

    async fn accept_package(
        &self,
        operation_id: Uuid,
        package: &DefinitionPackage,
        remembered: Option<&RememberedResident>,
        destination: &DestinationGuard,
        copy: PackageCopy,
        authorize: impl FnOnce() -> Result<(), Error>,
    ) -> Result<AcceptanceReceipt, Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let receipt = accept_package_in(
            &mut tx,
            operation_id,
            package,
            remembered,
            (destination, true),
            copy,
            authorize,
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
}

pub(super) async fn accept_remembered_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation_id: Uuid,
    package: &RememberedPackage,
    target: (&DestinationGuard, bool),
    copy: PackageCopy,
    authorize: impl FnOnce() -> Result<(), Error>,
) -> Result<AcceptanceReceipt, Error> {
    let definition = DefinitionPackage {
        origin: package.origin.clone(),
        package_id: package.package_id,
        fingerprint: package.fingerprint,
        definition: package.resident.definition.clone(),
    };
    accept_package_in(
        tx,
        operation_id,
        &definition,
        Some(&package.resident),
        target,
        copy,
        authorize,
    )
    .await
}

async fn accept_package_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation_id: Uuid,
    package: &DefinitionPackage,
    remembered: Option<&RememberedResident>,
    (destination, selected): (&DestinationGuard, bool),
    copy: PackageCopy,
    authorize: impl FnOnce() -> Result<(), Error>,
) -> Result<AcceptanceReceipt, Error> {
    package.origin.validate()?;
    if operation_id.is_nil()
        || package.package_id.is_nil()
        || destination.world_revision <= 0
        || destination.place_revision <= 0
    {
        return Err(Error::InvalidInput);
    }
    WorldId::parse(&destination.world_id)?;
    PlaceId::parse(&destination.place_id)?;
    let agent = catalog::normalize_agent(AgentDto {
        id: String::new(),
        world_id: destination.world_id.clone(),
        name: package.definition.name.clone(),
        markdown: package.definition.soul.clone(),
        icon_data_url: package.definition.icon_data_url.clone(),
        revision: 0,
        model_profile_id: None,
    })?;
    let source_store_id = package.origin.store_id.to_string();
    let package_id = package.package_id.to_string();
    let source_world_id = package.origin.world_id.to_string();
    let source_place_id = package.origin.place_id.map(|id| id.to_string());
    let source_resident_id = package.origin.resident_id.to_string();
    let operation_type = if remembered.is_some() {
        ACCEPT_REMEMBERED
    } else {
        ACCEPT_DEFINITION
    };
    let mut fingerprint = hash(&json!([
        package.fingerprint,
        source_world_id,
        source_place_id,
        source_resident_id,
        agent.name,
        agent.markdown,
        agent.icon_data_url
    ]))?;
    if let Some(snapshot) = remembered {
        fingerprint = hash(&json!([
            fingerprint,
            super::resident_remembered::fingerprint_material(snapshot)
        ]))?;
    }
    let prior = match copy {
        PackageCopy::Existing => None,
        PackageCopy::Additional(id) => Some(id.to_string()),
    };
    let request = json!({"fingerprint": hash(&json!([
            source_store_id, package_id, fingerprint, destination.world_id, destination.world_revision,
            destination.place_id, destination.place_revision, prior
        ]))?}).to_string();
    let operation_id = operation_id.to_string();
    let replay: Option<(String, String, String)> = sqlx::query_as(
            "SELECT operation,request,COALESCE(json_extract(receipt,'$.acceptanceId'),'') FROM resource_commands WHERE id=?",
        )
        .bind(&operation_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
    if let Some((operation, previous, acceptance_id)) = replay {
        if operation != operation_type || previous != request {
            return Err(Error::Conflict);
        }
        return receipt_in(tx, &acceptance_id).await;
    }

    let first: Option<(String, String)> = sqlx::query_as(
            "SELECT id,payload_fingerprint FROM resident_transfer_acceptances WHERE source_store_id=? AND package_id=? AND prior_acceptance_id IS NULL",
        )
        .bind(&source_store_id)
        .bind(&package_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
    let acceptance_id = match (first, prior.as_deref()) {
        (Some((_, expected)), _) if expected != fingerprint => return Err(Error::Conflict),
        (Some((first_id, _)), None) => Some(first_id),
        (Some((first_id, _)), Some(prior_id)) if first_id == prior_id => None,
        (None, None) => None,
        _ => return Err(Error::Conflict),
    };
    let acceptance_id = if let Some(id) = acceptance_id {
        id
    } else {
        if selected {
            check_destination(tx, destination).await?;
        } else {
            check_scope(tx, destination, false).await?;
        }
        authorize()?;
        catalog::write_record(tx, Table::Agent, &agent).await?;
        management::register_agent(tx, &agent).await?;
        sqlx::query("UPDATE resident_placements SET place_id=? WHERE agent_id=?")
            .bind(&destination.place_id)
            .bind(&agent.id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query(
                "INSERT INTO resident_transfer_acceptances(
                    id,source_store_id,package_id,payload_fingerprint,source_world_id,source_place_id,
                    source_resident_id,world_id,place_id,resident_id,prior_acceptance_id)
                 VALUES(?,?,?,?,?,?,?,?,?,?,?)",
            )
            .bind(&operation_id)
            .bind(&source_store_id)
            .bind(&package_id)
            .bind(&fingerprint)
            .bind(&source_world_id)
            .bind(source_place_id.as_deref())
            .bind(&source_resident_id)
            .bind(&destination.world_id)
            .bind(&destination.place_id)
            .bind(&agent.id)
            .bind(prior.as_deref())
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        if let Some(snapshot) = remembered {
            let energy = snapshot.validate_assessment_and_memory()?;
            super::resident_remembered::install_remembered_in(
                tx,
                &agent.id,
                &operation_id,
                snapshot,
                energy,
            )
            .await?;
        }
        operation_id.clone()
    };
    sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,?,?,?)")
        .bind(&operation_id)
        .bind(operation_type)
        .bind(&request)
        .bind(json!({"acceptanceId": acceptance_id}).to_string())
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    receipt_in(tx, &acceptance_id).await
}

fn hash(value: &serde_json::Value) -> Result<String, Error> {
    let bytes = serde_json::to_vec(value).map_err(|_| Error::Storage)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub(super) async fn check_destination(
    tx: &mut Transaction<'_, Sqlite>,
    destination: &DestinationGuard,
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
    check_scope(tx, destination, true).await
}

pub(super) async fn check_scope(
    tx: &mut Transaction<'_, Sqlite>,
    destination: &DestinationGuard,
    selected: bool,
) -> Result<(), Error> {
    let matches: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM places p JOIN worlds w ON w.id=p.world_id
         JOIN place_checkpoints c ON c.place_id=p.id
         WHERE w.id=? AND w.revision=? AND p.id=? AND p.revision=?
           AND c.lifecycle IN ('Stopped','Paused') AND c.run_intent=0
           AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)
           AND (NOT ? OR EXISTS(SELECT 1 FROM selected_observation_place s WHERE s.id=p.id)))",
    )
    .bind(&destination.world_id)
    .bind(destination.world_revision)
    .bind(&destination.place_id)
    .bind(destination.place_revision)
    .bind(selected)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !matches {
        return Err(Error::Conflict);
    }
    Ok(())
}

async fn receipt_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> Result<AcceptanceReceipt, Error> {
    let (store_id, world_id, place_id, resident_id, deleted): (String, String, String, String, bool) =
        sqlx::query_as(
            "SELECT s.id,a.world_id,a.place_id,a.resident_id,
                    NOT EXISTS(SELECT 1 FROM agents r WHERE r.id=a.resident_id AND r.world_id=a.world_id)
             FROM resident_transfer_acceptances a CROSS JOIN resource_store_identity s
             WHERE a.id=? AND s.singleton=1",
        )
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(AcceptanceReceipt {
        acceptance_id: Uuid::parse_str(id).map_err(|_| Error::Storage)?,
        store_id: Uuid::parse_str(&store_id).map_err(|_| Error::Storage)?,
        world_id,
        place_id,
        resident_id,
        deleted,
    })
}
