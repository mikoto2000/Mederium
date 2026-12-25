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

        let unresolved_history: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM simulation_turns t
             WHERE NOT EXISTS(SELECT 1 FROM observation_turn_origins o WHERE o.turn_id=t.id))",
        )
        .fetch_one(&mut *tx)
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
              OR EXISTS(SELECT 1 FROM memory_jobs j JOIN agents a ON a.id=j.agent_id
                  WHERE a.world_id=?1 AND j.status NOT IN ('Committed','Superseded'))
              OR EXISTS(SELECT 1 FROM resource_memory_recovery_runs r
                  JOIN resource_memory_recovery_reviews v ON v.id=r.review_id
                  WHERE v.world_id=?1 AND r.state='Active')
              OR EXISTS(SELECT 1 FROM care_queue q WHERE q.world_id=?1 AND NOT EXISTS(
                  SELECT 1 FROM care_completions c WHERE c.command_id=q.command_id))",
        )
        .bind(id)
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
              OR EXISTS(SELECT 1 FROM companion_executions WHERE world_id=?1
                  AND (settlement='Held' OR (overrun=1 AND overrun_cleared=0)))
              OR EXISTS(SELECT 1 FROM world_token_periods WHERE world_id=?1 AND held<>0)
              OR EXISTS(SELECT 1 FROM resident_energy e JOIN resource_residents r ON r.agent_id=e.agent_id WHERE r.world_id=?1 AND e.held<>0)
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
