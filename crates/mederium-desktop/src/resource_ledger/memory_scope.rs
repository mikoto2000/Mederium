//! Live budget fence for one finite Memory operation. Existing Unknowns remain
//! unchanged; only this scope's singleton holds and known account mutations
//! are normalized out of its captured all-period snapshot.
use super::*;
use mederium_domain::budget::ClockReading;
use sqlx::{Sqlite, Transaction};
pub(super) async fn check_in(
    tx: &mut Transaction<'_, Sqlite>,
    review: &str,
    session: &ResourceClockSession,
    now: ClockReading,
    allowed: Option<&str>,
) -> Result<sqlx::sqlite::SqliteRow, Error> {
    let row = check_finalization_in(tx, review, session, now, allowed).await?;
    let mono = i64::try_from(now.monotonic_ms).map_err(|_| Error::Overflow)?;
    if mono >= row.get::<i64, _>("expires_mono") {
        return Err(Error::GateClosed);
    }
    Ok(row)
}

/// Finalization of a received result has no authority to send. Keep all
/// scope, budget and clock-session requirements other than the send deadline.
pub(super) async fn check_finalization_in(
    tx: &mut Transaction<'_, Sqlite>,
    review: &str,
    session: &ResourceClockSession,
    now: ClockReading,
    allowed: Option<&str>,
) -> Result<sqlx::sqlite::SqliteRow, Error> {
    super::clock::check_clock_in(tx, session, now.utc_ms).await?;
    let row=sqlx::query("SELECT q.*,a.job_id AS active_job_id,a.generation AS active_generation FROM resource_memory_recovery_reviews q JOIN resource_memory_recovery_approvals a ON a.review_id=q.id JOIN resource_memory_recovery_runs r ON r.review_id=q.id AND r.state='Active' WHERE q.id=? AND EXISTS(SELECT 1 FROM checkpoint WHERE lifecycle IN ('Paused','Stopped') AND run_intent=0) AND NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)").bind(review).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    let mono = i64::try_from(now.monotonic_ms).map_err(|_| Error::Overflow)?;
    if row.get::<String, _>("session_id") != session.review_session()
        || mono < row.get::<i64, _>("created_mono")
        || super::clock::approval_epoch_in(tx).await? != row.get::<i64, _>("clock_epoch")
    {
        return Err(Error::GateClosed);
    }
    let job_current:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM memory_jobs j LEFT JOIN memory_heads h ON h.agent_id=j.agent_id WHERE j.id=? AND j.generation=? AND j.expected_head_revision=COALESCE(h.revision,0) AND j.status NOT IN ('Committed','Superseded'))").bind(row.get::<String,_>("active_job_id")).bind(row.get::<i64,_>("active_generation")).fetch_one(&mut **tx).await.map_err(storage)?;
    if !job_current {
        return Err(Error::StaleBudgetSnapshot);
    }
    let snapshot =
        super::retry::snapshot_in(tx, &row.get::<String, _>("world_id"), allowed).await?;
    let owned_rows=sqlx::query("SELECT s.execution_id,w.period_id,w.held AS world_held,w.accounted AS world_accounted,w.revision AS world_revision,e.agent_id,COALESCE(h.held,0) AS energy_held,COALESCE(h.accounted,0) AS energy_accounted,COALESCE(h.accounted,0) - COALESCE((SELECT c.unapplied_debit FROM resource_energy_credits c WHERE c.execution_id=s.execution_id ORDER BY c.usage_revision DESC LIMIT 1),0) + COALESCE((SELECT sum(c.discarded_credit) FROM resource_energy_credits c WHERE c.execution_id=s.execution_id),0) AS energy_applied,COALESCE(h.revision,0) AS energy_revision,(SELECT count(*) FROM resource_executions x WHERE x.cohort_id=e.cohort_id) AS cohort_size FROM resource_memory_recovery_executions s JOIN resource_executions e ON e.id=s.execution_id JOIN resource_world_account_state w ON w.execution_id=s.execution_id LEFT JOIN resource_energy_account_state h ON h.execution_id=s.execution_id WHERE s.review_id=? ORDER BY s.execution_id").bind(review).fetch_all(&mut **tx).await.map_err(storage)?;
    let mut owned = Vec::new();
    for r in owned_rows {
        if r.get::<i64, _>("cohort_size") != 1 {
            return Err(Error::InvariantViolation);
        }
        owned.push(super::retry::RecoveryOwnedAccount {
            execution: r.get("execution_id"),
            period: r.get("period_id"),
            world_held: r.get("world_held"),
            world_accounted: r.get("world_accounted"),
            world_revision: r.get("world_revision"),
            agent: r.get("agent_id"),
            energy_held: r.get("energy_held"),
            energy_accounted: r.get("energy_accounted"),
            energy_applied: r.get("energy_applied"),
            energy_revision: r.get("energy_revision"),
        });
    }
    snapshot.check_recovery(&row.get::<String, _>("budget_snapshot"), &owned)?;
    Ok(row)
}

