//! A bounded projection of one stopped trial's committed public events.
use super::{storage, value_digest, Error, Generation2Store, TrialStorage, Uuid, Value};
use crate::local_evaluation::definition_limits::{
    json_size, PlanDocument, RESULT_LIMIT, START_LIMIT,
};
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

pub(in crate::local_evaluation::selected) fn publish_checked(
    store: &TrialStorage,
    stem: &str,
    value: &Value,
) -> Result<String, Error> {
    publish_result(store, stem, value, false)
}

pub(in crate::local_evaluation::selected) fn publish_result(
    store: &TrialStorage,
    stem: &str,
    value: &Value,
    recover: bool,
) -> Result<String, Error> {
    check_publication_size(stem, value)?;
    if recover {
        store.publish_recovered(stem, value).map_err(storage)?;
    } else {
        store.publish(stem, value).map_err(storage)?;
    }
    verify_publication(store, stem, value)
}

pub(super) fn verify_publication(
    store: &TrialStorage,
    stem: &str,
    value: &Value,
) -> Result<String, Error> {
    let read = match plan_document(stem, value) {
        Some(kind) => TrialStorage::read_plan_document(&store.directory, stem, kind),
        None => TrialStorage::read_document(
            &store.directory,
            &format!("{stem}.json"),
            small_document_limit(stem, value),
        ),
    }
    .map_err(storage)?;
    if read != *value {
        return Err(Error::InvariantViolation);
    }
    value_digest(&read)
}

fn plan_document(stem: &str, value: &Value) -> Option<PlanDocument> {
    let kind = match stem {
        "selected-started" => PlanDocument::SingleStarted,
        "comparison-started" | "comparison-result" => PlanDocument::Comparison,
        _ if stem.starts_with("comparison-result-g") => PlanDocument::Comparison,
        _ if stem == "selected-result" || stem.starts_with("selected-result-g") => {
            PlanDocument::SingleResult
        }
        _ => return None,
    };
    kind.applies(value).then_some(kind)
}

pub(super) fn check_publication_size(stem: &str, value: &Value) -> Result<(), Error> {
    let limit = if let Some(kind) = plan_document(stem, value) {
        kind.check(value)?;
        kind.limit()
    } else {
        small_document_limit(stem, value)
    };
    // The publisher appends one LF.
    if json_size(value).map_err(storage)? as u64 >= limit {
        return Err(Error::Storage);
    }
    Ok(())
}

fn small_document_limit(stem: &str, value: &Value) -> u64 {
    if (stem == "selected-result" || stem.starts_with("selected-result-g"))
        && value["formatVersion"] == 4
    {
        RESULT_LIMIT
    } else {
        START_LIMIT
    }
}

pub(super) async fn write_events(
    store: &Generation2Store,
    files: &TrialStorage,
    residents: &BTreeMap<String, String>,
    observed: usize,
) -> Result<(Value, Value), Error> {
    write_event_generation(
        store,
        files,
        residents,
        observed,
        "public-events",
        None,
        false,
    )
    .await
}

pub(super) async fn write_event_generation(
    store: &Generation2Store,
    files: &TrialStorage,
    residents: &BTreeMap<String, String>,
    observed: usize,
    stem: &str,
    previous: Option<&Value>,
    recovery: bool,
) -> Result<(Value, Value), Error> {
    let mut contents = Vec::new();
    let (turns, metadata) = project_events(store, residents, observed, previous, |line| {
        contents.extend_from_slice(line);
    })
    .await?;
    let generated = if stem == "public-events" {
        &metadata
    } else {
        &metadata["delta"]
    };
    let present = match std::fs::symlink_metadata(files.directory.join(format!("{stem}.jsonl"))) {
        Ok(_) if recovery => true,
        Ok(_) => return Err(Error::Storage),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(storage(error)),
    };
    if !present {
        let mut stage = files.stage_events(stem, recovery).map_err(storage)?;
        stage.file.write_all(&contents).map_err(storage)?;
        stage.publish().map_err(storage)?;
    }
    verify_event_file(&files.directory, stem, generated)?;
    Ok((
        turns,
        if stem == "public-events" {
            let mut metadata = metadata;
            metadata
                .as_object_mut()
                .ok_or(Error::InvariantViolation)?
                .remove("delta");
            metadata
        } else {
            metadata
        },
    ))
}

pub(super) async fn verify_db_events(
    store: &Generation2Store,
    residents: &BTreeMap<String, String>,
    observed: usize,
    previous: Option<&Value>,
) -> Result<(Value, Value), Error> {
    project_events(store, residents, observed, previous, |_| {}).await
}

async fn project_events(
    store: &Generation2Store,
    residents: &BTreeMap<String, String>,
    observed: usize,
    previous: Option<&Value>,
    mut append: impl FnMut(&[u8]) + Send,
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

    let (previous_turns, previous_events, previous_count, previous_bytes) =
        if let Some(prior) = previous {
            let prior_turns = prior["turns"].as_array().ok_or(Error::InvariantViolation)?;
            let events = &prior["events"];
            let count = events["count"].as_u64().ok_or(Error::InvariantViolation)?;
            let bytes = events["bytes"].as_u64().ok_or(Error::InvariantViolation)?;
            if !turns.starts_with(prior_turns) {
                return Err(Error::InvariantViolation);
            }
            (prior_turns.len() as i64, Some(events), count, bytes)
        } else {
            (0, None, 0, 0)
        };
    if previous_count > count as u64 {
        return Err(Error::InvariantViolation);
    }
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
            if (*number <= previous_turns) != (ids.len() as u64 <= previous_count) {
                return Err(Error::InvariantViolation);
            }
            if ids.len() as u64 <= previous_count {
                prefix.update(&line);
                if ids.len() as u64 == previous_count
                    && (bytes != previous_bytes
                        || previous_events.is_none_or(|meta| meta["lastSequence"] != sequence))
                {
                    return Err(Error::InvariantViolation);
                }
            } else {
                append(&line);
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
    if previous_events.is_some_and(|meta| meta["sha256"] != format!("{:x}", prefix.finalize()))
        || previous_bytes > bytes
    {
        return Err(Error::InvariantViolation);
    }
    tx.commit().await.map_err(storage)?;
    let expected = format!("{:x}", digest.finalize());
    let metadata = json!({
        "count": count, "bytes": bytes, "sha256": expected, "sequenceBoundary": boundary,
        "firstSequence": first, "lastSequence": first.map(|_| after),
        "delta": {
            "count": count as u64 - previous_count, "bytes": bytes - previous_bytes,
            "sha256": format!("{:x}", suffix.finalize()), "sequenceBoundary": boundary,
            "firstSequence": suffix_first, "lastSequence": suffix_first.map(|_| after),
        },
    });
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
    verify_event_part(directory, stem, metadata, |_| {})
}

pub(super) fn verify_event_part(
    directory: &std::path::Path,
    stem: &str,
    metadata: &Value,
    mut append: impl FnMut(&[u8]),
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
                append(&buffer[..length]);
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
