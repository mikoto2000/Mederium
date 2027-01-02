use super::*;
use crate::resident_transfer::{
    AcceptanceReceipt, DefinitionPackage, DestinationGuard, PackageCopy, RememberedPackage,
    RememberedResident,
};
use mederium_domain::configuration::{PlaceId, WorldId};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{Row, Sqlite, Transaction};
use uuid::Uuid;

const ACCEPT_DEFINITION: &str = "AcceptResidentDefinition";
const ACCEPT_REMEMBERED: &str = "AcceptRememberedResident";
const ACCEPT_WITH_PROVENANCE: &str = "AcceptResidentWithProvenance";

impl Generation2Store {
    #[cfg(any(
        feature = "app-shell",
        all(windows, any(feature = "local-evaluation-cli", test))
    ))]
    pub(crate) async fn definition_file_store_id(&self) -> Result<String, Error> {
        sqlx::query_scalar("SELECT id FROM resource_store_identity WHERE singleton=1")
            .fetch_one(&self.resources().pool)
            .await
            .map_err(storage)
    }

    #[cfg(any(test, feature = "app-shell"))]
    pub(crate) async fn known_definition_file(
        &self,
        package: &DefinitionPackage,
    ) -> Result<Option<AcceptanceReceipt>, Error> {
        self.known_file(package, None, None).await
    }

    #[cfg(any(test, feature = "app-shell"))]
    pub(crate) async fn known_remembered_file(
        &self,
        package: &RememberedPackage,
    ) -> Result<Option<AcceptanceReceipt>, Error> {
        let definition = remembered_definition(package);
        self.known_file(&definition, Some(&package.resident), None)
            .await
    }

    #[cfg(all(windows, feature = "app-shell"))]
    pub(crate) async fn known_resident_with_initial(
        &self,
        package: &crate::resident_transfer::initial_memory::Package,
    ) -> Result<Option<AcceptanceReceipt>, Error> {
        let base = package.base();
        self.known_file(
            &remembered_definition(base),
            Some(&base.resident),
            Some(package),
        )
        .await
    }

    #[cfg(any(test, feature = "app-shell"))]
    async fn known_file(
        &self,
        package: &DefinitionPackage,
        remembered: Option<&RememberedResident>,
        provenance: Option<&crate::resident_transfer::initial_memory::Package>,
    ) -> Result<Option<AcceptanceReceipt>, Error> {
        let agent = definition_agent(package, &package.origin.world_id.to_string())?;
        let (_, fingerprint) = acceptance_identity(package, &agent, remembered, provenance)?;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let Some((id, previous)) = prior_acceptance_in(
            &mut tx,
            &package.origin.store_id.to_string(),
            &package.package_id.to_string(),
        )
        .await?
        else {
            return Ok(None);
        };
        if previous != fingerprint {
            return Err(Error::Conflict);
        }
        receipt_in(&mut tx, &id).await.map(Some)
    }

    #[cfg(any(test, feature = "app-shell"))]
    pub(crate) async fn known_file_operation(
        &self,
        operation_id: Uuid,
        additional_copy: bool,
    ) -> Result<Option<AcceptanceReceipt>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let prior: Option<(String, bool)> = sqlx::query_as(
            "SELECT a.id,a.prior_acceptance_id IS NOT NULL
             FROM resource_commands c JOIN resident_transfer_acceptances a
             ON a.id=json_extract(c.receipt,'$.acceptanceId')
             WHERE c.id=? AND c.operation IN (?,?,?)
               AND NOT EXISTS(SELECT 1 FROM local_resident_transfers l WHERE l.acceptance_id=a.id)",
        )
        .bind(operation_id.to_string())
        .bind(ACCEPT_DEFINITION)
        .bind(ACCEPT_REMEMBERED)
        .bind(ACCEPT_WITH_PROVENANCE)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let Some((receipt, was_additional_copy)) = prior else {
            return Ok(None);
        };
        if was_additional_copy != additional_copy {
            return Err(Error::Conflict);
        }
        receipt_in(&mut tx, &receipt).await.map(Some)
    }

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
            Some((destination, true)),
            copy,
            authorize,
            None,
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
    let definition = remembered_definition(package);
    accept_package_in(
        tx,
        operation_id,
        &definition,
        Some(&package.resident),
        Some(target),
        copy,
        authorize,
        None,
    )
    .await
}

