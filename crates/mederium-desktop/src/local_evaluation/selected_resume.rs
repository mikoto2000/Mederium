use super::*;
use crate::local_evaluation::storage::{DatabaseIdentity, TrialDatabase};
use serde::Deserialize;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Binding {
    format_version: u8,
    pub(super) started_sha256: String,
    pub(super) store_id: String,
    confirmation: String,
    runtime_contract: String,
    pub(super) database: DatabaseIdentity,
}

fn runtime_contract() -> Result<String, Error> {
    value_digest(&json!([
        "selected-resume-1",
        env!("CARGO_PKG_VERSION"),
        crate::resource_decision_contract::DECISION_VERSION,
        crate::resource_decision_contract::UTTERANCE_VERSION,
        crate::resource_payload::DECISION_CORRECTION_VERSION,
        crate::memory_trait_contract::VERSION,
        crate::memory::h1::VERSION,
        crate::memory::payload::SUMMARY_VERSION,
    ]))
}

pub(super) async fn record_binding(
    files: &TrialStorage,
    database: &TrialDatabase,
    store: &Generation2Store,
    header: &Value,
    confirmation: &str,
) -> Result<(), Error> {
    let binding = Binding {
        format_version: 1,
        started_sha256: value_digest(header)?,
        store_id: store.definition_file_store_id().await?,
        confirmation: confirmation.to_owned(),
        runtime_contract: runtime_contract()?,
        database: database.identity().map_err(|_| Error::Storage)?,
    };
    let value = serde_json::to_value(binding).map_err(|_| Error::Storage)?;
    files
        .publish("resume-binding", &value)
        .map_err(|_| Error::Storage)?;
    Ok(())
}

use crate::local_evaluation::{
    definition_limits::{PlanDocument, RESULT_LIMIT},
    resume::{
        self, GenerationWindow, NativeTurn, Preparation, ResumeBlocked, TrialAction,
        TrialCheckpoint, TurnOutcome,
    },
    storage::{evaluation_id, is_publication_stage, RootStorage},
};
use std::{fs, io};

pub(super) const MAX_GENERATIONS: u32 = 64;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Reference {
    pub(in crate::local_evaluation) kind: Scope,
    pub(in crate::local_evaluation) id: String,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::local_evaluation) enum Scope {
    Single,
    Comparison,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Mode {
    Resume,
    Publish,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Segment {
    pub(super) number: u32,
    pub(super) generation: u32,
    pub(super) previous_result_sha256: Option<String>,
    pub(super) at_utc_ms: i64,
    pub(super) normal_before: usize,
    pub(super) action: Mode,
}

pub(super) fn stem(name: &str, generation: u32) -> String {
    format!("{name}-g{generation:04}")
}

pub(super) fn optional(directory: &Path, name: &str, limit: u64) -> Result<Option<Value>, Error> {
    optional_read(TrialStorage::read_document(
        directory,
        &format!("{name}.json"),
        limit,
    ))
}

pub(super) fn optional_plan(
    directory: &Path,
    name: &str,
    kind: PlanDocument,
) -> Result<Option<Value>, Error> {
    optional_read(TrialStorage::read_plan_document(directory, name, kind))
}

fn optional_read(read: io::Result<Value>) -> Result<Option<Value>, Error> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(Error::Storage),
    }
}

// Keep the namespace identical to scripts/evaluation/selected_result.py.
pub(super) fn generations(directory: &Path, intent: &str, result: &str) -> Result<Vec<u32>, Error> {
    use std::collections::BTreeSet;
    let mut generations = BTreeSet::new();
    let prefixes = [format!("{intent}-g"), format!("{result}-g")];
    for entry in fs::read_dir(directory).map_err(|_| Error::Storage)? {
        let entry = entry.map_err(|_| Error::Storage)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(prefix) = prefixes.iter().find(|prefix| {
            name.get(..prefix.len())
                .is_some_and(|initial| initial.eq_ignore_ascii_case(prefix))
        }) else {
            continue;
        };
        let rest = name.strip_prefix(prefix).ok_or(Error::InvariantViolation)?;
        let (number, extension) = rest.split_once('.').ok_or(Error::InvariantViolation)?;
        let generation = number
            .parse::<u32>()
            .map_err(|_| Error::InvariantViolation)?;
        if number.len() != 4
            || !number.bytes().all(|byte| byte.is_ascii_digit())
            || !(2..=MAX_GENERATIONS).contains(&generation)
            || (extension != "json" && !is_publication_stage(extension))
        {
            return Err(Error::InvariantViolation);
        }
        generations.insert(generation);
    }
    if !generations
        .iter()
        .copied()
        .eq(2..2 + generations.len() as u32)
    {
        return Err(Error::InvariantViolation);
    }
    Ok(generations.into_iter().collect())
}

