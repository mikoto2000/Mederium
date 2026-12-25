//! Evidence from the isolated store. Metering estimates remain in the ordinary
//! ledger, but never prove reported usage or terminal settlement for evaluation.
use crate::{
    generation2::Generation2Store,
    transport::{RequestEvidence, TransportError, TransportFailure},
};
use mederium_domain::Error;

macro_rules! evidence {
    ($tail:literal) => {
        concat!(
            "WITH facts AS (
              SELECT e.id, d.execution_id IS NOT NULL AS claimed,
                     n.execution_id IS NOT NULL AND c.execution_id IS NULL
                       AND h.execution_id IS NULL
                       AND (d.execution_id IS NULL OR t.evidence IS 'NotDispatched') AS unsent,
                     c.status IS 'Response' AS responded, r.status IS NOT NULL AS has_result,
                     d.execution_id IS NOT NULL AND c.status IS 'Response' AND u.total IS NOT NULL
                     AND raw.status IS 'Known' AND (
                        json_type(raw.evidence,'$.reported.total') IS 'integer'
                        OR (json_type(raw.evidence,'$.reported.input') IS 'integer'
                        AND json_type(raw.evidence,'$.reported.output') IS 'integer')
                     ) AS reported_usage,
                     u.total,
                     NOT EXISTS (
                        SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id
                        AND NOT EXISTS (
                            SELECT 1 FROM resource_account_versions v
                            WHERE v.execution_id=a.execution_id AND v.account=a.account
                            AND v.usage_revision=u.revision
                        )
                     ) AS accounts_current
              FROM resource_executions e
              LEFT JOIN resource_dispatch_claims d ON d.execution_id=e.id
              LEFT JOIN resource_unsent_receipts n ON n.execution_id=e.id
              LEFT JOIN resource_transport_failures t ON t.execution_id=e.id
              LEFT JOIN resource_header_facts h ON h.execution_id=e.id
              LEFT JOIN resource_communication_facts c ON c.execution_id=e.id
              LEFT JOIN resource_result_facts r ON r.execution_id=e.id
              LEFT JOIN resource_usage_facts raw ON raw.execution_id=e.id
              LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
            ), terminal AS (
              SELECT *, unsent OR (reported_usage AND has_result AND accounts_current) AS resolved
              FROM facts
            ) ",
            $tail
        )
    };
}

pub(super) use evidence;

pub(crate) async fn require_receipt(store: &Generation2Store, id: &str) -> Result<(), Error> {
    let resolved: bool = sqlx::query_scalar(evidence!("SELECT resolved FROM terminal WHERE id=?"))
        .bind(id)
        .fetch_one(&store.resources().pool)
        .await
        .map_err(|_| Error::Storage)?;
    if resolved {
        Ok(())
    } else {
        Err(Error::AccountingReviewRequired)
    }
}

pub(crate) async fn require_earlier_claims_resolved_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
) -> Result<(), Error> {
    let unresolved: bool = sqlx::query_scalar(evidence!(
        "SELECT EXISTS(SELECT 1 FROM terminal WHERE claimed AND NOT resolved)"
    ))
    .fetch_one(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    if unresolved {
        Err(Error::AccountingReviewRequired)
    } else {
        Ok(())
    }
}

pub(super) struct Usage {
    pub requests: u32,
    pub known: i64,
    pub unknown: i64,
    pub overran: bool,
    pub settled: bool,
    pub unreported: i64,
}

pub(super) async fn usage_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    ceiling: i64,
) -> Result<Usage, Error> {
    let (requests, known, unknown, overran, settled, unreported): (i64, i64, i64, bool, bool, i64) =
        sqlx::query_as(evidence!(
            "SELECT (SELECT count(*) FROM selected_evaluation_intake),
                COALESCE(sum(total) FILTER (WHERE reported_usage),0),
                count(*) FILTER (WHERE claimed AND NOT resolved),
                COALESCE(max(total>?),0),
                count(*) FILTER (WHERE NOT resolved)=0,
                count(*) FILTER (WHERE claimed AND responded AND NOT reported_usage)
         FROM terminal"
        ))
        .bind(ceiling)
        .fetch_one(&mut **tx)
        .await
        .map_err(|_| Error::Storage)?;
    if unknown > requests {
        return Err(Error::InvariantViolation);
    }
    Ok(Usage {
        requests: u32::try_from(requests).map_err(|_| Error::Storage)?,
        known,
        unknown,
        overran,
        settled,
        unreported,
    })
}

