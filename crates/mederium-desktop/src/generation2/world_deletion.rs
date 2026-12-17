//! World contents and historical usage have different lifetimes.
use super::*;

impl Generation2Store {
    pub(crate) async fn delete_world(
        &self,
        id: &str,
        revision: i64,
        invalidate: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let actual: Option<i64> =
            sqlx::query_scalar("SELECT revision FROM worlds WHERE singleton=1 AND id=?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if actual != Some(revision) {
            return Err(Error::Conflict);
        }

        let stopped: bool = sqlx::query_scalar(
            "SELECT lifecycle='Stopped' AND run_intent=0 FROM checkpoint WHERE singleton=1",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if !stopped {
            return Err(Error::GateClosed);
        }

        let other_world_state: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM agents WHERE world_id<>?1)
              OR EXISTS(SELECT 1 FROM places WHERE world_id<>?1)
              OR EXISTS(SELECT 1 FROM resource_residents WHERE world_id<>?1)
              OR EXISTS(SELECT 1 FROM resource_memory_recovery_reviews WHERE world_id<>?1)
              OR EXISTS(SELECT 1 FROM resource_memory_waves WHERE world_id<>?1)
              OR EXISTS(SELECT 1 FROM care_queue WHERE world_id<>?1)
              OR EXISTS(SELECT 1 FROM turn_no_inference_witness WHERE world_id<>?1)
              OR EXISTS(SELECT 1 FROM memory_h1_reset_required WHERE world_id<>?1)
              OR EXISTS(SELECT 1 FROM world_vigor WHERE world_id<>?1)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if other_world_state {
            return Err(Error::InvariantViolation);
        }

        let unfinished: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)
              OR EXISTS(SELECT 1 FROM pending_commands WHERE status='Accepted')
              OR EXISTS(SELECT 1 FROM memory_jobs WHERE status NOT IN ('Committed','Superseded'))
              OR EXISTS(SELECT 1 FROM resource_memory_recovery_runs WHERE state='Active')
              OR EXISTS(SELECT 1 FROM care_queue q WHERE NOT EXISTS(
                  SELECT 1 FROM care_completions c WHERE c.command_id=q.command_id))",
        )
        .fetch_one(&mut *tx)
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
        .fetch_one(&mut *tx)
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
              OR EXISTS(SELECT 1 FROM world_token_periods WHERE world_id=?1 AND held<>0)
              OR EXISTS(SELECT 1 FROM resident_energy WHERE held<>0)
              OR EXISTS(SELECT 1 FROM resource_clock WHERE singleton=1 AND review IS NOT NULL)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if unsettled {
            return Err(Error::AccountingReviewRequired);
        }

        invalidate()?;
        sqlx::query("INSERT INTO world_purge_guard VALUES(1,?)")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::raw_sql(include_str!("../../schema/purge_world.sql"))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}
