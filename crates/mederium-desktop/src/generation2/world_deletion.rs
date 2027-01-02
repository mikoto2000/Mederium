//! World contents and historical usage have different lifetimes.
#[cfg(test)]
use super::garden_management::GardenTarget;
use super::garden_management::{garden_records_in, GardenDeletionGuard};
use super::*;

impl Generation2Store {
    pub(crate) async fn delete_garden_target(
        &self,
        guard: &GardenDeletionGuard,
        invalidate: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<bool, Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let target = guard.target();
        let records = garden_records_in(&mut tx, &target, false)
            .await?
            .ok_or(Error::Conflict)?;
        if records.deletion != *guard {
            return Err(Error::Conflict);
        }
        let id = &target.world_id;
        check_removal_in(&mut tx, id).await?;
        if let Some(place) = &guard.place {
            super::resident_transfer::check_scope(
                &mut tx,
                &crate::resident_transfer::DestinationGuard {
                    world_id: id.clone(),
                    world_revision: guard.world.versions.applied_revision,
                    place_id: place.id.clone(),
                    place_revision: place.versions.applied_revision,
                },
                false,
            )
            .await?;
        } else {
            let unsafe_place: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM places p LEFT JOIN place_checkpoints c ON c.place_id=p.id
                    WHERE p.world_id=? AND (c.place_id IS NULL OR c.run_intent<>0
                           OR c.lifecycle NOT IN ('Stopped','Paused')))",
            )
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            if unsafe_place {
                return Err(Error::WorldDeletionPending);
            }
        }
        let selected: bool = sqlx::query_scalar(
            "SELECT CASE WHEN ?2 IS NULL THEN w.singleton IS 1
                 ELSE EXISTS(SELECT 1 FROM selected_observation_place WHERE id=?2 AND world_id=?1)
                 END FROM worlds w WHERE w.id=?1",
        )
        .bind(id)
        .bind(&target.place_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        invalidate()?;
        if let Some(place) = &target.place_id {
            delete_place_in(&mut tx, id, place).await?;
        } else {
            delete_world_in(&mut tx, id).await?;
        }
        if selected {
            sqlx::query("UPDATE checkpoint SET opened_once=0 WHERE singleton=1")
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(selected)
    }

    #[cfg(test)]
    pub(crate) async fn delete_world(
        &self,
        id: &str,
        revision: i64,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        let target = GardenTarget {
            world_id: id.into(),
            place_id: None,
        };
        let detail = self.garden_detail(&target).await?.ok_or(Error::Conflict)?;
        if detail.world.revision != revision {
            return Err(Error::Conflict);
        }
        self.delete_garden_target(&detail.deletion, authorize)
            .await
            .map(|_| ())
    }

    #[cfg(test)]
    pub(crate) async fn delete_place(
        &self,
        destination: &crate::resident_transfer::DestinationGuard,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        let target = GardenTarget {
            world_id: destination.world_id.clone(),
            place_id: Some(destination.place_id.clone()),
        };
        let detail = self.garden_detail(&target).await?.ok_or(Error::Conflict)?;
        if detail.world.revision != destination.world_revision
            || detail.place.as_ref().map(|place| place.revision) != Some(destination.place_revision)
        {
            return Err(Error::Conflict);
        }
        self.delete_garden_target(&detail.deletion, authorize)
            .await
            .map(|_| ())
    }
}

async fn delete_world_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: &str,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO world_purge_guard VALUES(1,?)")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    let residents: Vec<(String, i64)> = sqlx::query_as(
        "SELECT id,revision FROM agents a WHERE world_id=?
         AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=a.id)",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    for (resident, revision) in residents {
        super::resident_membership::depart_in(tx, &resident, None).await?;
        super::resident_membership::set_location_in(tx, &resident, revision, None, None).await?;
    }
    let places: Vec<String> = sqlx::query_scalar("SELECT id FROM places WHERE world_id=?")
        .bind(id)
        .fetch_all(&mut **tx)
        .await
        .map_err(storage)?;
    for place in places {
        remove_place_in(tx, &place).await?;
    }
    remove_managed_definition_in(tx, &format!("world:{id}")).await?;
    for statement in [
        "DELETE FROM publication_pending WHERE command_id IN (
            SELECT command_id FROM management_receipt_scopes WHERE world_id=?)",
        "DELETE FROM companion_history WHERE world_id=?",
        "UPDATE worlds SET singleton=NULL,data=json_object('id',id,'revision',revision) WHERE id=?",
        "DELETE FROM world_purge_guard WHERE world_id=?",
    ] {
        sqlx::query(statement)
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    Ok(())
}

async fn delete_place_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    world: &str,
    place: &str,
) -> Result<(), Error> {
    let residents: Vec<(String, i64)> = sqlx::query_as(
            "SELECT a.id,a.revision FROM agents a JOIN resident_placements r ON r.agent_id=a.id
             WHERE r.place_id=? AND NOT EXISTS(SELECT 1 FROM resident_retirements t WHERE t.agent_id=a.id)",
        ).bind(place).fetch_all(&mut **tx).await.map_err(storage)?;
    for (id, revision) in residents {
        super::resident_membership::depart_in(tx, &id, None).await?;
        super::resident_membership::set_location_in(tx, &id, revision, Some(world), None).await?;
    }
    remove_place_in(tx, place).await
}

