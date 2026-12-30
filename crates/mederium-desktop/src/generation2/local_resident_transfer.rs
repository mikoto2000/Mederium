use super::*;
use crate::resident_transfer::{
    DestinationGuard, LocalTransferKind, LocalTransferReceipt, PackageCopy, RememberedPackage,
    SourceGuard,
};
use serde_json::json;
use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

impl Generation2Store {
    pub(crate) async fn transfer_local_resident(
        &self,
        operation_id: Uuid,
        source: &SourceGuard,
        destination: &DestinationGuard,
        kind: LocalTransferKind,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<LocalTransferReceipt, Error> {
        self.transfer_local_resident_in_scope(
            operation_id,
            source,
            destination,
            kind,
            authorize,
            #[cfg(test)]
            false,
        )
        .await
    }

    #[cfg(test)]
    pub(crate) async fn transfer_local_resident_with_initial(
        &self,
        operation_id: Uuid,
        source: &SourceGuard,
        destination: &DestinationGuard,
        kind: LocalTransferKind,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<LocalTransferReceipt, Error> {
        if kind == LocalTransferKind::Relocate {
            return Err(Error::InvalidInput);
        }
        self.transfer_local_resident_in_scope(
            operation_id,
            source,
            destination,
            kind,
            authorize,
            true,
        )
        .await
    }

    async fn transfer_local_resident_in_scope(
        &self,
        operation_id: Uuid,
        source: &SourceGuard,
        destination: &DestinationGuard,
        kind: LocalTransferKind,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
        #[cfg(test)] include_initial: bool,
    ) -> Result<LocalTransferReceipt, Error> {
        use LocalTransferKind::{Copy, Move, Relocate};
        mederium_domain::configuration::AgentId::parse(&source.resident_id)?;
        let same_world = source.scope.world_id == destination.world_id;
        if operation_id.is_nil()
            || (kind == Relocate && (!same_world || source.scope.place_id == destination.place_id))
            || (kind == Move && same_world)
        {
            return Err(Error::InvalidInput);
        }
        let fingerprint = super::scene::hash(&json!([
            &source.scope.world_id,
            source.scope.world_revision,
            &source.scope.place_id,
            source.scope.place_revision,
            &source.resident_id,
            source.resident_revision,
            &destination.world_id,
            destination.world_revision,
            &destination.place_id,
            destination.place_revision,
            kind,
        ]))?;
        #[cfg(test)]
        let fingerprint = if include_initial {
            super::scene::hash(&json!([fingerprint, "initial-memory"]))?
        } else {
            fingerprint
        };
        let command = operation_id.to_string();
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some((previous, resident_id)) = sqlx::query_as::<_, (String, String)>(
            "SELECT fingerprint,resident_id FROM local_resident_transfers WHERE id=?",
        )
        .bind(&command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        {
            if previous != fingerprint {
                return Err(Error::Conflict);
            }
            return Ok(receipt(operation_id, resident_id, destination, kind));
        }
        super::resident_transfer::check_destination(&mut tx, &source.scope).await?;
        super::resident_transfer::check_scope(&mut tx, destination, false).await?;
        let (name, present): (String, bool) = sqlx::query_as(
            "SELECT a.data->>'name',m.present FROM agents a JOIN memberships m ON m.agent_id=a.id
             JOIN resident_placements p ON p.agent_id=a.id
             WHERE a.id=? AND a.revision=? AND a.world_id=? AND p.place_id=?
               AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id)",
        )
        .bind(&source.resident_id)
        .bind(source.resident_revision)
        .bind(&source.scope.world_id)
        .bind(&source.scope.place_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(Error::Conflict)?;
        authorize()?;

        let (resident_id, acceptance_id) = if kind == Relocate {
            super::resident_capture::check_source_quiescent(&mut tx, source).await?;
            depart(&mut tx, source, &command, &fingerprint, &name, present).await?;
            sqlx::query("UPDATE resident_placements SET place_id=? WHERE agent_id=?")
                .bind(&destination.place_id)
                .bind(&source.resident_id)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            (source.resident_id.clone(), None)
        } else {
            #[cfg(test)]
            let copied_with_initial = if include_initial {
                let captured =
                    super::resident_capture::capture_with_initial_in(&mut tx, source).await?;
                let package = crate::resident_transfer::initial_memory::Package::from_capture(
                    operation_id,
                    captured,
                )?;
                let acceptance_id = Uuid::new_v4();
                let accepted = super::resident_transfer::accept_with_initial_in(
                    &mut tx,
                    acceptance_id,
                    &package,
                    (destination, false),
                    PackageCopy::Existing,
                    || Ok(()),
                )
                .await?;
                Some((acceptance_id, accepted))
            } else {
                None
            };
            #[cfg(test)]
            let (acceptance_id, accepted) = if let Some(accepted) = copied_with_initial {
                accepted
            } else {
                copy_legacy_in(&mut tx, operation_id, source, destination).await?
            };
            #[cfg(not(test))]
            let (acceptance_id, accepted) =
                copy_legacy_in(&mut tx, operation_id, source, destination).await?;
            if accepted.acceptance_id != acceptance_id {
                return Err(Error::Conflict);
            }
            if kind == Move {
                depart(&mut tx, source, &command, &fingerprint, &name, present).await?;
            }
            (accepted.resident_id, Some(acceptance_id.to_string()))
        };

        sqlx::query(
            "INSERT INTO local_resident_transfers(id,fingerprint,source_resident_id,world_id,place_id,resident_id,kind,acceptance_id)
             VALUES(?,?,?,?,?,?,?,?)",
        )
        .bind(&command).bind(&fingerprint).bind(&source.resident_id)
        .bind(&destination.world_id).bind(&destination.place_id).bind(&resident_id)
        .bind(match kind { Relocate => "Relocate", Copy => "Copy", Move => "Move" })
        .bind(acceptance_id)
        .execute(&mut *tx).await.map_err(storage)?;
        if kind == Move {
            sqlx::query("INSERT INTO resident_retirements(agent_id,transfer_id) VALUES(?,?)")
                .bind(&source.resident_id)
                .bind(&command)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(receipt(operation_id, resident_id, destination, kind))
    }
}

async fn copy_legacy_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation_id: Uuid,
    source: &SourceGuard,
    destination: &DestinationGuard,
) -> Result<(Uuid, crate::resident_transfer::AcceptanceReceipt), Error> {
    let captured = super::resident_capture::capture_remembered_in(tx, source).await?;
    let package = RememberedPackage {
        origin: captured.origin,
        resident: captured.resident,
        fingerprint: captured.state_stamp,
        package_id: operation_id,
    };
    let acceptance = Uuid::new_v4();
    let accepted = super::resident_transfer::accept_remembered_in(
        tx,
        acceptance,
        &package,
        (destination, false),
        PackageCopy::Existing,
        || Ok(()),
    )
    .await?;
    Ok((acceptance, accepted))
}

async fn depart(
    tx: &mut Transaction<'_, Sqlite>,
    source: &SourceGuard,
    command: &str,
    fingerprint: &str,
    name: &str,
    present: bool,
) -> Result<(), Error> {
    let resident = &source.resident_id;
    sqlx::query("DELETE FROM current_activity_kinds WHERE agent_id=?")
        .bind(resident)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("DELETE FROM current_activities WHERE agent_id=?")
        .bind(resident)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    let target = format!("membership:{resident}");
    let revision: i64 = sqlx::query_scalar(
        "UPDATE memberships SET present=0,
           revision=1+max(revision,coalesce((SELECT accepted_revision FROM management_targets WHERE target=?),0))
         WHERE agent_id=? RETURNING revision",
    ).bind(&target).bind(resident).fetch_one(&mut **tx).await.map_err(storage)?;
    let payload = serde_json::to_string(&crate::resource_management::ResourceChange::Member {
        agent_id: resident.clone(),
        present: false,
        revision,
    })
    .map_err(|_| Error::Storage)?;
    sqlx::query(
        "UPDATE management_targets SET accepted_revision=?1,applied_revision=?1,applied_payload=?2,preview=?2
         WHERE target=?3",
    ).bind(revision).bind(payload).bind(&target).execute(&mut **tx).await.map_err(storage)?;
    if present {
        crate::scene_storage::save_receipt(tx, command, fingerprint).await?;
        sqlx::query("INSERT INTO publication_pending(command_id,kind,text,subject_agent_id) VALUES(?,'AgentLeft',?,?)")
            .bind(command).bind(name).bind(resident).execute(&mut **tx).await.map_err(storage)?;
    }
    Ok(())
}

fn receipt(
    operation_id: Uuid,
    resident_id: String,
    destination: &DestinationGuard,
    kind: LocalTransferKind,
) -> LocalTransferReceipt {
    LocalTransferReceipt {
        operation_id,
        world_id: destination.world_id.clone(),
        place_id: destination.place_id.clone(),
        resident_id,
        source_retired: kind == LocalTransferKind::Move,
    }
}
