//! Durable intake in a newly allocated evaluation database.
use crate::{generation2::Generation2Store, resource_ledger::TokenPurpose};
use mederium_domain::Error;
use sqlx::{Sqlite, Transaction};

const SCHEMA: &str = "
    CREATE TABLE selected_evaluation_intake (
        execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
        purpose TEXT NOT NULL CHECK(purpose IN ('Stamina','MemoryTraits','Decision','Utterance','Summary')),
        admitted_ms INTEGER NOT NULL CHECK(admitted_ms>=0)
    ) STRICT;
    CREATE INDEX selected_evaluation_intake_purpose ON selected_evaluation_intake(purpose);
    CREATE TABLE selected_evaluation_retries (
        execution_id TEXT PRIMARY KEY REFERENCES resource_executions(id),
        root_execution_id TEXT NOT NULL REFERENCES resource_executions(id),
        previous_execution_id TEXT NOT NULL UNIQUE REFERENCES resource_executions(id),
        ordinal INTEGER NOT NULL CHECK(ordinal BETWEEN 1 AND 3),
        failure TEXT NOT NULL CHECK(failure IN ('PurposeContract','Missing','Malformed','Truncated','Empty')),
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

pub(crate) async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    purpose: TokenPurpose,
    now: i64,
    request_limit: u32,
    group_limit: u32,
    group: [&str; 2],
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
    let (used, group_used): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE purpose IN (?,?)) FROM selected_evaluation_intake",
    )
    .bind(group[0])
    .bind(group[1])
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if used >= i64::from(request_limit) || group_used >= i64::from(group_limit) {
        return Err(Error::BudgetInsufficient);
    }

    sqlx::query("INSERT INTO selected_evaluation_intake VALUES(?,?,?)")
        .bind(id)
        .bind(purpose.value())
        .bind(now)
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