pub(super) async fn check_dispatch_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
    session: &ResourceClockSession,
) -> Result<bool, Error> {
    let row:Option<(String,String)>=sqlx::query_as("SELECT review_id,dispatch_snapshot FROM resource_memory_recovery_executions WHERE execution_id=?").bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
    let Some((review, expected)) = row else {
        return Ok(false);
    };
    let scope = check_in(
        tx,
        &review,
        session,
        session.observed_reading().ok_or(Error::GateClosed)?,
        Some(execution),
    )
    .await?;
    if super::retry::snapshot_in(tx, &scope.get::<String, _>("world_id"), Some(execution))
        .await?
        .encode()?
        != expected
    {
        return Err(Error::StaleBudgetSnapshot);
    }
    Ok(true)
}
impl ResourceLedger {
    pub(crate) async fn reserve_memory_recovery_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        review: &str,
        request: PreparedResourceRequest,
        session: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<ReservedResourceRequest, Error> {
        session.check_owner(self)?;
        let scope = check_in(tx, review, session, now, None).await?;
        let job = scope.get::<String, _>("active_job_id");
        let selected:Option<(String,String,i64)>=sqlx::query_as("SELECT s.id,j.agent_id,j.expected_head_revision FROM memory_jobs j JOIN memory_steps s ON s.job_id=j.id JOIN memory_attempts a ON a.execution_id=s.selected_execution_id AND a.step_id=s.id WHERE j.id=? AND j.generation=? AND j.status='Running' AND s.job_generation=j.generation AND a.job_generation=j.generation AND a.generation=s.generation AND s.status='Prepared' AND a.state='Prepared' AND a.execution_id=?").bind(&job).bind(scope.get::<i64,_>("active_generation")).bind(request.execution_id()).fetch_optional(&mut **tx).await.map_err(storage)?;
        let (step, agent, head) = selected.ok_or(Error::GateClosed)?;
        if !request.is_postpaid()
            || request.purpose() != TokenPurpose::Summary
            || request.agent_id() != Some(agent.as_str())
            || request.turn_id().is_some()
            || request.identity().facts().memory_revision != Some(head)
        {
            return Err(Error::GateClosed);
        }
        let (used, tokens): (i64, i64) = sqlx::query_as(
            "SELECT count(*),COALESCE(sum(u.total),0)
             FROM resource_memory_recovery_executions s
             LEFT JOIN resource_effective_usage u ON u.execution_id=s.execution_id
             WHERE s.review_id=?",
        )
        .bind(review)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if used >= scope.get::<i64, _>("max_generations")
            || tokens >= scope.get::<i64, _>("max_tokens")
        {
            return Err(Error::BudgetInsufficient);
        }
        let world = scope.get::<String, _>("world_id");
        let revision: i64 =
            sqlx::query_scalar("SELECT revision FROM world_token_settings WHERE world_id=?")
                .bind(&world)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        let id = request.execution_id().to_owned();
        let reserved = self
            .reserve_world_in(tx, &world, revision, vec![request], now.utc_ms)
            .await?
            .pop()
            .ok_or(Error::InvariantViolation)?;
        let dispatch = super::retry::snapshot_in(tx, &world, Some(&id))
            .await?
            .encode()?;
        sqlx::query("INSERT INTO resource_memory_recovery_executions VALUES(?,?,?,?)")
            .bind(review)
            .bind(&id)
            .bind(step)
            .bind(dispatch)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(reserved)
    }
}