pub(super) fn staged(directory: &Path, name: &str) -> Result<bool, Error> {
    let prefix = format!("{name}.");
    for entry in fs::read_dir(directory).map_err(|_| Error::Storage)? {
        let name = entry.map_err(|_| Error::Storage)?.file_name();
        if name
            .to_string_lossy()
            .strip_prefix(&prefix)
            .is_some_and(is_publication_stage)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) struct Published {
    pub(super) result: Option<Value>,
    pub(super) pending: Option<Segment>,
    pub(super) generation: u32,
    pub(super) segment: u32,
    pub(super) published_at_utc_ms: i64,
}

pub(super) fn result_hash(value: &Value) -> Result<String, Error> {
    if value["kind"] == "selectedFreshComparisonTrial" {
        value_digest(value)
    } else {
        text(value, "resultSha256").map(str::to_owned)
    }
}

fn verify_result(header: &Value, value: &Value) -> Result<(), Error> {
    let fields = value.as_object().ok_or(Error::InvariantViolation)?;
    let started = header.as_object().ok_or(Error::InvariantViolation)?;
    let body = fields.get("result").ok_or(Error::InvariantViolation)?;
    let digest = fields.get("resultSha256");
    let digest_valid = if header["kind"] == "selectedFreshComparisonTrial" {
        digest.is_none()
    } else {
        digest == Some(&json!(value_digest(body)?))
    };
    if fields.len() != started.len() + 1 + usize::from(digest.is_some())
        || started
            .iter()
            .any(|(key, value)| fields.get(key) != Some(value))
        || !digest_valid
    {
        return Err(Error::InvariantViolation);
    }
    let turns = body["turns"].as_array().ok_or(Error::InvariantViolation)?;
    let boundaries = body["normalBoundary"]
        .as_array()
        .ok_or(Error::InvariantViolation)?;
    let comparison = header["kind"] == "selectedFreshComparisonTrial";
    let initial = body["segment"]["generation"] == 1;
    let completion = &body["completion"];
    let state = text(completion, "state")?;
    let missing = completion["missing"]
        .as_u64()
        .ok_or(Error::InvariantViolation)?;
    let normal = turns.len() as u64;
    let usage = &body["usage"];
    let requests = usage["requests"]
        .as_u64()
        .ok_or(Error::InvariantViolation)?;
    let unknown = usage["unknown"].as_i64().ok_or(Error::InvariantViolation)?;
    let unreported = usage["unconfirmedReportedUsage"]
        .as_i64()
        .ok_or(Error::InvariantViolation)?;
    let known = usage["knownTokens"]
        .as_u64()
        .ok_or(Error::InvariantViolation)?;
    let chain = &body["retryEvidence"];
    if body
        .as_object()
        .is_none_or(|fields| fields.len() != 7 + usize::from(comparison) + usize::from(!initial))
        || completion
            .as_object()
            .is_none_or(|fields| fields.len() != 3 + usize::from(comparison))
        || !matches!(
            state,
            "completed" | "stopped" | "budget" | "anomaly" | "interrupted" | "missing"
        )
        || completion["normal"] != normal
        || missing > 100
        || !(1..=100).contains(&(normal + missing))
        || (comparison
            && (!completion["databaseReleased"].is_boolean() || !body["events"].is_object()))
        || (!comparison
            && (header["plan"]["maxTurns"] != normal + missing
                || header["plan"]["requestLimit"]
                    .as_u64()
                    .is_none_or(|limit| requests > limit)))
        || usage.as_object().is_none_or(|fields| fields.len() != 5)
        || !usage["settled"].is_boolean()
        || !(0..=unknown).contains(&unreported)
        || unknown as u64 > requests
        || (!comparison && known >= (1_u64 << 53))
        || (state == "completed"
            && (missing != 0
                || usage["settled"] != true
                || unknown != 0
                || (comparison && completion["databaseReleased"] != true)
                || (!comparison
                    && header["plan"]["tokenLimit"]
                        .as_u64()
                        .is_none_or(|limit| known > limit))))
        || chain.as_object().is_none_or(|fields| fields.len() != 2)
        || !chain["admittedByPurpose"].is_object()
        || !chain["chains"].is_array()
        || body["stopReason"] != evidence::stop_reason(state, unknown, chain)
        || turns.len() != boundaries.len()
    {
        return Err(Error::InvariantViolation);
    }
    let mut native = Vec::with_capacity(boundaries.len());
    let mut seen = std::collections::BTreeSet::new();
    for (index, (turn, boundary)) in turns.iter().zip(boundaries).enumerate() {
        let number = (index + 1) as u64;
        let turn_id = text(boundary, "turnId")?;
        let ordinal = boundary["nativeNumber"]
            .as_u64()
            .ok_or(Error::InvariantViolation)?;
        let outcome = text(turn, "outcome")?;
        if boundary.as_object().is_none_or(|fields| fields.len() != 3)
            || !evaluation_id(turn_id)
            || !seen.insert(turn_id)
            || ordinal <= native.last().copied().unwrap_or(0)
            || ordinal >= (1_u64 << 53)
            || boundary["number"] != number
            || turn["number"] != number
            || !matches!(outcome, "spoken" | "silent")
            || turn
                .as_object()
                .is_none_or(|fields| fields.len() != if comparison { 3 } else { 4 })
            || (comparison && turn["turnId"] != turn_id)
            || (!comparison
                && (turn
                    .get("activity")
                    .is_none_or(|value| !(value.is_null() || value.is_string()))
                    || if outcome == "spoken" {
                        turn["speech"].as_str().is_none_or(str::is_empty)
                    } else {
                        turn.get("speech") != Some(&Value::Null)
                    }))
        {
            return Err(Error::InvariantViolation);
        }
        native.push(ordinal);
    }
    if !initial {
        let skipped = body["discardedNativeNumbers"]
            .as_array()
            .ok_or(Error::InvariantViolation)?;
        if skipped.len() > 10000 {
            return Err(Error::InvariantViolation);
        }
        let mut all = native.clone();
        let mut last = 0;
        for row in skipped {
            let number = row.as_u64().ok_or(Error::InvariantViolation)?;
            if number <= last || number > 10000 {
                return Err(Error::InvariantViolation);
            }
            last = number;
            all.push(number);
        }
        all.sort_unstable();
        if !all.iter().copied().eq(1..=all.len() as u64)
            || (state == "completed" && all.last() != native.last())
        {
            return Err(Error::InvariantViolation);
        }
    }
    Ok(())
}

pub(super) fn verify_prefix(before: &Value, after: &Value) -> Result<(), Error> {
    for key in ["turns", "normalBoundary"] {
        let old = before[key].as_array().ok_or(Error::InvariantViolation)?;
        let new = after[key].as_array().ok_or(Error::InvariantViolation)?;
        if !new.starts_with(old) {
            return Err(Error::InvariantViolation);
        }
    }
    let requests = |value: &Value| {
        value["usage"]["requests"]
            .as_u64()
            .ok_or(Error::InvariantViolation)
    };
    if requests(after)? < requests(before)? {
        return Err(Error::InvariantViolation);
    }
    if let Some(discarded) = before.get("discardedNativeNumbers") {
        let discarded = discarded.as_array().ok_or(Error::InvariantViolation)?;
        if !after["discardedNativeNumbers"]
            .as_array()
            .is_some_and(|new| new.starts_with(discarded))
        {
            return Err(Error::InvariantViolation);
        }
    }
    let old = before["retryEvidence"]["chains"]
        .as_array()
        .ok_or(Error::InvariantViolation)?;
    let new = after["retryEvidence"]["chains"]
        .as_array()
        .ok_or(Error::InvariantViolation)?;
    for chain in old {
        let id = chain["rootId"].as_u64().ok_or(Error::InvariantViolation)?;
        let next = new
            .binary_search_by_key(&id, |value| value["rootId"].as_u64().unwrap_or(0))
            .ok()
            .and_then(|index| new.get(index))
            .ok_or(Error::InvariantViolation)?;
        let attempts = chain["attempts"]
            .as_array()
            .ok_or(Error::InvariantViolation)?;
        let following = next["attempts"]
            .as_array()
            .ok_or(Error::InvariantViolation)?;
        if next["purpose"] != chain["purpose"]
            || next["normalTurn"] != chain["normalTurn"]
            || attempts.len() != following.len()
            || attempts.iter().zip(following).any(|(old, new)| {
                old["resolved"] == true && old != new
                    || [
                        "requestId",
                        "ordinal",
                        "admitted",
                        "claimed",
                        "primary",
                        "waitSeconds",
                        "elapsedMs",
                    ]
                    .into_iter()
                    .any(|key| old[key] != new[key])
            })
        {
            return Err(Error::InvariantViolation);
        }
    }
    Ok(())
}

pub(super) fn read_history(directory: &Path, header: &Value) -> Result<Published, Error> {
    if staged(directory, "selected-started")? {
        return Err(Error::InvariantViolation);
    }
    let read_result = |name: &str| {
        if PlanDocument::SingleStarted.applies(header) {
            optional_plan(directory, name, PlanDocument::SingleResult)
        } else {
            optional(directory, name, RESULT_LIMIT)
        }
    };
    let mut result = read_result("selected-result")?;
    if let Some(result) = &result {
        verify_result(header, result)?;
        if result["result"]["segment"] != evidence::segment() {
            return Err(Error::InvariantViolation);
        }
    }
    let mut generation = 1;
    let mut segment = 1;
    let mut high_water = header["window"]["startedAtUtcMs"]
        .as_i64()
        .ok_or(Error::InvariantViolation)?;
    let deadline = header["window"]["deadlineAtUtcMs"]
        .as_i64()
        .ok_or(Error::InvariantViolation)?;
    let mut pending = None;
    let ids = generations(directory, "resume", "selected-result")?;
    for (index, id) in ids.iter().copied().enumerate() {
        let intent = optional(directory, &stem("resume", id), 4096)?;
        let next = read_result(&stem("selected-result", id))?;
        let Some(intent) = intent else {
            if index + 1 != ids.len()
                || pending.is_some()
                || next.is_some()
                || staged(directory, &stem("selected-result", id))?
                || result
                    .as_ref()
                    .is_some_and(|prior| prior["result"]["completion"]["state"] == "completed")
            {
                return Err(Error::InvariantViolation);
            }
            // Only a staged intent exists. No execution can start until it is published.
            continue;
        };
        let record: Segment = serde_json::from_value(intent.clone()).map_err(|_| Error::Storage)?;
        let previous = result.as_ref().map(result_hash).transpose()?;
        let prior_normal = result
            .as_ref()
            .and_then(|prior| prior["result"]["turns"].as_array())
            .map_or(0, Vec::len);
        if id != generation + 1
            || pending.is_some()
            || record.generation != id
            || record.number != segment + u32::from(record.action == Mode::Resume)
            || record.previous_result_sha256 != previous
            || !(prior_normal..=100).contains(&record.normal_before)
            || !(high_water..=(1_i64 << 53) - 1).contains(&record.at_utc_ms)
            || (record.action == Mode::Resume && record.at_utc_ms >= deadline)
            || result
                .as_ref()
                .is_some_and(|prior| prior["result"]["completion"]["state"] == "completed")
        {
            return Err(Error::InvariantViolation);
        }
        if let Some(next) = next {
            verify_result(header, &next)?;
            if next["result"]["segment"] != intent
                || next["result"]["turns"].as_array().is_none_or(|rows| {
                    rows.len() < record.normal_before
                        || (record.action == Mode::Publish && rows.len() != record.normal_before)
                })
            {
                return Err(Error::InvariantViolation);
            }
            if let Some(prior) = &result {
                verify_prefix(&prior["result"], &next["result"])?;
            }
            result = Some(next);
            generation = id;
            segment = record.number;
            high_water = record.at_utc_ms;
        } else {
            pending = Some(record);
        }
    }
    Ok(Published {
        result,
        pending,
        generation,
        segment,
        published_at_utc_ms: high_water,
    })
}

pub(super) fn saved_binding(
    directory: &Path,
    header: &Value,
    confirmation: &str,
) -> Result<Binding, Error> {
    let value = optional(directory, "resume-binding", 4096)?.ok_or(Error::Storage)?;
    let binding: Binding = serde_json::from_value(value).map_err(|_| Error::Storage)?;
    let sha = value_digest(header)?;
    if binding.format_version != 1
        || sha != binding.started_sha256
        || binding.runtime_contract != runtime_contract()?
        || optional(directory, "initial-deadline", 4096)?
            != Some(json!({
                "formatVersion": 1, "scopeId": header["trialId"], "startedSha256": sha, "window": header["window"],
            }))
    {
        return Err(Error::InvariantViolation);
    }
    if binding.confirmation != confirmation {
        return Err(Error::Conflict);
    }
    Ok(binding)
}

pub(super) fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, Error> {
    value[key].as_str().ok_or(Error::InvalidInput)
}

fn selection(header: &Value, id: &str) -> Result<Selection, Error> {
    if header["kind"] != "selectedFreshEvaluation"
        || header["formatVersion"] != 4
        || header["trialId"] != id
        || header["planSha256"] != value_digest(&header["plan"])?
        || header["producer"]
            != json!({"name":"mederium-native","version":env!("CARGO_PKG_VERSION")})
    {
        return Err(Error::Conflict);
    }
    let plan = &header["plan"];
    let definitions = &plan["definitions"];
    let id = |key: &str| text(&definitions[key], "id").map(str::to_owned);
    Ok(Selection {
        world_id: id("world")?,
        place_id: id("place")?,
        resident_id: id("resident")?,
        profile_id: text(&plan["model"], "id")?.into(),
        max_turns: plan["maxTurns"]
            .as_u64()
            .and_then(|target| u16::try_from(target).ok())
            .ok_or(Error::InvalidInput)?,
    })
}

pub(super) fn history_status(state: Option<&str>) -> &'static str {
    match state {
        Some("completed") => "completed",
        Some("stopped" | "budget" | "anomaly") => "stopped",
        Some("interrupted") => "interrupted",
        _ => "unconfirmed",
    }
}

