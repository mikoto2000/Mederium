//! Public mechanical evidence. The isolated SQLite IDs and response material
//! stay in their source tables. Public execution references are trial-local ordinals.
use super::{accounting, turn_boundary, TrialLimits};
use crate::generation2::Generation2Store;
use mederium_domain::Error;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::BTreeMap;

pub(super) async fn snapshot(
    store: &Generation2Store,
    limits: TrialLimits,
) -> Result<(Value, Value), Error> {
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| Error::Storage)?;
    let normal = turn_boundary::read_in(&mut tx).await?;
    let admissions: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT purpose,count(*),count(*) FILTER (WHERE primary_request=1)
         FROM selected_evaluation_intake GROUP BY purpose ORDER BY purpose",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| Error::Storage)?;
    let mut by_purpose: BTreeMap<String, Value> = [
        "Decision",
        "MemoryTraits",
        "Stamina",
        "Summary",
        "Utterance",
    ]
    .into_iter()
    .map(|purpose| (purpose.to_owned(), json!({"primary":0,"requests":0})))
    .collect();
    for (purpose, requests, primary) in admissions {
        *by_purpose
            .get_mut(&purpose)
            .ok_or(Error::InvariantViolation)? = json!({"requests": requests, "primary": primary});
    }
    let rows = sqlx::query(accounting::evidence!(
        ", members AS (
          SELECT e.id AS root, e.id AS execution, 0 AS ordinal, 0 AS wait_ms, 0 AS elapsed_ms
          FROM resource_executions e
          JOIN selected_evaluation_intake i ON i.execution_id=e.id
          WHERE NOT EXISTS(SELECT 1 FROM selected_evaluation_retries n WHERE n.execution_id=e.id)
          UNION ALL
          SELECT root_execution_id,execution_id,ordinal,wait_ms,elapsed_ms FROM selected_evaluation_retries
         )
         SELECT root.rowid AS root_public, e.rowid AS execution_public, e.purpose,
           m.ordinal,m.wait_ms,m.elapsed_ms,
           i.execution_id IS NOT NULL AS admitted, COALESCE(i.primary_request,0) AS primary_request,
           t.claimed,t.resolved,
           CASE WHEN t.unsent THEN 'unsent'
                WHEN t.responded AND t.reported AND t.total IS NOT NULL THEN 'reported'
                ELSE 'unknown' END AS usage,
           CASE WHEN t.unsent THEN 'unsent'
                WHEN c.status='Response' AND r.status='Valid' AND a.state='Rejected'
                  AND a.failure='MemoryLongCapacityExceeded' THEN 'capacityExceeded'
                WHEN c.status='Response' AND r.status='Valid' THEN 'valid'
                WHEN c.status='Response' AND f.failure IN ('PurposeContract','Missing','Malformed','Truncated','Empty')
                  AND h.http_status BETWEEN 200 AND 299 THEN 'format'
                WHEN c.status='Response' THEN 'rejected' ELSE 'unconfirmed' END AS terminal,
           t.total
         FROM members m
         JOIN resource_executions root ON root.id=m.root
         JOIN resource_executions e ON e.id=m.execution
         LEFT JOIN selected_evaluation_intake i ON i.execution_id=m.execution
         JOIN terminal t ON t.id=m.execution
         LEFT JOIN resource_communication_facts c ON c.execution_id=m.execution
         LEFT JOIN resource_header_facts h ON h.execution_id=m.execution
         LEFT JOIN resource_result_facts r ON r.execution_id=m.execution
         LEFT JOIN resource_result_failures f ON f.execution_id=m.execution
         LEFT JOIN memory_attempts a ON a.execution_id=m.execution
         ORDER BY root.rowid,m.ordinal LIMIT ?"
    ))
    // Up to three aborted reservations may be left outside admission for
    // distinct pre-funded jobs in a finite wave.
    .bind(i64::from(limits.requests()) + 4)
    .fetch_all(&mut *tx).await.map_err(|_| Error::Storage)?;
    if rows.len() as u32 > limits.requests() + 3 {
        return Err(Error::Storage);
    }
    let mut chains = BTreeMap::<i64, (String, Vec<Value>)>::new();
    for row in rows {
        let root: i64 = row.get("root_public");
        let id: i64 = row.get("execution_public");
        let purpose: String = row.get("purpose");
        let ordinal: i64 = row.get("ordinal");
        let usage: String = row.get("usage");
        let total: Option<i64> = row.get("total");
        let (chain_purpose, attempts) = chains
            .entry(root)
            .or_insert_with(|| (purpose.clone(), Vec::new()));
        if ordinal != attempts.len() as i64 || ordinal > 3 || *chain_purpose != purpose {
            return Err(Error::InvariantViolation);
        }
        attempts.push(json!({
            "requestId": id,
            "ordinal": ordinal,
            "admitted": row.get::<bool,_>("admitted"),
            "claimed": row.get::<bool,_>("claimed"),
            "resolved": row.get::<bool,_>("resolved"),
            "primary": row.get::<bool,_>("primary_request"),
            "waitSeconds": row.get::<i64,_>("wait_ms") / 1000,
            "elapsedMs": row.get::<i64,_>("elapsed_ms"),
            "terminal": row.get::<String,_>("terminal"),
            "usage": usage,
            "tokens": if usage=="reported" { total } else { None },
        }));
    }
    tx.commit().await.map_err(|_| Error::Storage)?;
    let chains: Vec<_> = chains
        .into_iter()
        .map(|(root, (purpose, attempts))| {
            json!({
                "rootId": root, "purpose": purpose, "attempts": attempts,
            })
        })
        .collect();
    let boundaries: Vec<_> = normal
        .into_iter()
        .enumerate()
        .map(|(index, turn)| {
            json!({
                "turnId": turn.turn_id, "nativeNumber": turn.number, "number": index + 1,
            })
        })
        .collect();
    Ok((
        json!({"admittedByPurpose":by_purpose,"chains":chains}),
        json!(boundaries),
    ))
}

pub(super) fn segment() -> Value {
    json!({"number": 1, "generation": 1, "previousResultSha256": null})
}

pub(super) fn stop_reason(state: &str, unknown: i64, retry_evidence: &Value) -> &'static str {
    match state {
        "completed" => "completed",
        "stopped" => "stopped",
        "budget" => "limitOrDeadline",
        _ if unknown > 0 => "unconfirmedExecution",
        _ if retry_evidence["chains"].as_array().is_some_and(|chains| {
            chains.iter().any(|chain| {
                chain["attempts"].as_array().is_some_and(|attempts| {
                    attempts.len() == 4
                        && matches!(
                            attempts[3]["terminal"].as_str(),
                            Some("format" | "capacityExceeded")
                        )
                })
            })
        }) =>
        {
            "retryExhausted"
        }
        "missing" => "publicResultUnavailable",
        "anomaly" => "generationFailed",
        _ => "interrupted",
    }
}