pub(super) async fn resume_local_repair_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
) -> Result<bool, Error> {
    // Only existing ledger recovery may classify an abandoned unclaimed ID
    // or finalize reported usage with an already durable terminal result.
    sqlx::query_scalar(evidence!(
        "SELECT EXISTS(SELECT 1 FROM terminal WHERE NOT resolved)
            AND NOT EXISTS(SELECT 1 FROM terminal
                WHERE NOT resolved AND NOT ((reported_usage AND has_result)
                OR (NOT claimed AND NOT responded AND NOT EXISTS(
                    SELECT 1 FROM resource_header_facts h WHERE h.execution_id=terminal.id
                ) AND NOT EXISTS(
                    SELECT 1 FROM resource_communication_facts c WHERE c.execution_id=terminal.id
                ))))"
    ))
    .fetch_one(&mut **tx)
    .await
    .map_err(|_| Error::Storage)
}

#[cfg(test)]
pub(super) async fn handoff_settled(store: &Generation2Store) -> Result<bool, Error> {
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| Error::Storage)?;
    let settled = usage_in(&mut tx, i64::MAX).await?.settled;
    tx.commit().await.map_err(|_| Error::Storage)?;
    Ok(settled)
}

pub(crate) fn possibly_transient_transport(kind: TransportFailure) -> bool {
    matches!(
        kind,
        TransportFailure::Connect
            | TransportFailure::ConnectionInterrupted
            | TransportFailure::TotalTimeout
    )
}

pub(crate) fn can_retry_unsent(failure: &TransportError) -> bool {
    failure.evidence == RequestEvidence::NotDispatched && possibly_transient_transport(failure.kind)
}

pub(crate) async fn has_retryable_attempt(
    store: &Generation2Store,
    id: &str,
) -> Result<bool, Error> {
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| Error::Storage)?;
    let result = retryable_attempt_in(&mut tx, id).await?;
    tx.commit().await.map_err(|_| Error::Storage)?;
    Ok(result.is_some())
}

pub(crate) async fn retryable_attempt_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: &str,
) -> Result<Option<String>, Error> {
    sqlx::query_scalar(evidence!(
        "SELECT reason FROM selected_evaluation_retryable_unsent WHERE execution_id=?1
         UNION ALL
         SELECT f.failure FROM terminal t
         JOIN resource_header_facts h ON h.execution_id=t.id AND h.http_status BETWEEN 200 AND 299
         JOIN resource_result_facts r ON r.execution_id=t.id AND r.status IN ('Invalid','Missing')
         JOIN resource_result_failures f ON f.execution_id=t.id
         WHERE t.id=?1 AND t.resolved AND t.responded
         AND f.failure IN ('PurposeContract','Missing','Malformed','Truncated','Empty')
         UNION ALL
         SELECT a.failure FROM terminal t
         JOIN resource_header_facts h ON h.execution_id=t.id AND h.http_status BETWEEN 200 AND 299
         JOIN resource_result_facts r ON r.execution_id=t.id AND r.status='Valid'
         JOIN memory_attempts a ON a.execution_id=t.id AND a.state='Rejected'
         JOIN memory_candidates c ON c.execution_id=a.execution_id
         JOIN selected_evaluation_intake i ON i.execution_id=t.id AND i.purpose='Summary'
         WHERE t.id=?1 AND t.resolved AND t.responded AND a.failure='MemoryLongCapacityExceeded'"
    ))
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| Error::Storage)
}

/// A live segment can only follow a proven unsent transport failure with
/// that chain's retry. An older segment's settled failures remain evidence,
/// while a new segment starts new logical work under the same trial limits.
pub(super) async fn require_transport_chain_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: &str,
    segment: u32,
) -> Result<(), Error> {
    let blocked: bool = sqlx::query_scalar(evidence!(
        ", pending AS (
           SELECT COALESCE(a.root_execution_id,u.execution_id) AS root
           FROM selected_evaluation_retryable_unsent u
           JOIN selected_evaluation_intake i USING(execution_id)
           JOIN terminal t ON t.id=u.execution_id
           LEFT JOIN selected_evaluation_retries a ON a.execution_id=u.execution_id
           WHERE i.segment>=?1 OR NOT t.resolved
         )
         SELECT EXISTS(
           SELECT 1 FROM pending p
           WHERE NOT EXISTS (
             SELECT 1 FROM selected_evaluation_retries a
             JOIN terminal t ON t.id=a.execution_id AND t.resolved AND t.responded
             JOIN resource_result_facts r ON r.execution_id=a.execution_id AND r.status='Valid'
             WHERE a.root_execution_id=p.root
           ) AND NOT EXISTS (
             SELECT 1 FROM selected_evaluation_retries a WHERE a.execution_id=?2 AND a.root_execution_id=p.root
           )
         )"
    ))
    .bind(segment)
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    if blocked {
        Err(Error::GateClosed)
    } else {
        Ok(())
    }
}