pub(crate) fn history(root: &Path, offset: usize) -> Result<Value, Error> {
    if offset > 8192 {
        return Err(Error::InvalidInput);
    }
    let entries = RootStorage::with_existing_root(root, |root| {
        let mut ids = fs::read_dir(root)?
            .take(8193)
            .map(|entry| Ok(entry?.file_name().into_string().unwrap_or_default()))
            .collect::<io::Result<Vec<_>>>()?;
        if ids.len() > 8192 {
            return Err(io::Error::other("evaluation history size"));
        }
        ids.retain(|id| evaluation_id(id));
        ids.sort_unstable();
        Ok(ids)
    });
    let ids = match entries {
        Ok(ids) => ids,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(_) => return Err(Error::Storage),
    };
    let entries: Vec<_> = ids
        .into_iter()
        .filter_map(|id| {
            RootStorage::with_existing_trial(root, &id, |directory| {
                for (kind, name, document) in [
                    (Scope::Single, "selected", PlanDocument::SingleStarted),
                    (Scope::Comparison, "comparison", PlanDocument::Comparison),
                ] {
                    let Ok(Some(header)) =
                        optional_plan(directory, &format!("{name}-started"), document)
                    else {
                        continue;
                    };
                    if kind == Scope::Single
                        && (header["kind"] != "selectedFreshEvaluation" || header["trialId"] != id)
                        || kind == Scope::Comparison
                            && (header["kind"] != "selectedFreshComparison"
                                || header["comparisonId"] != id)
                    {
                        continue;
                    }
                    let (status, generation) = if header["formatVersion"] == 4 {
                        if kind == Scope::Single {
                            match read_history(directory, &header) {
                                Ok(history) => {
                                    let status = if history.pending.is_some() {
                                        "interrupted"
                                    } else {
                                        history_status(history.result.as_ref().and_then(|result| {
                                            result["result"]["completion"]["state"].as_str()
                                        }))
                                    };
                                    (
                                        status,
                                        history.result.is_some().then_some(history.generation),
                                    )
                                }
                                Err(_) => ("unconfirmed", None),
                            }
                        } else {
                            multi::resumed::history_summary(root, directory, &header)
                                .unwrap_or(("unconfirmed", None))
                        }
                    } else {
                        let limit = if kind == Scope::Single {
                            RESULT_LIMIT
                        } else {
                            document.legacy_limit()
                        };
                        let result = optional(directory, &format!("{name}-result"), limit)
                            .ok()
                            .flatten();
                        (
                            history_status(result.as_ref().and_then(|result| {
                                result["result"]["state"]
                                    .as_str()
                                    .or(result["result"]["completion"]["state"].as_str())
                            })),
                            None,
                        )
                    };
                    return Ok(
                        json!({"kind":kind,"id":id,"status":status,"generation":generation}),
                    );
                }
                Err(io::Error::from(io::ErrorKind::NotFound))
            })
            .ok()
        })
        .collect();
    let start = offset.min(entries.len());
    let end = (start + 20).min(entries.len());
    Ok(
        json!({"entries":&entries[start..end],"previous":(start > 0).then_some(start.saturating_sub(20)),"next":(end < entries.len()).then_some(end)}),
    )
}

