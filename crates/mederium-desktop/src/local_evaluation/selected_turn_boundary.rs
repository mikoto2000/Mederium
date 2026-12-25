use crate::generation2::TurnReceipt;
use mederium_domain::Error;
use serde::Deserialize;
use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TerminalReceipt {
    proposal_hash: String,
    outcome: String,
}

/// Read normal commits in native order in the same snapshot as their events.
/// An interrupted native number does not consume a public normal ordinal.
pub(super) async fn read_in(tx: &mut Transaction<'_, Sqlite>) -> Result<Vec<TurnReceipt>, Error> {
    let rows: Vec<(String, i64, String, Option<String>)> = sqlx::query_as(
        "SELECT id,number,outcome,terminal_result FROM simulation_turns
         WHERE outcome IN ('spoken','silent') ORDER BY number LIMIT 101",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(|_| Error::Storage)?;
    if rows.len() > 100 {
        return Err(Error::InvariantViolation);
    }
    let mut receipts = Vec::with_capacity(rows.len());
    let mut last = 0;
    for (turn_id, number, outcome, terminal) in rows {
        let terminal: TerminalReceipt =
            serde_json::from_str(terminal.as_deref().ok_or(Error::InvariantViolation)?)
                .map_err(|_| Error::Storage)?;
        if number <= last
            || !Uuid::parse_str(&turn_id).is_ok_and(|id| !id.is_nil() && id.to_string() == turn_id)
            || terminal.outcome != outcome
            || terminal.proposal_hash.len() != 64
            || !terminal
                .proposal_hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::InvariantViolation);
        }
        last = number;
        receipts.push(TurnReceipt {
            turn_id,
            number,
            outcome,
        });
    }
    Ok(receipts)
}

// A resumed result explains Native-number gaps without exporting the discarded
// turns' input, terminal error, memory, or private event data.
pub(super) async fn discarded_numbers(
    store: &crate::generation2::Generation2Store,
) -> Result<Vec<i64>, Error> {
    let rows: Vec<(i64, String, Option<String>)> = sqlx::query_as(
        "SELECT number,outcome,json_extract(terminal_result,'$.outcome') FROM simulation_turns
         ORDER BY number LIMIT 10001",
    )
    .fetch_all(&store.resources().pool)
    .await
    .map_err(|_| Error::Storage)?;
    if rows.len() > 10000 {
        return Err(Error::InvariantViolation);
    }
    let mut discarded = Vec::new();
    for (index, (number, outcome, terminal)) in rows.into_iter().enumerate() {
        if number != index as i64 + 1 || terminal.as_deref() != Some(outcome.as_str()) {
            return Err(Error::InvariantViolation);
        }
        if !matches!(outcome.as_str(), "spoken" | "silent") {
            discarded.push(number);
        }
    }
    Ok(discarded)
}
