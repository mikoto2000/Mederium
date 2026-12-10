//! Startup runs only under the product's exclusive OS lock, after any previous
//! actor has exited. It never dispatches, regenerates, clears Unknown or grants
//! autonomous recovery. Fact/account receipts remain independently durable.
use super::*;
use sqlx::Row;
impl Generation2Store {
    pub(super) async fn recover_runtime(&self) -> Result<(), Error> {
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        sqlx::query("UPDATE simulation_turns SET outcome='interrupted',terminal_result=json_object('outcome','interrupted','reason','restart') WHERE outcome IS NULL").execute(&mut *tx).await.map_err(storage)?;
        let changed = sqlx::query(
            "UPDATE checkpoint SET lifecycle='Paused',run_intent=0,opened_once=1 WHERE singleton=1",
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?
        .rows_affected();
        if changed != 1 {
            return Err(Error::InvariantViolation);
        }
        // Previous metadata attempts are never resent. A claimed count with
        // no final body remains a failed, quantity-unknown HTTP attempt; retain
        // its original intent/claim/headers and leave unclaimed intents alone.
        sqlx::query("INSERT INTO resource_metadata_completions(count_id,status,input_tokens) SELECT c.count_id,'Failed',NULL FROM resource_metadata_claims c WHERE NOT EXISTS(SELECT 1 FROM resource_metadata_completions f WHERE f.count_id=c.count_id)").execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        let executions=sqlx::query("SELECT e.id,EXISTS(SELECT 1 FROM stamina_attempts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM stamina_completions c WHERE c.execution_id=a.execution_id)) AS stamina_pending FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id WHERE (NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) AND (u.execution_id IS NULL OR u.total IS NULL OR EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions r WHERE r.execution_id=a.execution_id AND r.account=a.account AND r.usage_revision=u.revision)))) OR EXISTS(SELECT 1 FROM stamina_attempts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM stamina_completions c WHERE c.execution_id=a.execution_id)) ORDER BY e.created_ms,e.id").fetch_all(&self.resources.pool).await.map_err(storage)?;
        for row in executions {
            let id: String = row.get("id");
            let recovery = self.resources.recover_abandoned_execution(&id).await;
            // A saved valid stamina body can be fixed once even if its metering
            // or an account write failed. Both independent steps get an attempt.
            let assessment = if row.get::<bool, _>("stamina_pending") {
                self.resources.finish_stamina(&id).await.map(|_| ())
            } else {
                Ok(())
            };
            recovery?;
            assessment?;
        }
        self.resources.recover_connection_issues().await?;
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        crate::memory::resource_recovery::close_recoveries_in(&mut tx, None).await?;
        tx.commit().await.map_err(storage)?;
        // Accepted care survives a crash. Apply only after all known costs
        // have settled; Unknown holds remain in place and are never released.
        // A failed account write leaves care queued for the next safe attempt.
        let care:Vec<String>=sqlx::query_scalar("SELECT q.command_id FROM care_queue q WHERE NOT EXISTS(SELECT 1 FROM care_completions c WHERE c.command_id=q.command_id) ORDER BY q.rowid")
            .fetch_all(&self.resources.pool).await.map_err(storage)?;
        for command in care {
            self.resources.apply_care_at_boundary(&command).await?;
        }
        Ok(())
    }
}