pub(super) fn reason(error: Error) -> &'static str {
    match error {
        Error::Conflict
        | Error::InvalidInput
        | Error::EvaluationDefinitionTooLarge(_)
        | Error::EvaluationPlanTooLarge(_) => blocked_reason(ResumeBlocked::ConditionsChanged),
        Error::AccountingReviewRequired => "settlementPending",
        Error::GateClosed => "sendingNotAllowed",
        _ => "inconsistentEvidence",
    }
}

pub(super) fn blocked_reason(reason: ResumeBlocked) -> &'static str {
    match reason {
        ResumeBlocked::AlreadyComplete => "alreadyComplete",
        ResumeBlocked::InconsistentEvidence => "inconsistentEvidence",
        ResumeBlocked::ConditionsChanged => "conditionsChanged",
        ResumeBlocked::TerminalUnconfirmed => "terminalUnconfirmed",
        ResumeBlocked::UsageUnreported => "usageUnreported",
        ResumeBlocked::SettlementPending => "settlementPending",
        ResumeBlocked::MemoryRecoveryPending => "memoryRecoveryPending",
        ResumeBlocked::HandoffUnconfirmed => "handoffUnconfirmed",
        ResumeBlocked::ClockUntrusted => "clockUntrusted",
        ResumeBlocked::DeadlineReached => "deadlineReached",
        ResumeBlocked::CapacityInsufficient => "capacityInsufficient",
    }
}

