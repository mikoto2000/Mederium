//! Explicit removal of one resident. Historical accounting and publication stay in place.
use super::*;
use crate::resource_driver::OperationContext;
use mederium_domain::configuration::AgentId;
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResidentDeletionTarget {
    id: String,
    revision: i64,
    world_id: Option<String>,
    place_id: Option<String>,
    present: bool,
    membership_revision: Option<i64>,
}

impl Generation2Store {
    pub(crate) async fn delete_resident(
        &self,
        operation: Uuid,
        target: &ResidentDeletionTarget,
        context: &OperationContext,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        AgentId::parse(&target.id)?;
        if operation.is_nil() || target.revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let kind = "DeleteResident";
        let operation = operation.to_string();
        let request = resident_membership::fingerprint(&(target, context))?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        // A committed response may have been lost before a generation change or restart.
        if resident_membership::replayed(&mut tx, &operation, kind, &request).await? {
            return Ok(());
        }
        resident_membership::require_quiet(&mut tx).await?;
        check_target_in(&mut tx, target).await?;
        resident_capture::check_resident_scope_quiescent(
            &mut tx,
            target.world_id.as_deref(),
            &target.id,
        )
        .await?;
        if let Some(world) = &target.world_id {
            world_deletion::check_removal_in(&mut tx, world).await?;
        }
        authorize()?;
        resident_membership::record(&mut tx, &operation, kind, &request, &target.id).await?;
        sqlx::query("INSERT INTO resident_deletions VALUES(?,?,?)")
            .bind(&target.id)
            .bind(operation)
            .bind(target.revision)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}

async fn check_target_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &ResidentDeletionTarget,
) -> Result<(), Error> {
    let matched: Option<bool> = sqlx::query_scalar(
        "SELECT coalesce(m.present,0) FROM agents a
         LEFT JOIN resident_placements p ON p.agent_id=a.id
         LEFT JOIN memberships m ON m.agent_id=a.id
         WHERE a.id=? AND a.revision=? AND a.world_id IS ? AND p.place_id IS ?
           AND coalesce(m.present,0)=? AND m.revision IS ?
           AND NOT EXISTS(SELECT 1 FROM resident_retirements WHERE agent_id=a.id)
           AND NOT EXISTS(SELECT 1 FROM resident_deletions WHERE agent_id=a.id)",
    )
    .bind(&target.id)
    .bind(target.revision)
    .bind(&target.world_id)
    .bind(&target.place_id)
    .bind(target.present)
    .bind(target.membership_revision)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    match matched {
        None => return Err(Error::Conflict),
        Some(true) => return Err(Error::GateClosed),
        Some(false) => {}
    }
    let blocked: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM place_checkpoints c
              WHERE (c.lifecycle NOT IN ('Stopped','Paused') OR c.run_intent<>0))
          OR EXISTS(SELECT 1 FROM stamina_attempts a WHERE a.agent_id=?1 AND NOT EXISTS(
              SELECT 1 FROM stamina_completions c WHERE c.execution_id=a.execution_id))
          OR EXISTS(SELECT 1 FROM care_targets t WHERE t.agent_id=?1 AND NOT EXISTS(
              SELECT 1 FROM care_completions c WHERE c.command_id=t.command_id))
          OR EXISTS(SELECT 1 FROM resource_memory_recovery_runs r
              JOIN resource_memory_recovery_reviews v ON v.id=r.review_id
              JOIN memory_jobs j ON j.id=v.job_id
              WHERE j.agent_id=?1 AND r.state='Active')
          OR EXISTS(SELECT 1 FROM experienced_turns x
              JOIN observation_turn_origins o ON o.turn_id=x.turn_id
              JOIN memory_h1_reset_required h ON h.world_id=o.world_id
              WHERE x.agent_id=?1)",
    )
    .bind(&target.id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if blocked {
        return Err(Error::GateClosed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        resource_driver::{ResourceControl, ResourceDriver},
        runtime::{SystemClock, SystemRandom},
    };
    use serde_json::json;
    use std::sync::Arc;

    #[tokio::test]
    async fn clear_confirmation_and_operation_scope_are_required_and_receipt_reopens() {
        let root = tempfile::tempdir().unwrap();
        let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
        let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
            .await
            .unwrap();
        driver.control(ResourceControl::Stop, false).await.unwrap();
        store
            .register_samples(catalog::sample_draft())
            .await
            .unwrap();
        let snapshot = store.catalog().await.unwrap();
        let agent = &snapshot.agents[0];
        let mut target = ResidentDeletionTarget {
            id: agent.id.clone(),
            revision: agent.revision,
            world_id: Some(agent.world_id.clone()),
            place_id: snapshot.place.as_ref().map(|place| place.id.clone()),
            present: false,
            membership_revision: Some(1),
        };
        let pool = &store.resources().pool;
        let operation = Uuid::new_v4();
        let old_context = driver.operation_context();
        driver.control(ResourceControl::Stop, false).await.unwrap();
        let context = driver.operation_context();
        assert_eq!(
            driver
                .delete_resident_scoped(operation, &target, &old_context)
                .await,
            Err(Error::GateClosed)
        );

        sqlx::query("UPDATE memberships SET present=1,revision=2 WHERE agent_id=?")
            .bind(&target.id)
            .execute(pool)
            .await
            .unwrap();
        target.present = true;
        target.membership_revision = Some(2);
        assert_eq!(
            driver
                .delete_resident_scoped(operation, &target, &context)
                .await,
            Err(Error::GateClosed)
        );
        sqlx::query("UPDATE memberships SET present=0,revision=3 WHERE agent_id=?")
            .bind(&target.id)
            .execute(pool)
            .await
            .unwrap();
        target.present = false;
        assert_eq!(
            driver
                .delete_resident_scoped(operation, &target, &context)
                .await,
            Err(Error::Conflict)
        );
        target.membership_revision = Some(3);
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused'")
            .execute(pool)
            .await
            .unwrap();
        assert_eq!(
            driver
                .delete_resident_scoped(operation, &target, &context)
                .await,
            Err(Error::GateClosed)
        );
        sqlx::query("UPDATE checkpoint SET lifecycle='Stopped'")
            .execute(pool)
            .await
            .unwrap();

        let (first, second) = tokio::join!(
            driver.delete_resident_scoped(operation, &target, &context),
            driver.delete_resident_scoped(operation, &target, &context)
        );
        assert!(first.is_ok() || second.is_ok());
        for result in [first, second] {
            assert!(matches!(result, Ok(()) | Err(Error::Conflict)));
        }
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM resident_deletions WHERE operation_id=?")
                .bind(operation.to_string())
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            serde_json::to_value(driver.operation_context()).unwrap()["sessionId"],
            serde_json::to_value(&context).unwrap()["sessionId"]
        );
        assert!(driver.operation_context() != context);
        let current = store.catalog().await.unwrap();
        assert_eq!(current.agents.len(), snapshot.agents.len() - 1);
        assert_eq!(current.place.unwrap().id, target.place_id.clone().unwrap());
        assert_eq!(
            store
                .accept_resource_change(
                    &Uuid::new_v4().to_string(),
                    crate::resource_management::ResourceChange::Agent(agent.clone()),
                    target.revision,
                    target.revision,
                )
                .await,
            Err(Error::Conflict)
        );
        drop(driver);
        Arc::try_unwrap(store).ok().unwrap().close().await;

        let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
        let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
            .await
            .unwrap();
        driver
            .delete_resident_scoped(operation, &target, &context)
            .await
            .unwrap();
        assert_eq!(
            driver
                .delete_resident_scoped(operation, &target, &driver.operation_context())
                .await,
            Err(Error::Conflict),
        );
        let value = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
        assert!(!value["managedResidents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|resident| resident["definition"]["id"] == target.id));
        assert_eq!(value["catalog"]["place"]["id"], json!(target.place_id));
        assert_eq!(store.lifecycle().await.unwrap(), "Stopped");
    }

    #[tokio::test]
    async fn unaffiliated_resident_cannot_delete_with_unresolved_usage_from_an_old_world() {
        let store = Generation2Store::memory().await.unwrap();
        store
            .register_samples(catalog::sample_draft())
            .await
            .unwrap();
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap();
        let agent = &catalog.agents[0];
        let other = &catalog.agents[1];
        let pool = &store.resources().pool;
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Stopped'")
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO world_token_settings(
                world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period)
             VALUES(?,1,'Uncapped',NULL,'Manual','UTC',0,0,'past')")
            .bind(&world.id).execute(&mut *tx).await.unwrap();
        sqlx::query(
            "INSERT INTO world_token_periods VALUES('past',?,0,NULL,'Manual','UTC',NULL,0,0,1)",
        )
        .bind(&world.id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,
                purpose,configuration_revision,identity,created_ms)
             VALUES('past-execution','past-cohort',?,'past','World',?,'Stamina',1,'{}',0)",
        )
        .bind(&world.id)
        .bind(&agent.id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::raw_sql(
            "INSERT INTO resource_send_intents VALUES('past-execution',0);
             INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES('past-execution',0);
             INSERT INTO resource_communication_facts VALUES('past-execution','Interrupted');
             INSERT INTO resource_result_facts VALUES('past-execution','Missing');
             INSERT INTO resource_usage_facts VALUES('past-execution','Unknown',NULL,'{}');",
        ).execute(&mut *tx).await.unwrap();
        sqlx::query(
            "INSERT INTO simulation_turns VALUES(
                'old-turn',1,json_object('worldId',?,'placeId',?),'[]','silent',NULL)",
        )
        .bind(&world.id)
        .bind(&catalog.place.unwrap().id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("INSERT INTO experienced_turns VALUES(?,'old-turn')")
            .bind(&other.id)
            .execute(&mut *tx)
            .await
            .unwrap();
        // Seed the previous membership using the same location write as the product.
        for resident in [agent, other] {
            resident_membership::depart_in(&mut tx, &resident.id, None)
                .await
                .unwrap();
            resident_membership::set_location_in(
                &mut tx,
                &resident.id,
                resident.revision,
                None,
                None,
            )
            .await
            .unwrap();
        }
        tx.commit().await.unwrap();
        let context = serde_json::from_value(json!({"sessionId":"fixture","epoch":"0"})).unwrap();
        let target = ResidentDeletionTarget {
            id: agent.id.clone(),
            revision: agent.revision + 1,
            world_id: None,
            place_id: None,
            present: false,
            membership_revision: Some(2),
        };
        assert_eq!(
            store
                .delete_resident(Uuid::new_v4(), &target, &context, || panic!("must refuse"))
                .await,
            Err(Error::GateClosed),
        );
        let other_target = ResidentDeletionTarget {
            id: other.id.clone(),
            revision: other.revision + 1,
            ..target
        };
        store
            .delete_resident(Uuid::new_v4(), &other_target, &context, || Ok(()))
            .await
            .unwrap();
        let status: String = sqlx::query_scalar(
            "SELECT status FROM resource_usage_facts WHERE execution_id='past-execution'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(status, "Unknown");
    }
}
