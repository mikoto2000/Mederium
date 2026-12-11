//! Read-only view of the product's durable turn and stop boundaries.
use super::*;

pub(crate) struct ExperimentProgress {
    pub completed_turns: i64,
    pub last_turn_number: Option<i64>,
    pub ready_stopped: bool,
    pub run_intent: bool,
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub(crate) async fn experiment_progress(&self) -> Result<ExperimentProgress, Error> {
        // No heartbeat, clock observation, admission, or management work may
        // happen while answering a status request.
        let state = self.state.lock().await;
        let run_intent = state.run.run_intent();
        let idle = !self.busy.load(Ordering::Acquire)
            && !state.run.active()
            && !run_intent
            && !self.admission.permit().is_current()
            && matches!(state.run.state(), RunState::Paused | RunState::Stopped);
        let (completed_turns, last_turn_number, durable_stop) =
            sqlx::query_as::<_, (i64, Option<i64>, bool)>(
                "SELECT
                    (SELECT count(*) FROM simulation_turns WHERE outcome IN ('spoken','silent')),
                    (SELECT max(number) FROM simulation_turns),
                    c.lifecycle IN ('Paused','Stopped') AND c.run_intent=0
                    AND NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)
                    AND NOT EXISTS(SELECT 1 FROM memory_jobs WHERE status NOT IN ('Committed','Superseded'))
                    AND NOT EXISTS(SELECT 1 FROM pending_commands WHERE status='Accepted')
                    AND NOT EXISTS(SELECT 1 FROM world_token_periods WHERE held>0)
                    AND NOT EXISTS(SELECT 1 FROM resident_energy WHERE held>0)
                    AND NOT EXISTS(SELECT 1 FROM resource_probe_holds WHERE held>0)
                    AND NOT EXISTS(SELECT 1 FROM resource_memory_recovery_runs WHERE state='Active')
                    AND NOT EXISTS(
                        SELECT 1 FROM resource_metadata_claims m
                         WHERE NOT EXISTS(SELECT 1 FROM resource_metadata_completions f WHERE f.count_id=m.count_id)
                    )
                    AND NOT EXISTS(
                        SELECT 1 FROM resource_executions e
                        LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
                        WHERE NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
                        AND (
                            u.total IS NULL
                            OR NOT EXISTS(SELECT 1 FROM resource_communication_facts f WHERE f.execution_id=e.id AND f.status='Response')
                            OR NOT EXISTS(SELECT 1 FROM resource_result_facts f WHERE f.execution_id=e.id)
                            OR EXISTS(
                                SELECT 1 FROM resource_required_accounts a
                                WHERE a.execution_id=e.id AND NOT EXISTS(
                                    SELECT 1 FROM resource_account_versions r
                                    WHERE r.execution_id=a.execution_id AND r.account=a.account
                                      AND r.usage_revision=u.revision
                                )
                            )
                        )
                    )
                FROM checkpoint c WHERE c.singleton=1",
            )
            .fetch_one(&self.store.resources().pool)
            .await
            .map_err(storage)?;
        Ok(ExperimentProgress {
            completed_turns,
            last_turn_number,
            ready_stopped: idle && durable_stop && !self.busy.load(Ordering::Acquire),
            run_intent,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{SystemClock, SystemRandom};

    #[tokio::test]
    async fn counts_only_committed_normal_results_and_rejects_an_active_turn() {
        let store = Arc::new(Generation2Store::memory().await.unwrap());
        let driver = ResourceDriver::new(store.clone(), SystemClock::default(), SystemRandom)
            .await
            .unwrap();
        for (number, outcome) in [
            Some("spoken"),
            Some("silent"),
            Some("failed"),
            Some("interrupted"),
            None,
        ]
        .into_iter()
        .enumerate()
        {
            sqlx::query("INSERT INTO simulation_turns (id,number,snapshot,participant_ids,outcome) VALUES (?,?,'{}','[]',?)")
                .bind(uuid::Uuid::new_v4().to_string())
                .bind(number as i64 + 1)
                .bind(outcome)
                .execute(&store.resources().pool).await.unwrap();
        }
        let observed = driver.experiment_progress().await.unwrap();
        assert_eq!(observed.completed_turns, 2);
        assert_eq!(observed.last_turn_number, Some(5));
        assert!(!observed.ready_stopped);
    }
}