pub(super) async fn verify_setup(
    store: &Generation2Store,
    setup: &TrialSetup,
) -> Result<(), Error> {
    let catalog = store.catalog().await?;
    if catalog.world.is_none_or(|world| {
        world.id != setup.world.id
            || world.name != setup.world.name
            || world.markdown != setup.world.markdown
            || world.interval_seconds != setup.world.interval_seconds
    }) || catalog.place.is_none_or(|place| {
        place.id != setup.place.id
            || place.world_id != setup.world.id
            || place.name != setup.place.name
            || place.markdown != setup.place.markdown
    }) || catalog.agents.len() != setup.residents.len()
        || setup.residents.iter().any(|resident| {
            !catalog.agents.iter().any(|saved| {
                saved.id == resident.id
                    && saved.world_id == setup.world.id
                    && saved.name == resident.name
                    && saved.markdown == resident.markdown
                    && saved.model_profile_id.as_deref() == Some(setup.model.profile.id.as_str())
            })
        })
    {
        return Err(Error::Conflict);
    }
    if plan::FrozenModel::read(store, &setup.model.profile.id)
        .await?
        .confirmation
        != setup.model.confirmation
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

pub(super) struct Checkpoint {
    pub(super) turns: Vec<PublicTurn>,
    pub(super) boundaries: Value,
    pub(super) usage: accounting::Usage,
    pub(super) choice: Result<Mode, ResumeBlocked>,
    pub(super) repair: bool,
    pub(super) preparation: Preparation<'static>,
    pub(super) stamina_interruption: Option<accounting::StaminaInterruption>,
}

pub(super) async fn checkpoint(
    store: &Generation2Store,
    setup: &TrialSetup,
    budget: &RequestBudget,
    target: u16,
    history: &Published,
    now: i64,
    fixture_clock: bool,
    comparison: bool,
) -> Result<Checkpoint, Error> {
    let (usage, retry, boundaries) = evidence::report(store, budget, setup.residents.len()).await?;
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| Error::Storage)?;
    let normal = turn_boundary::read_in(&mut tx).await?;
    let rows: Vec<(i64, String, Option<String>, bool)> = sqlx::query_as(
        "SELECT number,id,outcome,terminal_result IS NOT NULL FROM simulation_turns ORDER BY number LIMIT 10001",
    ).fetch_all(&mut *tx).await.map_err(|_| Error::Storage)?;
    let memory_pending: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM memory_jobs WHERE status NOT IN ('Committed','Superseded'))",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| Error::Storage)?;
    let (water, review): (Option<i64>, Option<String>) =
        sqlx::query_as("SELECT high_water_ms,review FROM resource_clock WHERE singleton=1")
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
    let world: (i64, i64, i64) = sqlx::query_as(
        "SELECT s.capacity,p.capacity,p.consumed
         FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period
         WHERE s.world_id=? AND s.mode='Capped' AND s.cycle='Manual' AND s.timezone='UTC'",
    )
    .bind(&setup.world.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| Error::Storage)?;
    let repair = !usage.settled && accounting::resume_local_repair_in(&mut tx).await?;
    let check_unadmitted_stamina = comparison
        && repair
        && sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM resource_executions e
           WHERE e.purpose='Stamina'
             AND NOT EXISTS(SELECT 1 FROM selected_evaluation_intake WHERE execution_id=e.id)
             AND NOT EXISTS(SELECT 1 FROM resource_dispatch_claims WHERE execution_id=e.id)
             AND NOT EXISTS(SELECT 1 FROM stamina_completions c
                 JOIN resource_unsent_receipts n USING(execution_id)
                 WHERE c.execution_id=e.id AND c.successful=0))",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| Error::Storage)?;
    tx.commit().await.map_err(|_| Error::Storage)?;
    if rows.len() > 10000 || world.0 != setup.tokens as i64 || world.1 != world.0 || world.2 < 0 {
        return Err(Error::InvariantViolation);
    }
    let mut turns = Vec::with_capacity(normal.len());
    for (index, receipt) in normal.iter().enumerate() {
        turns.push(if comparison {
            PublicTurn {
                number: (index + 1) as i64,
                outcome: receipt.outcome.clone(),
                speech: None,
                activity: None,
            }
        } else {
            public_turn(store, receipt, index + 1).await?
        });
    }
    let mut native = Vec::with_capacity(rows.len());
    for (number, id, outcome, terminal) in &rows {
        let outcome = match (outcome.as_deref(), terminal) {
            (Some("spoken" | "silent"), true) => TurnOutcome::Normal { turn_id: id },
            (Some(_), true) => TurnOutcome::NonNormal,
            (None, false) => TurnOutcome::NonNormal,
            _ => return Err(Error::InvariantViolation),
        };
        native.push(NativeTurn {
            number: u64::try_from(*number).map_err(|_| Error::InvariantViolation)?,
            outcome,
        });
    }
    if history.pending.as_ref().is_some_and(|record| {
        record.normal_before > normal.len()
            || (record.action == Mode::Publish && record.normal_before != normal.len())
    }) {
        return Err(Error::InvariantViolation);
    }
    if let Some(value) = &history.result {
        let discarded = rows
            .iter()
            .filter_map(|(number, _, outcome, terminal)| {
                (*terminal && !matches!(outcome.as_deref(), Some("spoken" | "silent")))
                    .then_some(number)
            })
            .collect::<Vec<_>>();
        let projected = if comparison {
            json!(normal
                .iter()
                .enumerate()
                .map(|(index, receipt)| json!({
                    "turnId": receipt.turn_id, "number": index + 1, "outcome": receipt.outcome,
                }))
                .collect::<Vec<_>>())
        } else {
            json!(turns)
        };
        verify_prefix(
            &value["result"],
            &json!({
                "turns": projected, "normalBoundary": boundaries, "usage": { "requests": usage.requests },
                "retryEvidence": retry, "discardedNativeNumbers": discarded,
            }),
        )?;
    }
    let completed = history
        .result
        .as_ref()
        .is_some_and(|value| value["result"]["completion"]["state"] == "completed");
    let mut next_preparation = Preparation::Ready;
    let mut stamina_interruption = None;
    let mut progress = None;
    if comparison && (usage.settled || check_unadmitted_stamina) && !completed && !memory_pending {
        let (steps, proof) =
            crate::resource_driver::selected::preparation_progress(store, &setup.residents, true)
                .await?;
        progress = Some(steps);
        stamina_interruption = proof;
    }
    let save_stamina = stamina_interruption.as_ref().is_some_and(|proof| {
        proof.needs_recovery()
            || history
                .result
                .as_ref()
                .is_none_or(|result| result["result"]["usage"]["settled"] != true)
    });
    let choice = if completed {
        Err(ResumeBlocked::AlreadyComplete)
    } else if usage.unreported != 0 {
        Err(ResumeBlocked::UsageUnreported)
    } else if memory_pending {
        Err(ResumeBlocked::MemoryRecoveryPending)
    } else if repair || (usage.settled && save_stamina) {
        Ok(Mode::Publish)
    } else if usage.unknown != 0 {
        Err(ResumeBlocked::TerminalUnconfirmed)
    } else if !usage.settled {
        Err(ResumeBlocked::SettlementPending)
    } else {
        use crate::resource_ledger::TokenPurpose;
        let progress = match progress {
            Some(progress) => progress,
            None => {
                crate::resource_driver::selected::preparation_progress(
                    store,
                    &setup.residents,
                    false,
                )
                .await?
                .0
            }
        };
        let step = progress.iter().find(|done| **done != 3);
        let preparation = match step {
            Some(0) => Preparation::NextUnstarted {
                step_key: "stamina",
            },
            Some(1) => Preparation::NextUnstarted {
                step_key: "memoryTraits",
            },
            Some(_) => Preparation::NextUnstarted {
                step_key: "membership",
            },
            None => Preparation::Ready,
        };
        next_preparation = preparation;
        let counters = &retry["admittedByPurpose"];
        // Every remaining normal turn needs a decision from each frozen participant.
        // Utterances and summaries depend on future outcomes and have no fixed minimum.
        let remaining_turns = usize::from(target).saturating_sub(normal.len());
        let required = [
            (
                TokenPurpose::Stamina,
                progress.iter().filter(|done| **done == 0).count(),
            ),
            (
                TokenPurpose::MemoryTraits,
                progress.iter().filter(|done| **done <= 1).count(),
            ),
            (
                TokenPurpose::Decision,
                remaining_turns * setup.residents.len(),
            ),
        ];
        let mut required_total = 0;
        let mut purpose_capacity = true;
        for (purpose, minimum) in required {
            let count = &counters[purpose.value()];
            let primary = count["primary"].as_u64().ok_or(Error::InvariantViolation)?;
            let requests = count["requests"]
                .as_u64()
                .ok_or(Error::InvariantViolation)?;
            let limit = u64::from(budget.limits.primary(purpose)?);
            let minimum = minimum as u64;
            purpose_capacity &= limit.saturating_sub(primary) >= minimum
                && u64::from(budget.limits.purpose_requests(purpose)?).saturating_sub(requests)
                    >= minimum;
            required_total += minimum;
        }
        let primary_used: u64 = counters
            .as_object()
            .ok_or(Error::InvariantViolation)?
            .values()
            .map(|value| value["primary"].as_u64().ok_or(Error::InvariantViolation))
            .sum::<Result<u64, Error>>()?;
        let capacity_available = purpose_capacity
            && u64::from(budget.limits.requests().saturating_sub(usage.requests)) >= required_total
            && u64::from(budget.limits.primary_limit()).saturating_sub(primary_used)
                >= required_total
            && !usage.overran
            && usage.known >= 0
            && (usage.known as u64) < budget.allowance()
            && world.2 < world.1;
        let history_water = history
            .pending
            .as_ref()
            .map(|pending| pending.at_utc_ms)
            .or_else(|| {
                history
                    .result
                    .as_ref()
                    .and_then(|result| result["result"]["segment"]["atUtcMs"].as_i64())
            })
            .unwrap_or(budget.window.started_at_utc_ms);
        let trusted = now >= history_water
            && review.is_none()
            && (fixture_clock || water.is_none_or(|last| last <= now));
        let decision = resume::trial_action(
            Ok(TrialCheckpoint {
                target: u32::from(target),
                turns: &native,
                preparation,
                window: GenerationWindow {
                    deadline_utc_ms: budget.window.deadline_at_utc_ms as u64,
                    capacity_available,
                },
            }),
            trusted.then_some(now as u64),
        );
        match decision {
            Ok(TrialAction::PublishResult(_)) => Ok(Mode::Publish),
            Ok(TrialAction::Continue { .. }) if history.pending.is_some() => Ok(Mode::Publish),
            Ok(TrialAction::Continue { .. }) => Ok(Mode::Resume),
            Err(
                ResumeBlocked::DeadlineReached
                | ResumeBlocked::CapacityInsufficient
                | ResumeBlocked::ClockUntrusted,
            ) if history.pending.is_some() => Ok(Mode::Publish),
            Err(error) => Err(error),
        }
    };
    Ok(Checkpoint {
        turns,
        boundaries,
        usage,
        choice,
        repair,
        preparation: next_preparation,
        stamina_interruption,
    })
}

