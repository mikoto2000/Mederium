//! Startup runs only under the product's exclusive OS lock, after any previous
//! actor has exited. It never dispatches, regenerates, clears Unknown or grants
//! autonomous recovery. Fact/account receipts remain independently durable.
use super::*;
use sqlx::Row;
impl Generation2Store {
    pub(super) async fn recover_runtime(&self, startup: StartupLifecycle) -> Result<(), Error> {
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        sqlx::query(
            "INSERT INTO observation_runtime_details(place_id,run_generation,stop_reason,recovery_turn_id)
             SELECT o.place_id,0,'TurnInterrupted',t.id
             FROM observation_turn_origins o JOIN simulation_turns t ON t.id=o.turn_id
             WHERE t.outcome IS NULL AND NOT EXISTS(
                 SELECT 1 FROM observation_turn_origins n JOIN simulation_turns u ON u.id=n.turn_id
                 WHERE n.place_id=o.place_id AND u.outcome IS NULL AND u.number>t.number
             )
             ON CONFLICT(place_id) DO UPDATE SET stop_reason=excluded.stop_reason,
                 recovery_turn_id=excluded.recovery_turn_id",
        ).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query(
            "UPDATE place_checkpoints SET lifecycle='Paused',run_intent=0,opened_once=1
             WHERE run_intent=1 OR lifecycle NOT IN ('Stopped','Paused') OR EXISTS(
                 SELECT 1 FROM simulation_turns t JOIN observation_turn_origins o ON o.turn_id=t.id
                 WHERE t.outcome IS NULL AND o.place_id=place_checkpoints.place_id)",
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let selected_interrupted: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM simulation_turns t
             LEFT JOIN observation_turn_origins o ON o.turn_id=t.id
             WHERE t.outcome IS NULL AND (o.turn_id IS NULL OR
                 o.place_id=(SELECT id FROM selected_observation_place)))",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query(
            "UPDATE simulation_turns SET outcome='interrupted',
             terminal_result=json_object('outcome','interrupted','reason','restart')
             WHERE outcome IS NULL",
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let changed = sqlx::query(
            "UPDATE checkpoint SET lifecycle=CASE WHEN ? AND lifecycle='Stopped' AND run_intent=0
             THEN 'Stopped' ELSE 'Paused' END,run_intent=0,opened_once=1 WHERE singleton=1",
        )
        .bind(startup == StartupLifecycle::Product && !selected_interrupted)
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
        crate::observation_companion::account::recover(&self.resources).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn product_startup_checkpoint_is_durable_before_runtime_recovery() {
        let root = std::env::temp_dir().join(format!("md-startup-init-{}", uuid::Uuid::new_v4()));
        let directory = root.join("generation-2");
        std::fs::create_dir_all(&directory).unwrap();
        let lock = DatastoreLock::acquire(&directory).unwrap();
        let ledger = ResourceLedger::open_with_startup(
            &directory.join("mederium.db"),
            StartupLifecycle::Product,
        )
        .await
        .unwrap();
        let checkpoint: (String, bool, bool) =
            sqlx::query_as("SELECT lifecycle,run_intent,opened_once FROM checkpoint")
                .fetch_one(&ledger.pool)
                .await
                .unwrap();
        assert_eq!(checkpoint, ("Stopped".into(), false, false));
        // Model interruption after schema commit and before Generation2Store::compose.
        ledger.close().await;
        drop(lock);
        let reopened = Generation2Store::open(&root).await.unwrap();
        assert_eq!(reopened.lifecycle().await.unwrap(), "Stopped");
        reopened.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }
}
