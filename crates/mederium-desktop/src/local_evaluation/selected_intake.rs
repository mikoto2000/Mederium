//! Durable intake in a newly allocated evaluation database.
use super::TrialLimits;
use crate::{generation2::Generation2Store, resource_ledger::TokenPurpose};
use mederium_domain::Error;
use sqlx::{Sqlite, Transaction};

const SCHEMA: &str = "
    CREATE TABLE selected_evaluation_initial_window (
        singleton INTEGER PRIMARY KEY CHECK(singleton=1),
        trial_id TEXT NOT NULL,
        plan_sha256 TEXT NOT NULL CHECK(length(plan_sha256)=64),
        started_sha256 TEXT NOT NULL CHECK(length(started_sha256)=64),
        started_at_utc_ms INTEGER NOT NULL CHECK(started_at_utc_ms>0),
        deadline_at_utc_ms INTEGER NOT NULL CHECK(deadline_at_utc_ms>=started_at_utc_ms)
    ) STRICT;
    CREATE TRIGGER selected_evaluation_window_no_update
        BEFORE UPDATE ON selected_evaluation_initial_window
        BEGIN SELECT RAISE(ABORT,'EvaluationWindowImmutable'); END;
    CREATE TRIGGER selected_evaluation_window_no_delete
        BEFORE DELETE ON selected_evaluation_initial_window
        BEGIN SELECT RAISE(ABORT,'EvaluationWindowImmutable'); END;
    CREATE TABLE selected_evaluation_intake (
        execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
        purpose TEXT NOT NULL CHECK(purpose IN ('Stamina','MemoryTraits','Decision','Utterance','Summary')),
        admitted_ms INTEGER NOT NULL CHECK(admitted_ms>=0),
        primary_request INTEGER NOT NULL CHECK(primary_request IN (0,1)),
        segment INTEGER NOT NULL DEFAULT 1 CHECK(segment BETWEEN 1 AND 64)
    ) STRICT;
    CREATE INDEX selected_evaluation_intake_purpose ON selected_evaluation_intake(purpose);
    CREATE VIEW selected_evaluation_retryable_unsent AS
        SELECT f.execution_id,'NotDispatched' AS reason
        FROM resource_transport_failures f
        JOIN resource_unsent_receipts n USING(execution_id)
        JOIN selected_evaluation_intake i USING(execution_id)
        WHERE f.evidence='NotDispatched' AND f.reason IN ('Connect','ConnectionInterrupted','TotalTimeout')
          AND NOT EXISTS(SELECT 1 FROM resource_header_facts h WHERE h.execution_id=f.execution_id)
          AND NOT EXISTS(SELECT 1 FROM resource_communication_facts c WHERE c.execution_id=f.execution_id);
    CREATE TABLE selected_evaluation_retries (
        execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
        root_execution_id TEXT NOT NULL REFERENCES resource_executions(id),
        previous_execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
        ordinal INTEGER NOT NULL CHECK(ordinal BETWEEN 1 AND 3),
        failure TEXT NOT NULL CHECK(failure IN ('PurposeContract','Missing','Malformed','Truncated','Empty','NotDispatched','MemoryLongCapacityExceeded')),
        wait_ms INTEGER NOT NULL CHECK(wait_ms=CASE ordinal WHEN 1 THEN 10000 WHEN 2 THEN 30000 ELSE 60000 END),
        elapsed_ms INTEGER NOT NULL CHECK(elapsed_ms>=wait_ms),
        UNIQUE(root_execution_id,ordinal),
        CHECK(execution_id<>root_execution_id AND execution_id<>previous_execution_id)
    ) STRICT;
    CREATE TRIGGER selected_evaluation_retries_no_update
        BEFORE UPDATE ON selected_evaluation_retries
        BEGIN SELECT RAISE(ABORT,'EvaluationRetryImmutable'); END;
    CREATE TRIGGER selected_evaluation_retries_no_delete
        BEFORE DELETE ON selected_evaluation_retries
        BEGIN SELECT RAISE(ABORT,'EvaluationRetryImmutable'); END;
    CREATE TRIGGER selected_evaluation_intake_required
        BEFORE INSERT ON resource_send_intents
        WHEN NOT EXISTS(SELECT 1 FROM selected_evaluation_intake WHERE execution_id=NEW.execution_id)
        BEGIN SELECT RAISE(ABORT,'EvaluationIntakeRequired'); END;
    CREATE TRIGGER selected_evaluation_intake_no_update
        BEFORE UPDATE ON selected_evaluation_intake
        BEGIN SELECT RAISE(ABORT,'EvaluationIntakeImmutable'); END;
    CREATE TRIGGER selected_evaluation_intake_no_delete
        BEFORE DELETE ON selected_evaluation_intake
        BEGIN SELECT RAISE(ABORT,'EvaluationIntakeImmutable'); END;
";

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

pub(crate) async fn install(store: &Generation2Store) -> Result<(), Error> {
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(storage)?;
    sqlx::raw_sql(SCHEMA)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    tx.commit().await.map_err(storage)
}