struct Review {
    reference: Reference,
    header: Value,
    frozen: Frozen,
    selection: Selection,
    history: Published,
    window: InitialDeadline,
    now: i64,
    checkpoint: Checkpoint,
}

impl Review {
    fn mode(&self) -> Result<Mode, ResumeBlocked> {
        if self.history.generation >= MAX_GENERATIONS {
            return Err(ResumeBlocked::InconsistentEvidence);
        }
        self.checkpoint.choice
    }

    fn confirmation(&self) -> Result<String, Error> {
        value_digest(&json!([
            self.reference,
            self.header,
            self.frozen.confirmation,
            self.history
                .result
                .as_ref()
                .map(|result| &result["resultSha256"]),
            self.history.pending,
            self.checkpoint.boundaries,
            self.checkpoint.usage.requests,
            self.mode().ok(),
        ]))
    }

    fn segment(&self, mode: Mode) -> Segment {
        self.history.pending.clone().unwrap_or_else(|| Segment {
            generation: self.history.generation + 1,
            number: self.history.segment + u32::from(mode == Mode::Resume),
            previous_result_sha256: self
                .history
                .result
                .as_ref()
                .and_then(|result| result["resultSha256"].as_str())
                .map(str::to_owned),
            at_utc_ms: self.now.max(self.history.published_at_utc_ms),
            normal_before: self.checkpoint.turns.len(),
            action: mode,
        })
    }

