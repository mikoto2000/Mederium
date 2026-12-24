//! A bounded projection of one stopped trial's committed public events.
use super::{storage, value_digest, Error, Generation2Store, TrialStorage, Uuid, Value};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
};

const PAGE: i64 = 128;
const MAX_EVENTS: i64 = 4096;
const MAX_BYTES: u64 = 8 * 1024 * 1024;
const HEADER_LIMIT: u64 = 128 * 1024;

pub(in crate::local_evaluation::selected) fn publish_checked(
    store: &TrialStorage,
    stem: &str,
    value: &Value,
) -> Result<String, Error> {
    let limit = document_limit(stem, value);
    if serde_json::to_vec(value).map_err(storage)?.len() as u64 >= limit {
        return Err(Error::Storage);
    }
    store.publish(stem, value).map_err(storage)?;
    verify_publication(store, stem, value)
}

pub(super) fn verify_publication(
    store: &TrialStorage,
    stem: &str,
    value: &Value,
) -> Result<String, Error> {
    let read = TrialStorage::read_document(
        &store.directory,
        &format!("{stem}.json"),
        document_limit(stem, value),
    )
    .map_err(storage)?;
    if read != *value {
        return Err(Error::InvariantViolation);
    }
    value_digest(&read)
}

fn document_limit(stem: &str, value: &Value) -> u64 {
    if (stem == "selected-result" || stem.starts_with("selected-result-g"))
        && value["formatVersion"] == 4
    {
        2 * 1024 * 1024
    } else {
        HEADER_LIMIT
    }
}

pub(super) async fn write_events(
    store: &Generation2Store,
    files: &TrialStorage,
    residents: &BTreeMap<String, String>,
    observed: usize,
) -> Result<(Value, Value), Error> {
    write_event_generation(store, files, residents, observed, "public-events", None).await
}