pub(super) async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    purpose: TokenPurpose,
    now: i64,
    limits: TrialLimits,
    segment: u32,
) -> Result<(), Error> {
    let previously_admitted: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM selected_evaluation_intake WHERE execution_id=?)",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if previously_admitted {
        return Err(Error::AlreadySent);
    }
    let ready: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM resource_executions e
         WHERE e.id=? AND e.purpose=? AND e.scope='World'
         AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
         AND NOT EXISTS(SELECT 1 FROM resource_send_intents n WHERE n.execution_id=e.id)
         AND NOT EXISTS(SELECT 1 FROM resource_dispatch_claims n WHERE n.execution_id=e.id))",
    )
    .bind(id)
    .bind(purpose.value())
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !ready {
        return Err(Error::GateClosed);
    }
    let (retry, capacity_retry): (Option<String>, bool) = sqlx::query_as(
        "SELECT (SELECT failure FROM selected_evaluation_retries WHERE execution_id=?1),
         EXISTS(SELECT 1 FROM memory_capacity_retries WHERE execution_id=?1)",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if capacity_retry != (retry.as_deref() == Some("MemoryLongCapacityExceeded")) {
        return Err(Error::GateClosed);
    }
    let primary_request = retry.is_none();
    if !primary_request {
        let belongs_to_segment: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM selected_evaluation_retries r
             JOIN selected_evaluation_intake i ON i.execution_id=r.previous_execution_id
             WHERE r.execution_id=? AND i.segment=?)",
        )
        .bind(id)
        .bind(segment)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if !belongs_to_segment {
            return Err(Error::GateClosed);
        }
    }
    let (used, primary_used, purpose_used, purpose_primary): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE primary_request=1),
             count(*) FILTER (WHERE purpose=?1),
             count(*) FILTER (WHERE purpose=?1 AND primary_request=1)
             FROM selected_evaluation_intake",
    )
    .bind(purpose.value())
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    let purpose_limit = i64::from(limits.primary(purpose)?);
    if used >= i64::from(limits.requests())
        || purpose_used >= 4 * purpose_limit
        || (primary_request
            && (purpose_primary >= purpose_limit
                || primary_used >= i64::from(limits.primary_limit())))
    {
        return Err(Error::BudgetInsufficient);
    }

    sqlx::query("INSERT INTO selected_evaluation_intake VALUES(?,?,?,?,?)")
        .bind(id)
        .bind(purpose.value())
        .bind(now)
        .bind(primary_request)
        .bind(segment)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

#[cfg(test)]
pub(super) async fn used(store: &Generation2Store) -> Result<u32, Error> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM selected_evaluation_intake")
        .fetch_one(&store.resources().pool)
        .await
        .map_err(storage)?;
    u32::try_from(count).map_err(|_| Error::Storage)
}

pub(crate) const RETRY_DELAYS: [i64; 3] = [10, 30, 60];

/// A reservation may already be a continuation when a Memory worker yields it
/// to the coordinator. Read its existing position before consuming another slot.
pub(crate) async fn retry_position(
    store: &Generation2Store,
    id: &str,
) -> Result<(String, u8), Error> {
    sqlx::query_as(
        "SELECT COALESCE(a.root_execution_id,e.id),COALESCE(a.ordinal,0)
         FROM resource_executions e LEFT JOIN selected_evaluation_retries a ON a.execution_id=e.id
         WHERE e.id=?",
    )
    .bind(id)
    .fetch_one(&store.resources().pool)
    .await
    .map_err(storage)
}

pub(crate) struct RetryLink<'a> {
    pub root: &'a str,
    pub previous: &'a str,
    pub ordinal: u8,
    pub wait_ms: i64,
    pub elapsed_ms: i64,
}

pub(crate) async fn link_retry_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    retry: &RetryLink<'_>,
    reason: &str,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO selected_evaluation_retries VALUES(?,?,?,?,?,?,?)")
        .bind(id)
        .bind(retry.root)
        .bind(retry.previous)
        .bind(retry.ordinal)
        .bind(reason)
        .bind(retry.wait_ms)
        .bind(retry.elapsed_ms)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

pub(super) async fn record_window(
    store: &Generation2Store,
    header: &serde_json::Value,
    window: super::InitialDeadline,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO selected_evaluation_initial_window VALUES(1,?,?,?,?,?)")
        .bind(
            header["trialId"]
                .as_str()
                .ok_or(Error::InvariantViolation)?,
        )
        .bind(
            header["planSha256"]
                .as_str()
                .ok_or(Error::InvariantViolation)?,
        )
        .bind(super::value_digest(header)?)
        .bind(window.started_at_utc_ms)
        .bind(window.deadline_at_utc_ms)
        .execute(&store.resources().pool)
        .await
        .map_err(storage)?;
    Ok(())
}

pub(crate) async fn verify_claim_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> Result<(), Error> {
    let admitted: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM selected_evaluation_intake i
         JOIN resource_executions e ON e.id=i.execution_id AND e.purpose=i.purpose WHERE e.id=?)",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !admitted {
        return Err(Error::GateClosed);
    }
    let link: Option<(String, String)> = sqlx::query_as(
        "SELECT previous_execution_id,failure FROM selected_evaluation_retries WHERE execution_id=?",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some((previous, reason)) = link {
        if super::accounting::retryable_attempt_in(tx, &previous)
            .await?
            .as_deref()
            != Some(&reason)
        {
            return Err(Error::GateClosed);
        }
    }
    super::accounting::require_earlier_claims_resolved_in(tx).await?;
    super::accounting::require_transport_chain_in(tx, id).await
}