    fn preview(&self) -> Result<Value, Error> {
        let plan = &self.header["plan"];
        let state = self
            .history
            .result
            .as_ref()
            .and_then(|value| value["result"]["completion"]["state"].as_str());
        let stop_reason = match state {
            Some("completed") => None,
            Some("stopped") => Some("manual"),
            Some("budget") => Some("budget"),
            Some("anomaly" | "missing") => Some("anomaly"),
            _ => Some("interrupted"),
        };
        let decision = match self.mode() {
            Ok(mode) => json!({"kind":mode,"confirmationId":self.confirmation()?}),
            Err(reason) => json!({"kind":"blocked","reason":blocked_reason(reason)}),
        };
        let normal = self.checkpoint.turns.len();
        let deadline = jiff::Timestamp::from_millisecond(self.window.deadline_at_utc_ms)
            .map_err(|_| Error::Storage)?
            .to_string();
        Ok(json!({
            "reference": self.reference, "trialId": self.reference.id, "slot": null,
            "status": history_status(state), "stopReason": stop_reason,
            "progress": { "normal": normal, "remaining": usize::from(self.selection.max_turns).saturating_sub(normal) },
            "frozenConditions": format!("{} / {} / {} / {}",
                text(&plan["definitions"]["world"], "name")?, text(&plan["definitions"]["place"], "name")?,
                text(&plan["definitions"]["resident"], "name")?, text(&plan["model"], "name")?),
            "destination": text(&plan["model"], "destination")?,
            "remaining": {
                "requests": self.frozen.limits.requests().saturating_sub(self.checkpoint.usage.requests),
                "tokens": self.frozen.limits.tokens().saturating_sub(self.checkpoint.usage.known.max(0) as u64),
                "deadlineUtc": deadline,
            },
            "decision": decision,
        }))
    }
}

pub(super) fn blocked_preview(reference: &Reference, reason: &'static str) -> Value {
    json!({
        "reference": reference, "trialId": reference.id, "slot": null, "status": "unconfirmed",
        "stopReason": null, "progress": null, "frozenConditions": null, "destination": null, "remaining": null,
        "decision": {"kind":"blocked","reason":reason},
    })
}

impl SelectedEvaluation {
    pub(in crate::local_evaluation) async fn preview_resume(
        &self,
        root: &Path,
        source: &Generation2Store,
        reference: Reference,
    ) -> Result<Value, Error> {
        if !evaluation_id(&reference.id) {
            return Err(Error::InvalidInput);
        }
        if reference.kind == Scope::Comparison {
            return self
                .preview_comparison_resume(root, source, reference)
                .await;
        }
        let mut checked = self
            .single_review(root, source, reference.clone(), true)
            .await;
        if matches!(checked, Err(Error::Storage)) {
            if let Ok(_owner) = RootStorage::lock_existing(root) {
                // A hot rollback journal can prevent readonly SQLite access.
                // Only an explicit review can reach the locked recovery path.
                checked = self
                    .single_review(root, source, reference.clone(), false)
                    .await;
            }
        }
        match checked {
            Ok((review, store, _database)) => {
                store.resources().close().await;
                review.preview()
            }
            Err(error) => Ok(blocked_preview(&reference, reason(error))),
        }
    }

    async fn single_review(
        &self,
        root: &Path,
        source: &Generation2Store,
        reference: Reference,
        read_only: bool,
    ) -> Result<(Review, Generation2Store, TrialDatabase), Error> {
        let (directory, _pins) =
            RootStorage::pin_trial(root, &reference.id).map_err(|_| Error::Storage)?;
        let header = TrialStorage::read_plan_document(
            &directory,
            "selected-started",
            PlanDocument::SingleStarted,
        )
        .map_err(|_| Error::Storage)?;
        let chosen = selection(&header, &reference.id)?;
        let frozen = Frozen::read(source, &chosen).await?;
        if frozen.plan != header["plan"] || frozen.problem.is_some() {
            return Err(Error::Conflict);
        }
        let binding = saved_binding(&directory, &header, &frozen.confirmation)?;
        let history = read_history(&directory, &header)?;
        let now = InitialDeadline::utc_now()?;
        let window = InitialDeadline::from_saved(&header["window"], now)?;
        let pins = TrialDatabase::pin_existing(&directory, binding.database)
            .map_err(|_| Error::Storage)?;
        let store = pins
            .reopen(
                &binding.store_id,
                &(
                    reference.id.clone(),
                    text(&header, "planSha256")?.into(),
                    binding.started_sha256,
                    window.started_at_utc_ms,
                    window.deadline_at_utc_ms,
                ),
                read_only,
            )
            .await?;
        let result = async {
            if !read_only {
                store.recover_trial().await?;
            }
            verify_setup(&store, &frozen.setup).await?;
            let budget = RequestBudget::new(frozen.limits, window);
            let fixture_clock = self.uses_fixture_clock();
            let mut checkpoint = checkpoint(
                &store,
                &frozen.setup,
                &budget,
                chosen.max_turns,
                &history,
                now,
                fixture_clock,
                false,
            )
            .await?;
            if history.result.is_none()
                && history.pending.is_none()
                && staged(&directory, "selected-result")?
                && matches!(
                    checkpoint.choice,
                    Ok(_)
                        | Err(ResumeBlocked::CapacityInsufficient
                            | ResumeBlocked::DeadlineReached
                            | ResumeBlocked::ClockUntrusted)
                )
            {
                checkpoint.choice = Ok(Mode::Publish);
            }
            Ok(Review {
                reference,
                header,
                frozen,
                selection: chosen,
                history,
                window,
                now,
                checkpoint,
            })
        }
        .await;
        match result {
            Ok(review) => Ok((review, store, pins)),
            Err(error) => {
                store.resources().close().await;
                Err(error)
            }
        }
    }
}