pub(super) async fn accept_with_initial_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation: Uuid,
    package: &crate::resident_transfer::initial_memory::Package,
    target: (&DestinationGuard, bool),
    copy: PackageCopy,
    authorize: impl FnOnce() -> Result<(), Error>,
) -> Result<AcceptanceReceipt, Error> {
    let base = package.base();
    accept_package_in(
        tx,
        operation,
        &remembered_definition(base),
        Some(&base.resident),
        Some(target),
        copy,
        authorize,
        Some(package),
    )
    .await
}

impl Generation2Store {
    #[cfg(any(test, all(windows, feature = "app-shell")))]
    pub(crate) async fn accept_resident_with_initial(
        &self,
        operation: Uuid,
        package: &crate::resident_transfer::initial_memory::Package,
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
        let receipt = accept_with_initial_in(
            &mut tx,
            operation,
            package,
            (destination, true),
            copy,
            authorize,
        )
        .await?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
}

// Shared acceptance for a resident record selected independently of any world
// or place. A world-set importer can call it inside its own writer transaction.
pub(crate) async fn accept_unaffiliated_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation: Uuid,
    intake: crate::resident_transfer::ResidentIntake<'_>,
    copy: PackageCopy,
    authorize: impl FnOnce() -> Result<(), Error>,
) -> Result<AcceptanceReceipt, Error> {
    use crate::resident_transfer::ResidentIntake;
    match intake {
        ResidentIntake::Definition(package) => {
            accept_package_in(tx, operation, package, None, None, copy, authorize, None).await
        }
        ResidentIntake::Remembered(package) => {
            accept_package_in(
                tx,
                operation,
                &remembered_definition(package),
                Some(&package.resident),
                None,
                copy,
                authorize,
                None,
            )
            .await
        }
        ResidentIntake::WithInitial(package) => {
            let base = package.base();
            accept_package_in(
                tx,
                operation,
                &remembered_definition(base),
                Some(&base.resident),
                None,
                copy,
                authorize,
                Some(package),
            )
            .await
        }
    }
}

