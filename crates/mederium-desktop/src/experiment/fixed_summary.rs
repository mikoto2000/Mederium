//! One-shot typed command for a frozen E3 phase. No caller-controlled text or paths.
use super::*;

impl Worker {
    pub(super) async fn fixed_summary(&self, request: &Request<'_>) -> Result<Value, &'static str> {
        self.check_revision(request)?;
        if request.expected_revision.is_none() || self.running.is_some() || self.blocked {
            return Err("ReadinessBlocked");
        }
        let reference: BudgetRef =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let driver = self.driver.as_ref().ok_or("ReadinessBlocked")?;
        let progress = driver
            .experiment_progress()
            .await
            .map_err(|_| "ReadinessBlocked")?;
        if !progress.ready_stopped {
            return Err("QuiescenceRequired");
        }
        let mut budget = self
            .budget_for(Some(&reference), true)
            .await?
            .ok_or("ApprovalMismatch")?;
        let pool = &driver.store().resources().pool;
        let plan = approval::Frozen::load(pool, self.trial_id).await?;
        let fixture = plan
            .fixed_summary(budget.phase())
            .ok_or("ApprovalMismatch")?;
        if progress.last_turn_number != Some(fixture.turn()) {
            return Err("ApprovalMismatch");
        }
        budget
            .bind_fixed_summary(fixture)
            .map_err(|_| "ApprovalMismatch")?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS experiment_fixed_summaries(
                phase INTEGER PRIMARY KEY, operation TEXT NOT NULL UNIQUE
            ) STRICT",
        )
        .execute(pool)
        .await
        .map_err(|_| "ReadinessBlocked")?;
        let written = sqlx::query("INSERT OR IGNORE INTO experiment_fixed_summaries VALUES (?,?)")
            .bind(i64::from(budget.phase()))
            .bind(request.operation_id.to_string())
            .execute(pool)
            .await
            .map_err(|_| "ReadinessBlocked")?
            .rows_affected();
        if written != 1 {
            return Err("IdConflict");
        }
        let result = Box::pin(driver.run_fixed_summary(&budget, fixture)).await;
        budget
            .finish_owner()
            .await
            .map_err(|_| "ReconciliationRequired")?;
        result.map_err(|_| "FixedSummaryStopped")?;
        Ok(json!({"fixture":fixture,"committed":true,"completedTurns":progress.completed_turns}))
    }
}