impl SelectedEvaluation {
    pub(in crate::local_evaluation) async fn confirm_resume(
        &self,
        root: &Path,
        source: Arc<Generation2Store>,
        reference: Reference,
        confirmation: &str,
        mode: Mode,
        unmetered: bool,
    ) -> Result<(), &'static str> {
        if !evaluation_id(&reference.id) {
            return Err("EvaluationResumeUnavailable");
        }
        if reference.kind == Scope::Comparison {
            return self
                .confirm_comparison_resume(root, source, reference, confirmation, mode, unmetered)
                .await;
        }
        if mode == Mode::Resume && !unmetered {
            return Err("EvaluationCostConfirmationRequired");
        }
        let revision = {
            let lifecycle = self.lifecycle.lock().unwrap();
            if lifecycle.closing || lifecycle.suspended || lifecycle.active() {
                return Err("EvaluationAlreadyRunning");
            }
            lifecycle.revision
        };
        let owner = RootStorage::lock_existing(root).map_err(|_| "EvaluationStorageUnavailable")?;
        let files = owner
            .existing_trial(&reference.id)
            .map_err(|_| "EvaluationStorageUnavailable")?;
        let (before, store, pins) = self
            .single_review(root, &source, reference.clone(), true)
            .await
            .map_err(reason)?;
        store.resources().close().await;
        drop(pins);
        if before.mode().map_err(blocked_reason)? != mode
            || before.confirmation().map_err(reason)? != confirmation
        {
            return Err("EvaluationConfirmationChanged");
        }
        let (mut review, store, pins) = self
            .single_review(root, &source, reference, false)
            .await
            .map_err(reason)?;
        if mode == Mode::Publish && before.checkpoint.repair && review.checkpoint.usage.settled {
            review.checkpoint.choice = Ok(Mode::Publish);
        }
        let mut opened = Some((store, pins));
        let launched = (|| {
            let mut lifecycle = self.lifecycle.lock().unwrap();
            if lifecycle.revision != revision
                || lifecycle.closing
                || lifecycle.suspended
                || lifecycle.active()
                || review.mode().map_err(blocked_reason)? != mode
                || review.confirmation().map_err(reason)? != confirmation
                || mode == Mode::Resume && std::time::Instant::now() >= review.window.deadline
            {
                return Err("EvaluationConfirmationChanged");
            }
            let segment = review.segment(mode);
            if review.history.pending.is_none() {
                files
                    .publish_recovered(&stem("resume", segment.generation), &json!(segment))
                    .map_err(|_| "EvaluationStorageUnavailable")?;
            }
            let (stop, requested) = watch::channel(false);
            lifecycle.current = Some(ActiveRun {
                view: SelectedRun {
                    trial_id: review.reference.id.clone(),
                    stop_reason: None,
                    state: "running",
                    max_turns: review.selection.max_turns,
                    turns: review.checkpoint.turns.clone(),
                    result_path: None,
                    directory: files.directory.display().to_string(),
                },
                stop,
                interrupted: false,
                comparison: None,
            });
            let service = self.clone();
            let (store, pins) = opened.take().expect("locked database has one owner");
            tokio::spawn(async move {
                Box::pin(service.finish_single_resume(
                    files, source, review, store, pins, mode, segment, requested,
                ))
                .await;
            });
            Ok(())
        })();
        if let Some((store, _pins)) = opened {
            store.resources().close().await;
        }
        launched
    }

    async fn finish_single_resume(
        &self,
        files: TrialStorage,
        source: Arc<Generation2Store>,
        review: Review,
        store: Generation2Store,
        pins: TrialDatabase,
        mode: Mode,
        segment: Segment,
        stop: watch::Receiver<bool>,
    ) {
        let target = review.selection.max_turns;
        let budget = RequestBudget::new(review.frozen.limits, review.window)
            .for_segment(segment.number)
            .bind(
                source,
                review.selection,
                review.frozen.confirmation,
                stop.clone(),
            );
        #[cfg(test)]
        let budget = budget.with_mock_retry_clock(self.fixture_ports);
        let mut turns = review.checkpoint.turns;
        let store = Arc::new(store);
        let state = if mode == Mode::Resume {
            Box::pin(self.cycle(
                &store,
                &review.frozen.setup,
                &budget,
                target,
                stop,
                &mut turns,
                false,
                true,
            ))
            .await
        } else if turns.len() == usize::from(target) {
            "completed"
        } else {
            "interrupted"
        };
        let report = evidence::report(&store, &budget, review.frozen.setup.residents.len()).await;
        let discarded = turn_boundary::discarded_numbers(&store).await;
        let closed = match Arc::try_unwrap(store) {
            Ok(store) => pins.close_checked(store).await,
            Err(store) => {
                store.resources().close().await;
                Err(Error::InvariantViolation)
            }
        };
        let mut lifecycle = self.lifecycle.lock().unwrap();
        let run = lifecycle
            .current
            .as_mut()
            .expect("resume owns evaluation root");
        let publication = (|| {
            closed?;
            let (usage, retry, boundaries) = report?;
            if boundaries
                .as_array()
                .is_none_or(|rows| rows.len() != turns.len())
            {
                return Err(Error::InvariantViolation);
            }
            let state = if state == "stopped" && run.interrupted
                || state == "completed" && !usage.settled
            {
                "interrupted"
            } else if usage.overran || usage.known as u64 > budget.allowance() {
                "budget"
            } else {
                evidence::resumed_completion_state(
                    state,
                    &retry,
                    review.history.result.as_ref().map(|value| &value["result"]),
                )
            };
            let reason = evidence::stop_reason(state, usage.unknown, &retry);
            let result = json!({
                "turns": turns, "completion": { "state": state, "normal": turns.len(), "missing": usize::from(target) - turns.len() },
                "usage": { "requests": usage.requests, "knownTokens": usage.known, "unknown": usage.unknown,
                    "unconfirmedReportedUsage": usage.unreported, "settled": usage.settled },
                "retryEvidence": retry, "normalBoundary": boundaries,
                "segment": segment, "stopReason": reason, "discardedNativeNumbers": discarded?,
            });
            if let Some(before) = &review.history.result {
                verify_prefix(&before["result"], &result)?;
            }
            let sha = value_digest(&result)?;
            let mut header = review.header;
            header["result"] = result;
            header["resultSha256"] = json!(sha);
            let name = stem("selected-result", segment.generation);
            multi::result::publish_result(&files, &name, &header, mode == Mode::Publish)?;
            Ok((state, reason, files.directory.join(format!("{name}.json"))))
        })();
        let view = &mut run.view;
        match publication {
            Ok((state, reason, path)) => {
                view.state = state;
                view.stop_reason = Some(reason);
                view.turns = turns;
                view.result_path = Some(path.display().to_string());
            }
            Err(_) => view.state = "storageFailed",
        }
        drop(files);
        self.idle.notify_waiters();
    }
}