async fn remove_place_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: &str,
) -> Result<(), Error> {
    remove_managed_definition_in(tx, &format!("place:{id}")).await?;
    for statement in [
        "INSERT INTO retired_world_entities VALUES('Place',?)",
        "DELETE FROM publication_pending WHERE sequence IN (SELECT sequence FROM publication_places WHERE place_id=?)",
        "DELETE FROM observation_turn_positions WHERE place_id=?",
        "DELETE FROM places WHERE id=?",
    ] {
        sqlx::query(statement).bind(id).execute(&mut **tx).await.map_err(storage)?;
    }
    Ok(())
}

async fn remove_managed_definition_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    target: &str,
) -> Result<(), Error> {
    sqlx::query("DELETE FROM pending_commands WHERE target=?")
        .bind(target)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("DELETE FROM management_targets WHERE target=?")
        .bind(target)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

pub(super) async fn check_removal_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: &str,
) -> Result<(), Error> {
    let stopped: bool = sqlx::query_scalar(
        "SELECT lifecycle='Stopped' AND run_intent=0 FROM checkpoint WHERE singleton=1",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !stopped {
        return Err(Error::GateClosed);
    }

    let unresolved_history: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM simulation_turns t
             WHERE NOT EXISTS(SELECT 1 FROM observation_turn_origins o WHERE o.turn_id=t.id))",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if unresolved_history {
        return Err(Error::InvariantViolation);
    }

    let unfinished: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM simulation_turns t JOIN observation_turn_origins o ON o.turn_id=t.id
                  WHERE o.world_id=?1 AND t.outcome IS NULL)
              OR EXISTS(SELECT 1 FROM pending_commands p LEFT JOIN management_target_scopes s ON s.target=p.target
                  WHERE p.status='Accepted' AND (s.world_id=?1 OR s.world_id IS NULL))
              OR EXISTS(SELECT 1 FROM resource_residents WHERE world_id=?1 AND state='Evaluating')
              OR EXISTS(SELECT 1 FROM memory_h1_reset_required WHERE world_id=?1)
              OR EXISTS(SELECT 1 FROM memory_jobs j JOIN agents a ON a.id=j.agent_id
                  WHERE a.world_id=?1 AND j.status NOT IN ('Committed','Superseded'))
              OR EXISTS(SELECT 1 FROM resource_memory_recovery_runs r
                  JOIN resource_memory_recovery_reviews v ON v.id=r.review_id
                  WHERE v.world_id=?1 AND r.state='Active')
              OR EXISTS(SELECT 1 FROM care_queue q WHERE q.world_id=?1 AND NOT EXISTS(
                  SELECT 1 FROM care_completions c WHERE c.command_id=q.command_id))",
        )
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    if unfinished {
        return Err(Error::WorldDeletionPending);
    }

    let uncertain_metadata: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM resource_metadata_context m
                 JOIN resource_metadata_claims d ON d.count_id=m.count_id
                 LEFT JOIN resource_metadata_completions c ON c.count_id=d.count_id
                 LEFT JOIN resource_metadata_headers h ON h.count_id=d.count_id
                 WHERE m.world_id=?1 AND (c.status IS NULL OR
                       (c.status<>'NotDispatched' AND h.count_id IS NULL)))
              OR EXISTS(SELECT 1 FROM resource_model_list_claims m
                 LEFT JOIN resource_model_list_outcomes o ON o.request_id=m.id
                 WHERE m.world_id=?1 AND (o.status IS NULL OR o.status='Unknown'))",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if uncertain_metadata {
        return Err(Error::WorldDeletionMetadataUnknown);
    }

    let unsettled: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_executions e
                 LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
                 LEFT JOIN resource_header_facts h ON h.execution_id=e.id
                 LEFT JOIN resource_communication_facts c ON c.execution_id=e.id
                 WHERE e.world_id=?1
                   AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
                   AND (u.total IS NULL
                     OR (h.execution_id IS NULL AND c.status IS NOT 'Response')
                     OR EXISTS(SELECT 1 FROM resource_required_accounts a
                        WHERE a.execution_id=e.id AND NOT EXISTS(
                            SELECT 1 FROM resource_account_versions v
                            WHERE v.execution_id=e.id AND v.account=a.account
                              AND v.usage_revision=u.revision))))
              OR EXISTS(SELECT 1 FROM companion_executions WHERE world_id=?1
                  AND (settlement='Held' OR (overrun=1 AND overrun_cleared=0)))
              OR EXISTS(SELECT 1 FROM world_token_periods WHERE world_id=?1 AND held<>0)
              OR EXISTS(SELECT 1 FROM resident_energy e JOIN resource_residents r ON r.agent_id=e.agent_id WHERE r.world_id=?1 AND e.held<>0)
              OR EXISTS(SELECT 1 FROM resource_clock WHERE singleton=1 AND review IS NOT NULL)",
        )
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    if unsettled {
        return Err(Error::AccountingReviewRequired);
    }

    Ok(())
}