pub(super) async fn write_event_generation(
    store: &Generation2Store,
    files: &TrialStorage,
    residents: &BTreeMap<String, String>,
    observed: usize,
    stem: &str,
    previous: Option<&Value>,
) -> Result<(Value, Value), Error> {
    let mut tx = store.resources().pool.begin().await.map_err(storage)?;
    let rows = super::turn_boundary::read_in(&mut tx).await?;
    if rows.len() != observed {
        return Err(Error::InvariantViolation);
    }
    let mut by_id = BTreeMap::new();
    let mut turns = Vec::with_capacity(rows.len());
    for (index, receipt) in rows.into_iter().enumerate() {
        let number = (index + 1) as i64;
        turns
            .push(json!({"turnId": receipt.turn_id, "number": number, "outcome": receipt.outcome}));
        by_id.insert(receipt.turn_id, (number, receipt.outcome, 0));
    }
    let boundary: i64 =
        sqlx::query_scalar("SELECT COALESCE(max(sequence),0) FROM simulation_events")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
    let misclassified: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
         WHERE t.outcome IN ('spoken','silent') AND e.sequence<=? AND e.visibility<>'Place'
         AND e.kind IN ('UtterancePublished','SilenceRecorded','ActivityChanged','AgentJoined','AgentLeft'))",
    ).bind(boundary).fetch_one(&mut *tx).await.map_err(storage)?;
    if misclassified {
        return Err(Error::InvariantViolation);
    }
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
         WHERE e.visibility='Place' AND t.outcome IN ('spoken','silent') AND e.sequence<=?",
    )
    .bind(boundary)
    .fetch_one(&mut *tx)
    .await
    .map_err(storage)?;
    if count > MAX_EVENTS {
        return Err(Error::Storage);
    }

    let previous_count = previous
        .and_then(|meta| meta["count"].as_u64())
        .unwrap_or(0);
    let previous_bytes = previous
        .and_then(|meta| meta["bytes"].as_u64())
        .unwrap_or(0);
    if previous_count > count as u64 {
        return Err(Error::InvariantViolation);
    }
    let mut stage = files.stage_events(stem).map_err(storage)?;
    let mut prefix = Sha256::new();
    let mut suffix = Sha256::new();
    let mut suffix_first = None;
    let mut ids = BTreeSet::new();
    let mut first = None;
    let mut after = 0;
    let mut last_turn = 0;
    let mut bytes = 0;
    let mut digest = Sha256::new();
    loop {
        let events = sqlx::query(
            "SELECT e.id,e.sequence,e.turn_id,e.subject_agent_id,e.kind,
             CASE WHEN length(CAST(e.payload AS BLOB))<=65536 THEN e.payload END payload
             FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
             WHERE e.visibility='Place' AND t.outcome IN ('spoken','silent')
             AND e.sequence>? AND e.sequence<=? ORDER BY e.sequence LIMIT ?",
        )
        .bind(after)
        .bind(boundary)
        .bind(PAGE)
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        if events.is_empty() {
            break;
        }
        for event in events {
            let id: String = event.try_get("id").map_err(storage)?;
            let turn: String = event.try_get("turn_id").map_err(storage)?;
            let sequence: i64 = event.try_get("sequence").map_err(storage)?;
            let kind: String = event.try_get("kind").map_err(storage)?;
            let subject: Option<String> = event.try_get("subject_agent_id").map_err(storage)?;
            let payload: String = event.try_get("payload").map_err(storage)?;
            let payload: Value = serde_json::from_str(&payload).map_err(storage)?;
            let (number, outcome, endings) =
                by_id.get_mut(&turn).ok_or(Error::InvariantViolation)?;
            let subject_key = subject
                .as_ref()
                .map(|id| residents.get(id).ok_or(Error::InvariantViolation))
                .transpose()?;
            let field = match (kind.as_str(), subject_key.is_some()) {
                ("ActivityChanged", true) => "currentActivity",
                ("AgentJoined" | "AgentLeft", true) => "text",
                ("UtterancePublished", true) if outcome == "spoken" => {
                    *endings += 1;
                    "text"
                }
                ("SilenceRecorded", false) if outcome == "silent" => {
                    *endings += 1;
                    "text"
                }
                _ => return Err(Error::InvariantViolation),
            };
            if sequence <= after || *number < last_turn || !uuid(&id) || !ids.insert(id.clone()) {
                return Err(Error::InvariantViolation);
            }
            let text = payload[field]
                .as_str()
                .filter(|text| !text.trim().is_empty())
                .ok_or(Error::InvariantViolation)?;
            let mut line = serde_json::to_vec(&json!({
                "eventId": id, "sequence": sequence, "turnId": turn,
                "subjectResidentKey": subject_key, "kind": kind, "text": text,
            }))
            .map_err(storage)?;
            line.push(b'\n');
            bytes += line.len() as u64;
            if bytes > MAX_BYTES || ids.len() as i64 > count {
                return Err(Error::Storage);
            }
            if ids.len() as u64 <= previous_count {
                prefix.update(&line);
                if ids.len() as u64 == previous_count
                    && (bytes != previous_bytes
                        || previous.is_none_or(|meta| meta["lastSequence"] != sequence))
                {
                    return Err(Error::InvariantViolation);
                }
            } else {
                stage.file.write_all(&line).map_err(storage)?;
                suffix.update(&line);
                suffix_first.get_or_insert(sequence);
            }
            digest.update(line);
            first.get_or_insert(sequence);
            after = sequence;
            last_turn = *number;
        }
    }
    if ids.len() as i64 != count || by_id.values().any(|(_, _, endings)| *endings != 1) {
        return Err(Error::InvariantViolation);
    }
    if previous.is_some_and(|meta| meta["sha256"] != format!("{:x}", prefix.finalize()))
        || previous_bytes > bytes
    {
        return Err(Error::InvariantViolation);
    }
    tx.commit().await.map_err(storage)?;
    let expected = format!("{:x}", digest.finalize());
    stage.publish().map_err(storage)?;
    let mut metadata = json!({
        "count": count, "bytes": bytes, "sha256": expected, "sequenceBoundary": boundary,
        "firstSequence": first, "lastSequence": first.map(|_| after),
    });
    if stem == "public-events" {
        verify_public_events(files, &metadata)?;
    } else {
        let delta = json!({
            "count": count as u64 - previous_count, "bytes": bytes - previous_bytes,
            "sha256": format!("{:x}", suffix.finalize()), "sequenceBoundary": boundary,
            "firstSequence": suffix_first, "lastSequence": suffix_first.map(|_| after),
        });
        verify_event_file(&files.directory, stem, &delta)?;
        metadata["delta"] = delta;
    }
    Ok((json!(turns), metadata))
}

pub(super) fn verify_public_events(files: &TrialStorage, metadata: &Value) -> Result<(), Error> {
    verify_event_file(&files.directory, "public-events", metadata)
}

pub(super) fn verify_event_file(
    directory: &std::path::Path,
    stem: &str,
    metadata: &Value,
) -> Result<(), Error> {
    let actual = TrialStorage::read_published(
        &directory.join(format!("{stem}.jsonl")),
        MAX_BYTES,
        |file| {
            let mut hash = Sha256::new();
            let mut buffer = [0; 8192];
            let mut total = 0;
            loop {
                let length = file.read(&mut buffer)?;
                if length == 0 {
                    break;
                }
                total += length as u64;
                hash.update(&buffer[..length]);
            }
            Ok((total, format!("{:x}", hash.finalize())))
        },
    )
    .map_err(storage)?;
    if metadata["bytes"].as_u64() != Some(actual.0)
        || metadata["sha256"].as_str() != Some(&actual.1)
    {
        return Err(Error::InvariantViolation);
    }
    Ok(())
}

fn uuid(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|id| !id.is_nil() && id.to_string() == value)
}
