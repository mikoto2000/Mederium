use super::*;
use crate::resident_transfer::{
    DestinationGuard, LocalTransferKind, LocalTransferReceipt, PackageCopy, RememberedPackage,
    SourceGuard,
};
use serde_json::json;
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
            let retired = kind == Move && resident_id != source.resident_id;
            return Ok(receipt(operation_id, resident_id, destination, retired));
        }
        let used: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_commands WHERE id=?1)
                OR EXISTS(SELECT 1 FROM pending_commands WHERE id=?1)
                OR EXISTS(SELECT 1 FROM management_receipts WHERE id=?1)",
        )
        .bind(&command)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if used {
            return Err(Error::Conflict);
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

        let (resident_id, acceptance_id) = if kind != Copy {
            super::resident_capture::check_source_quiescent(&mut tx, source).await?;
            let departure = present.then_some((
                source.scope.place_id.as_str(),
                name.as_str(),
                command.as_str(),
                fingerprint.as_str(),
            ));
            super::resident_membership::depart_in(&mut tx, &source.resident_id, departure).await?;
            super::resident_membership::set_location_in(
                &mut tx,
                &source.resident_id,
                source.resident_revision,
                Some(&destination.world_id),
                (kind == Relocate).then_some(destination.place_id.as_str()),
            )
            .await?;
            (source.resident_id.clone(), None)
        } else {
            let captured =
                super::resident_capture::capture_for_portability_in(&mut tx, source).await?;
            let acceptance_id = Uuid::new_v4();
            let accepted = if captured.requires_v3()? {
                let package = crate::resident_transfer::initial_memory::Package::from_capture(
                    operation_id,
                    captured,
                )?;
                super::resident_transfer::accept_with_initial_in(
                    &mut tx,
                    acceptance_id,
                    &package,
                    (destination, false),
                    PackageCopy::Existing,
                    || Ok(()),
                )
                .await?
            } else {
                let package = RememberedPackage {
                    origin: captured.base.origin,
                    resident: captured.base.resident,
                    fingerprint: captured.base.state_stamp,
                    package_id: operation_id,
                };
                super::resident_transfer::accept_remembered_in(
                    &mut tx,
                    acceptance_id,
                    &package,
                    (destination, false),
                    PackageCopy::Existing,
                    || Ok(()),
                )
                .await?
            };
            if accepted.acceptance_id != acceptance_id {
                return Err(Error::Conflict);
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
        tx.commit().await.map_err(storage)?;
        Ok(receipt(operation_id, resident_id, destination, false))
    }
}

fn receipt(
    operation_id: Uuid,
    resident_id: String,
    destination: &DestinationGuard,
    source_retired: bool,
) -> LocalTransferReceipt {
    LocalTransferReceipt {
        operation_id,
        world_id: destination.world_id.clone(),
        place_id: destination.place_id.clone(),
        resident_id,
        source_retired,
    }
}