async fn accept_package_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation_id: Uuid,
    package: &DefinitionPackage,
    remembered: Option<&RememberedResident>,
    target: Option<(&DestinationGuard, bool)>,
    copy: PackageCopy,
    authorize: impl FnOnce() -> Result<(), Error>,
    provenance: Option<&crate::resident_transfer::initial_memory::Package>,
) -> Result<AcceptanceReceipt, Error> {
    package.origin.validate()?;
    if operation_id.is_nil() || package.package_id.is_nil() {
        return Err(Error::InvalidInput);
    }
    if let Some((destination, _)) = target {
        if destination.world_revision <= 0 || destination.place_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        WorldId::parse(&destination.world_id)?;
        PlaceId::parse(&destination.place_id)?;
    }
    let agent = definition_agent(package, &package.origin.world_id.to_string())?;
    let destination = target.map(|(destination, _)| destination);
    let source_store_id = package.origin.store_id.to_string();
    let package_id = package.package_id.to_string();
    let source_world_id = package.origin.world_id.to_string();
    let source_place_id = package.origin.place_id.map(|id| id.to_string());
    let source_resident_id = package.origin.resident_id.to_string();
    let (operation_type, fingerprint) =
        acceptance_identity(package, &agent, remembered, provenance)?;
    let prior = match copy {
        PackageCopy::Existing => None,
        PackageCopy::Additional(id) => Some(id.to_string()),
    };
    let request = json!({"fingerprint": hash(&json!([
            source_store_id, package_id, fingerprint, destination.map(|d| &d.world_id),
            destination.map(|d| d.world_revision), destination.map(|d| &d.place_id),
            destination.map(|d| d.place_revision), prior
        ]))?})
    .to_string();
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

    let first = prior_acceptance_in(tx, &source_store_id, &package_id).await?;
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
        if let Some((destination, selected)) = target {
            if selected {
                check_destination(tx, destination).await?;
            } else {
                check_scope(tx, destination, false).await?;
            }
        } else {
            super::resident_membership::require_quiet(tx).await?;
        }
        authorize()?;
        let world_id = destination.map(|d| d.world_id.as_str());
        let mut data = serde_json::to_value(&agent).map_err(|_| Error::Storage)?;
        data["worldId"] = json!(world_id);
        catalog::write_record(tx, Table::Agent, &data).await?;
        management::register_resident(tx, world_id, &agent.id, &agent.markdown).await?;
        if let Some(destination) = destination {
            management::place_agent(tx, &agent.id, &destination.place_id).await?;
        }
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
            .bind(world_id)
            .bind(destination.map(|d| &d.place_id))
            .bind(&agent.id)
            .bind(prior.as_deref())
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        if let Some(snapshot) = remembered {
            let energy = if let Some(provenance) = provenance {
                if provenance.initial().is_some() {
                    snapshot
                        .memory
                        .validate_with_initial(snapshot.assessment.long_capacity)?;
                } else {
                    snapshot
                        .memory
                        .validate(snapshot.assessment.long_capacity)?;
                }
                snapshot.assessment.validate(&snapshot.definition.soul)?
            } else {
                snapshot.validate_assessment_and_memory()?
            };
            super::resident_remembered::install_remembered_in(
                tx,
                &agent.id,
                &operation_id,
                snapshot,
                energy,
            )
            .await?;
            if let Some(placement) = provenance.and_then(|package| package.initial()) {
                super::initial_memory_storage::install_transferred_in(
                    tx,
                    &agent.id,
                    &operation_id,
                    placement,
                )
                .await?;
            }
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

fn acceptance_identity(
    package: &DefinitionPackage,
    agent: &AgentDto,
    remembered: Option<&RememberedResident>,
    provenance: Option<&crate::resident_transfer::initial_memory::Package>,
) -> Result<(&'static str, String), Error> {
    let fingerprint = package_fingerprint(package, agent, remembered)?;
    Ok(match provenance {
        Some(provenance) => (
            ACCEPT_WITH_PROVENANCE,
            hash(&json!([fingerprint, provenance.initial()]))?,
        ),
        None if remembered.is_some() => (ACCEPT_REMEMBERED, fingerprint),
        None => (ACCEPT_DEFINITION, fingerprint),
    })
}

fn definition_agent(package: &DefinitionPackage, world_id: &str) -> Result<AgentDto, Error> {
    catalog::normalize_agent(AgentDto {
        id: String::new(),
        world_id: world_id.to_owned(),
        name: package.definition.name.clone(),
        markdown: package.definition.soul.clone(),
        icon_data_url: package.definition.icon_data_url.clone(),
        revision: 0,
        model_profile_id: None,
    })
}

fn package_fingerprint(
    package: &DefinitionPackage,
    agent: &AgentDto,
    remembered: Option<&RememberedResident>,
) -> Result<String, Error> {
    let fingerprint = hash(&json!([
        package.fingerprint,
        package.origin.world_id.to_string(),
        package.origin.place_id.map(|id| id.to_string()),
        package.origin.resident_id.to_string(),
        agent.name,
        agent.markdown,
        agent.icon_data_url
    ]))?;
    match remembered {
        Some(snapshot) => hash(&json!([
            fingerprint,
            super::resident_remembered::fingerprint_material(snapshot)
        ])),
        None => Ok(fingerprint),
    }
}

fn remembered_definition(package: &RememberedPackage) -> DefinitionPackage {
    DefinitionPackage {
        origin: package.origin.clone(),
        package_id: package.package_id,
        fingerprint: package.fingerprint,
        definition: package.resident.definition.clone(),
    }
}

async fn prior_acceptance_in(
    tx: &mut Transaction<'_, Sqlite>,
    store_id: &str,
    package_id: &str,
) -> Result<Option<(String, String)>, Error> {
    sqlx::query_as(
        "SELECT id,payload_fingerprint FROM resident_transfer_acceptances
         WHERE source_store_id=? AND package_id=? AND prior_acceptance_id IS NULL",
    )
    .bind(store_id)
    .bind(package_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)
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
    let row = sqlx::query(
        "SELECT s.id AS store_id,a.world_id,a.place_id,a.resident_id,
                json_extract(w.data,'$.name') AS world_name,
                json_extract(p.data,'$.name') AS place_name,
                (EXISTS(SELECT 1 FROM resident_deletions d WHERE d.agent_id=a.resident_id)
                    OR NOT EXISTS(SELECT 1 FROM agents r WHERE r.id=a.resident_id)) AS deleted
         FROM resident_transfer_acceptances a CROSS JOIN resource_store_identity s
         LEFT JOIN worlds w ON w.id=a.world_id
         LEFT JOIN places p ON p.id=a.place_id AND p.world_id=a.world_id
         WHERE a.id=? AND s.singleton=1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(AcceptanceReceipt {
        acceptance_id: Uuid::parse_str(id).map_err(|_| Error::Storage)?,
        store_id: Uuid::parse_str(row.try_get("store_id").map_err(storage)?)
            .map_err(|_| Error::Storage)?,
        world_id: row.try_get("world_id").map_err(storage)?,
        place_id: row.try_get("place_id").map_err(storage)?,
        resident_id: row.try_get("resident_id").map_err(storage)?,
        world_name: row.try_get("world_name").map_err(storage)?,
        place_name: row.try_get("place_name").map_err(storage)?,
        deleted: row.try_get("deleted").map_err(storage)?,
    })
}
