//! Public mechanical evidence. The isolated SQLite IDs and response material
//! stay in their source tables. Public execution references are trial-local ordinals.
use super::{accounting, turn_boundary, TrialLimits};
use crate::generation2::Generation2Store;
use mederium_domain::Error;
use serde_json::{json, Value};
use sqlx::{Row, Sqlite, Transaction};
use std::collections::BTreeMap;

pub(super) async fn report(
    store: &Generation2Store,
    budget: &super::RequestBudget,
    residents: usize,
) -> Result<(accounting::Usage, Value, Value), Error> {
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| Error::Storage)?;
    let normal = turn_boundary::read_in(&mut tx).await?;
    let (retry, boundaries) = snapshot_in(&mut tx, budget.limits, &normal).await?;
    let usage = accounting::usage_in(&mut tx, budget.ceiling()).await?;
    tx.commit().await.map_err(|_| Error::Storage)?;
    validate_normal(&normal, &retry, residents)?;
    Ok((usage, retry, boundaries))
}

#[cfg(test)]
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
    let result = snapshot_in(&mut tx, limits, &normal).await?;
    tx.commit().await.map_err(|_| Error::Storage)?;
    Ok(result)
}

async fn snapshot_in(
    tx: &mut Transaction<'_, Sqlite>,
    limits: TrialLimits,
    normal: &[crate::generation2::TurnReceipt],
) -> Result<(Value, Value), Error> {
    let normal_numbers: BTreeMap<_, _> = normal
        .iter()
        .enumerate()
        .map(|(index, turn)| (turn.turn_id.as_str(), index + 1))
        .collect();
    let admissions: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT purpose,count(*),count(*) FILTER (WHERE primary_request=1)
         FROM selected_evaluation_intake GROUP BY purpose ORDER BY purpose",
    )
    .fetch_all(&mut **tx)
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
          WHERE NOT EXISTS(SELECT 1 FROM selected_evaluation_retries n WHERE n.execution_id=e.id)
          UNION ALL
          SELECT root_execution_id,execution_id,ordinal,wait_ms,elapsed_ms FROM selected_evaluation_retries
         )
         SELECT root.rowid AS root_public, e.rowid AS execution_public, e.purpose,
           root.turn_id AS turn_id, g.execution_id IS NOT NULL AS native_turn_owner,
           root.turn_id IS e.turn_id AND root.agent_id IS e.agent_id AND root.purpose=e.purpose AS same_owner,
           m.ordinal,m.wait_ms,m.elapsed_ms,
           i.execution_id IS NOT NULL AS admitted, COALESCE(i.primary_request,0) AS primary_request,
           t.claimed,t.resolved,
           CASE WHEN t.unsent THEN 'unsent'
                WHEN t.reported_usage THEN 'reported'
                ELSE 'unknown' END AS usage,
           CASE WHEN t.claimed AND su.execution_id IS NOT NULL THEN 'retryableUnsent'
                WHEN t.unsent THEN 'unsent'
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
         LEFT JOIN generation2_turn_executions g ON g.execution_id=root.id
             AND g.turn_id=root.turn_id AND g.agent_id=root.agent_id AND g.role=root.purpose
         LEFT JOIN selected_evaluation_intake i ON i.execution_id=m.execution
         LEFT JOIN selected_evaluation_retryable_unsent su ON su.execution_id=m.execution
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
    .fetch_all(&mut **tx).await.map_err(|_| Error::Storage)?;
    if rows.len() as u32 > limits.requests() + 3 {
        return Err(Error::Storage);
    }
    let mut chains = BTreeMap::<i64, (String, Option<usize>, Vec<Value>)>::new();
    for row in rows {
        let root: i64 = row.get("root_public");
        let id: i64 = row.get("execution_public");
        let purpose: String = row.get("purpose");
        let ordinal: i64 = row.get("ordinal");
        let usage: String = row.get("usage");
        let total: Option<i64> = row.get("total");
        let turn_id: Option<String> = row.get("turn_id");
        let normal_turn = if matches!(purpose.as_str(), "Decision" | "Utterance") {
            turn_id
                .as_deref()
                .and_then(|id| normal_numbers.get(id).copied())
        } else {
            None
        };
        let (chain_purpose, _, attempts) = chains
            .entry(root)
            .or_insert_with(|| (purpose.clone(), normal_turn, Vec::new()));
        if ordinal != attempts.len() as i64
            || ordinal > 3
            || *chain_purpose != purpose
            || !row.get::<bool, _>("same_owner")
            || (normal_turn.is_some() && !row.get::<bool, _>("native_turn_owner"))
        {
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
    let chains: Vec<_> = chains
        .into_iter()
        .map(|(root, (purpose, normal_turn, attempts))| {
            json!({
                "rootId": root, "purpose": purpose, "normalTurn": normal_turn, "attempts": attempts,
            })
        })
        .collect();
    let boundaries: Vec<_> = normal
        .iter()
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

fn validate_normal(
    normal: &[crate::generation2::TurnReceipt],
    evidence: &Value,
    residents: usize,
) -> Result<(), Error> {
    let chains = evidence["chains"]
        .as_array()
        .ok_or(Error::InvariantViolation)?;
    let mut preparation = BTreeMap::<&str, usize>::new();
    let mut turn_counts = vec![(0, 0); normal.len()];
    for chain in chains {
        let leaf = chain["attempts"]
            .as_array()
            .and_then(|rows| rows.last())
            .ok_or(Error::InvariantViolation)?;
        let purpose = chain["purpose"].as_str().ok_or(Error::InvariantViolation)?;
        let valid = leaf["admitted"] == true
            && leaf["claimed"] == true
            && leaf["resolved"] == true
            && leaf["terminal"] == "valid";
        if let Some(number) = chain["normalTurn"].as_u64() {
            if !valid {
                return Err(Error::InvariantViolation);
            }
            let count = turn_counts
                .get_mut(number as usize - 1)
                .ok_or(Error::InvariantViolation)?;
            match purpose {
                "Decision" => count.0 += 1,
                "Utterance" => count.1 += 1,
                _ => return Err(Error::InvariantViolation),
            }
        } else if valid && matches!(purpose, "Stamina" | "MemoryTraits") {
            *preparation.entry(purpose).or_default() += 1;
        }
    }
    if !normal.is_empty()
        && (preparation.get("Stamina") != Some(&residents)
            || preparation.get("MemoryTraits") != Some(&residents)
            || normal
                .iter()
                .zip(turn_counts)
                .any(|(turn, (decisions, utterances))| {
                    decisions != residents || utterances != usize::from(turn.outcome == "spoken")
                }))
    {
        return Err(Error::InvariantViolation);
    }
    Ok(())
}

pub(super) fn segment() -> Value {
    json!({"number": 1, "generation": 1, "previousResultSha256": null})
}

/// A settled rejection still ends its logical inference. Only successful chains
/// and abandoned reservations with no claim can accompany normal completion.
pub(super) fn completion_state(state: &'static str, retry_evidence: &Value) -> &'static str {
    resumed_completion_state(state, retry_evidence, None)
}

pub(super) fn resumed_completion_state(
    state: &'static str,
    retry_evidence: &Value,
    prior_result: Option<&Value>,
) -> &'static str {
    let historic = prior_result.and_then(|result| result["retryEvidence"]["chains"].as_array());
    if state == "completed"
        && !retry_evidence["chains"].as_array().is_some_and(|chains| {
            chains.iter().all(|chain| {
                chain["attempts"]
                    .as_array()
                    .and_then(|rows| rows.last())
                    .is_some_and(|leaf| {
                        leaf["resolved"] == true
                            && (leaf["terminal"] == "valid"
                                || (leaf["terminal"] == "unsent" && leaf["claimed"] == false)
                                || (chain["normalTurn"].is_null()
                                    && matches!(
                                        chain["purpose"].as_str(),
                                        Some("Decision" | "Utterance" | "Summary")
                                    )
                                    && historic.is_some_and(|prior| prior.contains(chain))))
                    })
            })
        })
    {
        "anomaly"
    } else {
        state
    }
}

pub(super) fn stop_reason(state: &str, unknown: i64, retry_evidence: &Value) -> &'static str {
    match state {
        "completed" => "completed",
        "stopped" => "stopped",
        "budget" => "limitOrDeadline",
        _ if unknown > 0 => "unconfirmedExecution",
        "interrupted" | "anomaly"
            if retry_evidence["chains"].as_array().is_some_and(|chains| {
                chains.iter().any(|chain| {
                    chain["attempts"].as_array().is_some_and(|attempts| {
                        attempts.len() == 4
                            && attempts[3]["admitted"] == true
                            && attempts[3]["claimed"] == true
                            && attempts[3]["resolved"] == true
                            && matches!(
                                attempts[3]["terminal"].as_str(),
                                Some("format" | "capacityExceeded" | "retryableUnsent")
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
