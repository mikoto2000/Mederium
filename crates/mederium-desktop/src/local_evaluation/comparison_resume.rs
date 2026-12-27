use super::super::resume_service::{
    self as shared, Binding, Checkpoint, Mode, Published, Reference, Segment, MAX_GENERATIONS,
};
use super::*;
use crate::local_evaluation::storage::{evaluation_id, RootStorage, TrialDatabase};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

use crate::local_evaluation::definition_limits::{PlanDocument, RESULT_LIMIT, START_LIMIT};

pub(super) struct Continuation {
    pub slot: usize,
    pub child: Option<Child>,
    pub result_name: String,
    pub parent_segment: Value,
    pub publication_only: bool,
    pub supplement_only: bool,
}

pub(super) struct Child {
    pub header: Value,
    pub window: InitialDeadline,
    binding: Binding,
    history: Published,
    confirmed_checkpoint: Checkpoint,
    segment: Segment,
    mode: Mode,
    initial_publication: bool,
    rechecked_completion: bool,
}

impl Child {
    pub(super) fn pin(&self, directory: &Path) -> Result<TrialDatabase, Error> {
        TrialDatabase::pin_existing(directory, self.binding.database).map_err(storage)
    }

    pub(super) async fn open(
        &self,
        database: &TrialDatabase,
        read_only: bool,
    ) -> Result<Generation2Store, Error> {
        database
            .reopen(
                &self.binding.store_id,
                &(
                    shared::text(&self.header, "trialId")?.into(),
                    shared::text(&self.header, "planSha256")?.into(),
                    self.binding.started_sha256.clone(),
                    self.window.started_at_utc_ms,
                    self.window.deadline_at_utc_ms,
                ),
                read_only,
            )
            .await
    }

    pub(super) async fn prepare(
        &self,
        service: &SelectedEvaluation,
        files: &TrialStorage,
        store: &Generation2Store,
        setup: &TrialSetup,
        keys: &BTreeMap<String, String>,
        budget: &RequestBudget,
        target: u16,
    ) -> Result<Vec<PublicTurn>, Error> {
        shared::verify_setup(store, setup).await?;
        let now = InitialDeadline::utc_now()?;
        let fixture = service.uses_fixture_clock();
        let before = shared::checkpoint(
            store,
            setup,
            budget,
            target,
            &self.history,
            now,
            fixture,
            true,
        )
        .await?;
        if !(before.choice == Ok(self.mode)
            || self.initial_publication && self.mode == Mode::Publish && before.choice.is_ok())
            || before.boundaries != self.confirmed_checkpoint.boundaries
            || before.usage.requests != self.confirmed_checkpoint.usage.requests
            || before.usage.settled != self.confirmed_checkpoint.usage.settled
            || before.usage.known != self.confirmed_checkpoint.usage.known
            || before.stamina_interruption != self.confirmed_checkpoint.stamina_interruption
        {
            return Err(Error::Conflict);
        }
        store.recover_trial().await?;
        let current = shared::checkpoint(
            store,
            setup,
            budget,
            target,
            &self.history,
            now,
            fixture,
            true,
        )
        .await?;
        let repaired =
            self.mode == Mode::Publish && self.confirmed_checkpoint.repair && current.usage.settled;
        let repaired_stamina = self.mode == Mode::Publish
            && current.usage.settled
            && self
                .confirmed_checkpoint
                .stamina_interruption
                .as_ref()
                .is_some_and(|proof| proof.needs_recovery());
        let recover_initial =
            self.initial_publication && self.mode == Mode::Publish && current.choice.is_ok();
        let expected_stamina = self
            .confirmed_checkpoint
            .stamina_interruption
            .as_ref()
            .map(|proof| {
                if self.mode == Mode::Publish {
                    proof.after_recovery()
                } else {
                    Ok(proof.clone())
                }
            })
            .transpose()?;
        if (!repaired && !repaired_stamina && !recover_initial && current.choice != Ok(self.mode))
            || current.boundaries != self.confirmed_checkpoint.boundaries
            || current.usage.requests != self.confirmed_checkpoint.usage.requests
            || current.stamina_interruption != expected_stamina
        {
            return Err(Error::Conflict);
        }
        verify_projection(
            store,
            &files.directory,
            keys,
            current.turns.len(),
            &self.history,
            self.initial_publication,
            Some(&self.event_name()),
        )
        .await?;
        if self.history.pending.is_none() && !self.initial_publication {
            files
                .publish_recovered(
                    &shared::stem("resume", self.segment.generation),
                    &self.segment(),
                )
                .map_err(storage)?;
        }
        Ok(current.turns)
    }

    pub(super) fn previous_result(&self) -> Option<&Value> {
        self.history.result.as_ref().map(|value| &value["result"])
    }

    pub(super) fn stamina_interruption(&self) -> Option<accounting::StaminaInterruption> {
        self.confirmed_checkpoint.stamina_interruption.clone()
    }

    pub(super) fn verify_publication(
        &self,
        files: &TrialStorage,
        published: &Value,
    ) -> Result<(), Error> {
        if let Some(previous) = &self.history.result {
            verify_files(&files.directory, previous, &self.history)?;
            shared::verify_prefix(&previous["result"], published)?;
        }
        let stream = if self.initial_publication {
            &published["events"]
        } else {
            &published["events"]["delta"]
        };
        result::verify_event_file(&files.directory, &self.event_name(), stream)
    }

    fn event_name(&self) -> String {
        if self.initial_publication {
            "public-events".into()
        } else {
            shared::stem("public-events", self.segment.generation)
        }
    }

    pub(super) fn result_name(&self) -> String {
        if self.initial_publication {
            "selected-result".into()
        } else {
            shared::stem("selected-result", self.segment.generation)
        }
    }

    pub(super) fn is_initial_publication(&self) -> bool {
        self.initial_publication
    }

    pub(super) fn publication_only(&self) -> bool {
        self.mode == Mode::Publish
    }

    pub(super) fn segment_number(&self) -> u32 {
        self.segment.number
    }

    pub(super) fn segment(&self) -> Value {
        if self.initial_publication {
            evidence::segment()
        } else {
            json!(self.segment)
        }
    }

    pub(super) async fn events(
        &self,
        store: &Generation2Store,
        files: &TrialStorage,
        keys: &BTreeMap<String, String>,
        count: usize,
    ) -> Result<(Value, Value), Error> {
        result::write_event_generation(
            store,
            files,
            keys,
            count,
            &self.event_name(),
            self.previous_result(),
            self.publication_only(),
        )
        .await
    }
}

pub(super) fn record_parent_binding(
    files: &TrialStorage,
    header_sha: &str,
    confirmation: &str,
) -> Result<(), Error> {
    files
        .publish(
            "comparison-resume-binding",
            &json!({
                "formatVersion": 1, "headerSha256": header_sha, "confirmation": confirmation,
            }),
        )
        .map_err(storage)?;
    Ok(())
}

pub(super) fn record_handoff(
    files: &TrialStorage,
    owner: &Arc<RootStorage>,
    slot: usize,
    trial: &TrialProgress,
    digest: &str,
    window: InitialDeadline,
    defer_parent: bool,
) -> Result<(), Error> {
    let now = Instant::now();
    if now >= window.deadline {
        return Err(Error::BudgetInsufficient);
    }
    let proof = json!({
        "formatVersion": 1, "trialId": trial.trial_id, "resultSha256": digest,
        "atUtcMs": window.utc_at(now)?,
    });
    let child = owner.existing_trial(&trial.trial_id).map_err(storage)?;
    child
        .publish_recovered("comparison-handoff", &proof)
        .map_err(storage)?;
    if defer_parent {
        return Err(Error::Storage);
    }
    files
        .publish_recovered(&format!("trial-{}-handoff", slot + 1), &proof)
        .map_err(storage)?;
    Ok(())
}

pub(in crate::local_evaluation::selected) fn read_parent(
    directory: &Path,
    header: &Value,
) -> Result<(Option<Value>, u32, Option<Value>), Error> {
    if shared::staged(directory, "comparison-started")? {
        return Err(Error::InvariantViolation);
    }
    let mut last = shared::optional_plan(directory, "comparison-result", PlanDocument::Comparison)?;
    if let Some(value) = &last {
        verify_parent(header, value)?;
        if value["result"].get("segment").is_some() {
            return Err(Error::InvariantViolation);
        }
    }
    let mut generation = 1;
    let started = header["window"]["startedAtUtcMs"]
        .as_i64()
        .ok_or(Error::InvariantViolation)?;
    let mut high_water = started;
    let mut pending = None;
    let ids = shared::generations(directory, "comparison-resume", "comparison-result")?;
    for (position, index) in ids.iter().copied().enumerate() {
        let intent = shared::optional(directory, &shared::stem("comparison-resume", index), 4096)?;
        let next = shared::optional_plan(
            directory,
            &shared::stem("comparison-result", index),
            PlanDocument::Comparison,
        )?;
        let Some(intent) = intent else {
            if position + 1 != ids.len()
                || pending.is_some()
                || next.is_some()
                || shared::staged(directory, &shared::stem("comparison-result", index))?
                || last
                    .as_ref()
                    .is_some_and(|value| value["result"]["state"] == "completed")
            {
                return Err(Error::InvariantViolation);
            }
            continue;
        };
        let previous = last.as_ref().map(value_digest).transpose()?;
        if generation + 1 != index
            || pending.is_some()
            || intent["generation"] != index
            || intent.as_object().is_none_or(|record| record.len() != 3)
            || intent["previousResultSha256"] != json!(previous)
            || intent["atUtcMs"]
                .as_i64()
                .is_none_or(|at| !(high_water..=(1_i64 << 53) - 1).contains(&at))
            || last
                .as_ref()
                .is_some_and(|value| value["result"]["state"] == "completed")
        {
            return Err(Error::InvariantViolation);
        }
        if let Some(next) = next {
            verify_parent(header, &next)?;
            if next["result"]["segment"] != intent {
                return Err(Error::InvariantViolation);
            }
            if let Some(before) = &last {
                let prior = before["result"]["trials"]
                    .as_array()
                    .ok_or(Error::InvariantViolation)?;
                let after = next["result"]["trials"]
                    .as_array()
                    .ok_or(Error::InvariantViolation)?;
                if prior
                    .iter()
                    .zip(after)
                    .any(|(old, new)| old["state"] == "completed" && old != new)
                {
                    return Err(Error::InvariantViolation);
                }
            }
            generation = index;
            high_water = intent["atUtcMs"]
                .as_i64()
                .ok_or(Error::InvariantViolation)?;
            last = Some(next);
        } else {
            pending = Some(intent);
        }
    }
    Ok((last, generation, pending))
}

fn verify_parent(header: &Value, report: &Value) -> Result<(), Error> {
    let report = report.as_object().ok_or(Error::InvariantViolation)?;
    let result = report.get("result").ok_or(Error::InvariantViolation)?;
    let started = header.as_object().ok_or(Error::InvariantViolation)?;
    let planned = header["trials"]
        .as_array()
        .ok_or(Error::InvariantViolation)?;
    let actual = result["trials"]
        .as_array()
        .ok_or(Error::InvariantViolation)?;
    if report.len() != started.len() + 1
        || started
            .iter()
            .any(|(key, value)| report.get(key) != Some(value))
        || !matches!(
            result["state"].as_str(),
            Some(
                "completed"
                    | "stopped"
                    | "interrupted"
                    | "budget"
                    | "anomaly"
                    | "missing"
                    | "storageFailed"
            )
        )
        || !result["resolved"].is_boolean()
        || actual.len() != planned.len()
        || !actual.iter().zip(planned).all(|(row, slot)| {
            ["trialId", "condition", "repetition", "maxTurns"]
                .into_iter()
                .all(|key| row[key] == slot[key])
        })
    {
        return Err(Error::InvariantViolation);
    }
    Ok(())
}

fn child_window(
    child: &Value,
    parent: InitialDeadline,
    now: i64,
    duration: u64,
) -> Result<InitialDeadline, Error> {
    let window = InitialDeadline::from_saved(&child["window"], now)?;
    if window.started_at_utc_ms < parent.started_at_utc_ms
        || window.deadline_at_utc_ms > parent.deadline_at_utc_ms
        || window.deadline_at_utc_ms - window.started_at_utc_ms > duration as i64 * 1000
    {
        return Err(Error::InvariantViolation);
    }
    Ok(window)
}

fn verify_files(directory: &Path, latest: &Value, history: &Published) -> Result<(), Error> {
    let generation = history.generation;
    if generation == 1 {
        result::verify_event_file(directory, "public-events", &latest["result"]["events"])?;
    } else {
        let mut combined = Sha256::new();
        let mut bytes = 0u64;
        let mut count = 0u64;
        if let Some(first) = shared::optional(directory, "selected-result", RESULT_LIMIT)? {
            let metadata = &first["result"]["events"];
            result::verify_event_part(directory, "public-events", metadata, |chunk| {
                combined.update(chunk)
            })?;
            bytes = metadata["bytes"]
                .as_u64()
                .ok_or(Error::InvariantViolation)?;
            count = metadata["count"]
                .as_u64()
                .ok_or(Error::InvariantViolation)?;
        }
        for index in 2..=generation {
            let payload = shared::optional(
                directory,
                &shared::stem("selected-result", index),
                RESULT_LIMIT,
            )?
            .ok_or(Error::InvariantViolation)?;
            let metadata = &payload["result"]["events"];
            let delta = &metadata["delta"];
            bytes = bytes
                .checked_add(delta["bytes"].as_u64().ok_or(Error::InvariantViolation)?)
                .ok_or(Error::Overflow)?;
            count = count
                .checked_add(delta["count"].as_u64().ok_or(Error::InvariantViolation)?)
                .ok_or(Error::Overflow)?;
            if bytes > 8 * 1024 * 1024
                || count > 4096
                || metadata["bytes"] != bytes
                || metadata["count"] != count
            {
                return Err(Error::InvariantViolation);
            }
            result::verify_event_part(
                directory,
                &shared::stem("public-events", index),
                delta,
                |chunk| combined.update(chunk),
            )?;
            if metadata["sha256"] != format!("{:x}", combined.clone().finalize()) {
                return Err(Error::InvariantViolation);
            }
        }
    }
    Ok(())
}

struct Review {
    reference: Reference,
    comparison: Comparison,
    header: Value,
    window: InitialDeadline,
    now: i64,
    trials: Vec<TrialProgress>,
    slot: usize,
    child: Option<Child>,
    supplement: Option<Value>,
    choice: Result<Mode, &'static str>,
    previous: Option<Value>,
    generation: u32,
    pending: Option<Value>,
}

impl Review {
    fn confirmation(&self) -> Result<String, Error> {
        value_digest(&json!([
            self.reference,
            self.header,
            self.comparison.preview.confirmation,
            self.slot,
            self.trials,
            self.previous.as_ref().map(value_digest).transpose()?,
            self.pending,
            self.child.as_ref().map(|child| (
                &child.header,
                &child.confirmed_checkpoint.boundaries,
                child.confirmed_checkpoint.usage.requests,
                child.confirmed_checkpoint.usage.settled,
                child.confirmed_checkpoint.usage.known,
                &child.confirmed_checkpoint.stamina_interruption,
                &child.segment.previous_result_sha256
            )),
            self.supplement,
            self.choice.ok(),
        ]))
    }

    fn preview(&self) -> Result<Value, Error> {
        let trial = self.trials.get(self.slot);
        let child = self.child.as_ref();
        let definition = &self.comparison.selection.conditions[self.slot % 2];
        let decision = match self.choice {
            Ok(kind) => json!({"kind":kind,"confirmationId":self.confirmation()?}),
            Err(reason) => json!({"kind":"blocked","reason":reason}),
        };
        let deadline = child.map_or(self.window.deadline_at_utc_ms, |child| {
            child.window.deadline_at_utc_ms
        });
        let deadline = jiff::Timestamp::from_millisecond(deadline)
            .map_err(storage)?
            .to_string();
        let remaining_requests = self
            .comparison
            .limits
            .requests()
            .saturating_sub(child.map_or(0, |child| child.confirmed_checkpoint.usage.requests));
        let remaining_tokens =
            self.comparison
                .limits
                .tokens()
                .saturating_sub(child.map_or(0, |child| {
                    child.confirmed_checkpoint.usage.known.max(0) as u64
                }));
        Ok(json!({
            "reference": self.reference, "trialId": trial.map_or(&self.reference.id, |trial| &trial.trial_id),
            "slot": trial.map(|trial| format!("{}{}",trial.condition,trial.repetition)),
            "status": shared::history_status(self.previous.as_ref().and_then(|value| value["result"]["state"].as_str())),
            "stopReason": if self.previous.as_ref().is_some_and(|value| value["result"]["state"] == "stopped") { Some("manual") } else { None },
            "progress": trial.map(|trial| json!({"normal":trial.normal_turns,"remaining":usize::from(trial.max_turns).saturating_sub(trial.normal_turns)})),
            "frozenConditions": format!("{} / {} / {}", definition.world.name, definition.place.name, self.comparison.model.profile.model_id),
            "destination": self.comparison.model.connection.url,
            "remaining": {"requests":remaining_requests,"tokens":remaining_tokens,"deadlineUtc":deadline},
            "decision":decision,
        }))
    }
}

impl SelectedEvaluation {
    async fn review_comparison_resume(
        &self,
        root: &Path,
        source: &Generation2Store,
        reference: Reference,
        read_only: bool,
    ) -> Result<Review, Error> {
        let (directory, _parent_pins) =
            RootStorage::pin_trial(root, &reference.id).map_err(storage)?;
        let header = TrialStorage::read_plan_document(
            &directory,
            "comparison-started",
            PlanDocument::Comparison,
        )
        .map_err(storage)?;
        if header["kind"] != "selectedFreshComparison"
            || header["formatVersion"] != 4
            || header["comparisonId"] != reference.id
            || header["planSha256"] != value_digest(&header["plan"])?
        {
            return Err(Error::Conflict);
        }
        let selection: ComparisonSelection =
            serde_json::from_value(header["plan"]["definition"].clone()).map_err(storage)?;
        let comparison =
            Comparison::read(source, root, selection, self.comparison_memory_allowance()).await?;
        if comparison.preview.plan != header["plan"]
            || comparison.preview.problem.is_some()
            || shared::optional(&directory, "comparison-resume-binding", 4096)?
                != Some(json!({
                    "formatVersion":1,"headerSha256":value_digest(&header)?,"confirmation":comparison.preview.confirmation,
                }))
        {
            return Err(Error::Conflict);
        }
        let (previous, generation, pending) = read_parent(&directory, &header)?;
        let now = InitialDeadline::utc_now()?;
        #[cfg(test)]
        let now = self
            .comparison_probe
            .as_ref()
            .and_then(|probe| probe.review_at_utc_ms)
            .unwrap_or(now);
        let window = InitialDeadline::from_saved(&header["window"], now)?;
        let planned = header["trials"]
            .as_array()
            .ok_or(Error::InvariantViolation)?;
        if planned.len() != comparison.limits.trials as usize {
            return Err(Error::InvariantViolation);
        }
        let mut ids = BTreeSet::from([reference.id.clone()]);
        let mut trials = Vec::with_capacity(planned.len());
        let mut high_water = pending
            .as_ref()
            .and_then(|segment| segment["atUtcMs"].as_i64())
            .or_else(|| {
                previous
                    .as_ref()
                    .and_then(|result| result["result"]["segment"]["atUtcMs"].as_i64())
            })
            .unwrap_or(window.started_at_utc_ms);
        let mut selected = None;
        let mut child = None;
        let mut supplement = None;
        let mut choice = Ok(Mode::Publish);
        for (slot, plan) in planned.iter().enumerate() {
            let condition = ["A", "B"][slot % 2];
            let repetition = (slot / 2 + 1) as u8;
            let id = shared::text(plan, "trialId")?;
            if !evaluation_id(id)
                || !ids.insert(id.into())
                || plan["condition"] != condition
                || plan["repetition"] != repetition
                || plan["maxTurns"] != comparison.selection.max_turns
                || plan["state"] != "unstarted"
                || plan["normalTurns"] != 0
                || !plan["resultSha256"].is_null()
            {
                return Err(Error::InvariantViolation);
            }
            let mut trial = TrialProgress {
                trial_id: id.into(),
                condition,
                repetition,
                state: "unstarted",
                normal_turns: 0,
                max_turns: comparison.selection.max_turns,
                result_sha256: None,
            };
            let intent = shared::optional(
                &directory,
                &format!("trial-{}-intent", slot + 1),
                START_LIMIT,
            )?;
            let handoff =
                shared::optional(&directory, &format!("trial-{}-handoff", slot + 1), 4096)?;
            if let Some(intent) = intent {
                if selected.is_some()
                    || intent["trialId"] != id
                    || intent["comparisonId"] != reference.id
                    || intent["planSha256"] != header["planSha256"]
                    || intent["condition"] != condition
                    || intent["repetition"] != repetition
                    || intent["kind"] != "selectedFreshComparisonTrial"
                    || intent["formatVersion"] != 4
                {
                    return Err(Error::InvariantViolation);
                }
                let trial_window = child_window(&intent, window, now, comparison.limits.seconds)?;
                let (child_directory, _child_pins) =
                    RootStorage::pin_trial(root, id).map_err(storage)?;
                if TrialStorage::read_document(
                    &child_directory,
                    "selected-started.json",
                    START_LIMIT,
                )
                .map_err(storage)?
                    != intent
                {
                    return Err(Error::InvariantViolation);
                }
                let history = shared::read_history(&child_directory, &intent)?;
                if let Some(latest) = &history.result {
                    verify_files(&child_directory, latest, &history)?;
                    trial.normal_turns = latest["result"]["turns"]
                        .as_array()
                        .ok_or(Error::InvariantViolation)?
                        .len();
                    trial.result_sha256 = Some(shared::result_hash(latest)?);
                    trial.state = "interrupted";
                }
                let child_proof = shared::optional(&child_directory, "comparison-handoff", 4096)?;
                if handoff.is_some() && handoff != child_proof {
                    return Err(Error::InvariantViolation);
                }
                let parent_has_reference = handoff.is_some();
                if let Some(handoff) = child_proof {
                    let latest = history.result.as_ref().ok_or(Error::InvariantViolation)?;
                    let digest = shared::result_hash(latest)?;
                    let at = handoff["atUtcMs"]
                        .as_i64()
                        .ok_or(Error::InvariantViolation)?;
                    if history.pending.is_some()
                        || handoff
                            != json!({
                                "formatVersion":1,"trialId":id,"resultSha256":digest,"atUtcMs":at,
                            })
                        || !(trial_window.started_at_utc_ms..trial_window.deadline_at_utc_ms)
                            .contains(&at)
                        || latest["result"]["completion"]["state"] != "completed"
                        || latest["result"]["completion"]["databaseReleased"] != true
                        || latest["result"]["usage"]["settled"] != true
                        || latest["result"]["usage"]["unknown"] != 0
                        || latest["result"]["usage"]["unconfirmedReportedUsage"] != 0
                        || trial.normal_turns != usize::from(trial.max_turns)
                    {
                        return Err(Error::InvariantViolation);
                    }
                    if let Some(prior) = previous
                        .as_ref()
                        .and_then(|value| value["result"]["trials"].get(slot))
                    {
                        if prior["state"] == "completed" && prior["resultSha256"] != digest {
                            return Err(Error::InvariantViolation);
                        }
                    }
                    high_water = high_water.max(at);
                    trial.state = "completed";
                    if !parent_has_reference {
                        selected = Some(slot);
                        supplement = Some(handoff);
                        choice = Ok(Mode::Publish);
                    }
                } else {
                    selected = Some(slot);
                    match self
                        .review_comparison_child(
                            &child_directory,
                            &intent,
                            trial_window,
                            &comparison,
                            slot,
                            history,
                            now,
                            read_only,
                        )
                        .await
                    {
                        Ok(review) => {
                            trial.normal_turns = review.confirmed_checkpoint.turns.len();
                            if review.rechecked_completion {
                                trial.state = "completed";
                                supplement = Some(json!({
                                    "formatVersion": 1, "trialId": id,
                                    "resultSha256": trial.result_sha256, "atUtcMs": null,
                                }));
                                choice = Ok(Mode::Publish);
                            } else {
                                choice = review
                                    .confirmed_checkpoint
                                    .choice
                                    .map_err(shared::blocked_reason);
                            }
                            child = Some(review);
                        }
                        Err(error) => choice = Err(shared::reason(error)),
                    }
                }
            } else {
                if handoff.is_some()
                    || match std::fs::symlink_metadata(root.join(id)) {
                        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
                        _ => true,
                    }
                {
                    return Err(Error::InvariantViolation);
                }
                if selected.is_none() {
                    selected = Some(slot);
                    choice = if now < window.started_at_utc_ms {
                        Err("clockUntrusted")
                    } else if now >= window.deadline_at_utc_ms {
                        Err("deadlineReached")
                    } else {
                        Ok(Mode::Resume)
                    };
                }
            }
            trials.push(trial);
        }
        if previous
            .as_ref()
            .is_some_and(|result| result["result"]["state"] == "completed")
        {
            choice = Err("alreadyComplete");
        } else if generation >= MAX_GENERATIONS {
            choice = Err("inconsistentEvidence");
        } else if choice == Ok(Mode::Resume) && now < high_water {
            choice = Err("clockUntrusted");
        }
        let slot = selected.unwrap_or(planned.len());
        if let Ok(mode) = choice {
            verify_comparison_selection(
                &trials,
                slot,
                child.as_ref(),
                supplement.is_some(),
                mode,
                window,
                now,
            )?;
        }
        Ok(Review {
            reference,
            comparison,
            header,
            window,
            now,
            trials,
            slot,
            child,
            supplement,
            choice,
            previous,
            generation,
            pending,
        })
    }

    async fn review_comparison_child(
        &self,
        directory: &Path,
        header: &Value,
        window: InitialDeadline,
        comparison: &Comparison,
        slot: usize,
        history: Published,
        now: i64,
        read_only: bool,
    ) -> Result<Child, Error> {
        let binding = shared::saved_binding(directory, header, &comparison.preview.confirmation)?;
        if history.generation >= MAX_GENERATIONS {
            return Err(Error::InvariantViolation);
        }
        let (setup, keys) = comparison.trial_setup(slot, Some(header))?;
        let base_events = file_present(directory, "public-events.jsonl")?
            || file_present(directory, "public-events.pending")?;
        let initial_publication = history.result.is_none()
            && history.pending.is_none()
            && (base_events || file_present(directory, "selected-result.pending")?);
        let event_name = if initial_publication {
            "public-events".to_owned()
        } else {
            shared::stem("public-events", history.generation + 1)
        };
        let database = TrialDatabase::pin_existing(directory, binding.database).map_err(storage)?;
        let store = database
            .reopen(
                &binding.store_id,
                &(
                    shared::text(header, "trialId")?.into(),
                    shared::text(header, "planSha256")?.into(),
                    binding.started_sha256.clone(),
                    window.started_at_utc_ms,
                    window.deadline_at_utc_ms,
                ),
                read_only,
            )
            .await?;
        let result = async {
            shared::verify_setup(&store, &setup).await?;
            let budget = RequestBudget::new(comparison.limits.per_trial, window);
            let fixture = self.uses_fixture_clock();
            let checkpoint = shared::checkpoint(
                &store,
                &setup,
                &budget,
                comparison.selection.max_turns,
                &history,
                now,
                fixture,
                true,
            )
            .await?;
            verify_projection(
                &store,
                directory,
                &keys,
                checkpoint.turns.len(),
                &history,
                initial_publication,
                Some(&event_name),
            )
            .await?;
            let completed = checkpoint.choice
                == Err(crate::local_evaluation::resume::ResumeBlocked::AlreadyComplete)
                && read_only
                && now < window.deadline_at_utc_ms
                && now >= window.started_at_utc_ms;
            if completed {
                let report = history.result.as_ref().ok_or(Error::InvariantViolation)?;
                verify_completed_db(
                    &store,
                    &budget,
                    setup.residents.len(),
                    &report["result"],
                    now,
                    fixture,
                )
                .await?;
            }
            Ok::<_, Error>((checkpoint, completed))
        }
        .await;
        let (mut checkpoint, rechecked_completion) = match result {
            Ok((checkpoint, true)) => {
                database.close_checked(store).await?;
                (checkpoint, true)
            }
            result => {
                store.resources().close().await;
                result?
            }
        };
        if checkpoint.choice == Err(crate::local_evaluation::resume::ResumeBlocked::AlreadyComplete)
        {
            checkpoint.choice =
                Err(crate::local_evaluation::resume::ResumeBlocked::HandoffUnconfirmed);
        } else if initial_publication && checkpoint.choice.is_ok() {
            checkpoint.choice = Ok(Mode::Publish);
        }
        let mode = checkpoint.choice.unwrap_or(Mode::Publish);
        let segment = match &history.pending {
            Some(segment) => segment.clone(),
            None => Segment {
                number: history.segment + u32::from(mode == Mode::Resume),
                generation: history.generation + 1,
                previous_result_sha256: history
                    .result
                    .as_ref()
                    .map(shared::result_hash)
                    .transpose()?,
                at_utc_ms: now.max(history.published_at_utc_ms),
                normal_before: checkpoint.turns.len(),
                action: mode,
            },
        };
        Ok(Child {
            header: header.clone(),
            window,
            binding,
            history,
            confirmed_checkpoint: checkpoint,
            segment,
            mode,
            initial_publication,
            rechecked_completion,
        })
    }

    pub(in crate::local_evaluation::selected) async fn preview_comparison_resume(
        &self,
        root: &Path,
        source: &Generation2Store,
        reference: Reference,
    ) -> Result<Value, Error> {
        let mut result = self
            .review_comparison_resume(root, source, reference.clone(), true)
            .await;
        if matches!(result, Err(Error::Storage))
            || result
                .as_ref()
                .is_ok_and(|review| review.choice == Err("inconsistentEvidence"))
        {
            if let Ok(_owner) = RootStorage::lock_existing(root) {
                if RootStorage::prior_comparison(root).is_ok_and(|marker| {
                    marker.is_none_or(|marker| marker["comparisonId"] == reference.id)
                }) {
                    result = self
                        .review_comparison_resume(root, source, reference.clone(), false)
                        .await;
                }
            }
        }
        match result {
            Ok(review) => review.preview(),
            Err(error) => Ok(shared::blocked_preview(&reference, shared::reason(error))),
        }
    }

    pub(in crate::local_evaluation::selected) async fn confirm_comparison_resume(
        &self,
        root: &Path,
        source: Arc<Generation2Store>,
        reference: Reference,
        confirmation: &str,
        mode: Mode,
        unmetered: bool,
    ) -> Result<(), &'static str> {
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
        let review = self
            .review_comparison_resume(root, &source, reference, true)
            .await
            .map_err(shared::reason)?;
        let mut lifecycle = self.lifecycle.lock().unwrap();
        if lifecycle.revision != revision
            || lifecycle.suspended
            || lifecycle.closing
            || lifecycle.active()
            || review.choice? != mode
            || review.confirmation().map_err(shared::reason)? != confirmation
            || mode == Mode::Resume && Instant::now() >= review.window.deadline
        {
            return Err("EvaluationConfirmationChanged");
        }
        let id = review.reference.id;
        let manifest_sha = value_digest(&review.header).map_err(shared::reason)?;
        let stamp = owner
            .resume_comparison(&json!({
                "formatVersion":1,"comparisonId":id,"manifestSha256":manifest_sha,
            }))
            .map_err(|_| "EvaluationComparisonUnresolved")?;
        let generation = review.generation + 1;
        let parent_segment = match review.pending {
            Some(segment) => segment,
            None => {
                let segment = json!({"generation":generation,
                    "previousResultSha256":review.previous.as_ref().map(value_digest).transpose().map_err(shared::reason)?,
                    "atUtcMs":review.now.max(review.previous.as_ref().and_then(|value| {
                        value["result"]["segment"]["atUtcMs"].as_i64()
                    }).unwrap_or(review.window.started_at_utc_ms)),
                });
                files
                    .publish_recovered(&shared::stem("comparison-resume", generation), &segment)
                    .map_err(|_| "EvaluationStorageUnavailable")?;
                segment
            }
        };
        let supplement_only = review.supplement.is_some();
        if let Some(proof) = &review.supplement {
            if proof["atUtcMs"].is_null() {
                let child = review
                    .child
                    .as_ref()
                    .ok_or("EvaluationConfirmationChanged")?;
                let trial = &review.trials[review.slot];
                record_handoff(
                    &files,
                    &owner,
                    review.slot,
                    trial,
                    trial
                        .result_sha256
                        .as_deref()
                        .ok_or("EvaluationConfirmationChanged")?,
                    child.window,
                    false,
                )
                .map_err(shared::reason)?;
            } else {
                files
                    .publish_recovered(&format!("trial-{}-handoff", review.slot + 1), proof)
                    .map_err(|_| "EvaluationStorageUnavailable")?;
            }
        }
        let view = ComparisonRun {
            comparison_id: id.clone(),
            stop_reason: None,
            state: "running",
            directory: files.directory.display().to_string(),
            result_path: None,
            trials: review.trials,
        };
        let (stop, requested) = watch::channel(false);
        lifecycle.current = Some(ActiveRun {
            view: SelectedRun {
                trial_id: id,
                stop_reason: None,
                state: "running",
                max_turns: review.comparison.selection.max_turns,
                turns: vec![],
                result_path: None,
                directory: view.directory.clone(),
            },
            stop,
            interrupted: false,
            comparison: Some(view),
        });
        let continuation = Continuation {
            slot: review.slot,
            child: review.child,
            result_name: shared::stem("comparison-result", generation),
            parent_segment,
            publication_only: mode == Mode::Publish,
            supplement_only,
        };
        let service = self.clone();
        tokio::spawn(async move {
            Box::pin(service.run_comparison(
                source,
                files,
                owner,
                stamp,
                review.comparison,
                review.window,
                review.header,
                requested,
                Some(continuation),
            ))
            .await;
        });
        Ok(())
    }
}

fn verify_comparison_selection(
    trials: &[TrialProgress],
    slot: usize,
    child: Option<&Child>,
    supplement: bool,
    mode: Mode,
    window: InitialDeadline,
    now: i64,
) -> Result<(), Error> {
    use crate::local_evaluation::resume::{
        comparison_action, ComparisonAction, ComparisonSlot, GenerationWindow, NormalBoundary,
        TrialAction,
    };
    let mut states: Vec<_> = trials
        .iter()
        .map(|trial| {
            if trial.state == "completed" {
                ComparisonSlot::HandedOff(trial)
            } else {
                ComparisonSlot::Unstarted(Ok(()))
            }
        })
        .collect();
    if supplement {
        states[slot] = ComparisonSlot::ParentReferenceMissing(&trials[slot]);
    } else if let Some(child) = child {
        let checkpoint = &child.confirmed_checkpoint;
        let last = checkpoint
            .boundaries
            .as_array()
            .and_then(|rows| rows.last());
        let boundary = NormalBoundary {
            count: checkpoint.turns.len() as u32,
            last_turn_id: last.and_then(|row| row["turnId"].as_str()),
            last_native_number: last.and_then(|row| row["nativeNumber"].as_u64()),
        };
        let action = if mode == Mode::Publish {
            TrialAction::PublishResult(boundary)
        } else {
            let remaining_ms = u64::try_from(child.window.deadline_at_utc_ms - now)
                .ok()
                .and_then(std::num::NonZeroU64::new)
                .ok_or(Error::BudgetInsufficient)?;
            TrialAction::Continue {
                boundary,
                remaining_ms,
                preparation: checkpoint.preparation,
                remaining_turns: u32::from(trials[slot].max_turns) - boundary.count,
            }
        };
        states[slot] = ComparisonSlot::Reconciled(action);
    }
    let checked = comparison_action(
        &states,
        GenerationWindow {
            deadline_utc_ms: window.deadline_at_utc_ms as u64,
            capacity_available: true,
        },
        u64::try_from(now).ok(),
    );
    match checked.next {
        Ok(ComparisonAction::Complete) if slot == trials.len() => Ok(()),
        Ok(ComparisonAction::PublishParentReference {
            slot: actual,
            child,
        }) if supplement
            && actual == slot
            && mode == Mode::Publish
            && std::ptr::eq(child, &trials[slot]) =>
        {
            Ok(())
        }
        Ok(
            ComparisonAction::ForTrial { slot: actual, .. }
            | ComparisonAction::StartFresh { slot: actual, .. },
        ) if actual == slot && checked.handed_off.len() == slot => Ok(()),
        _ => Err(Error::InvariantViolation),
    }
}

fn file_present(directory: &Path, name: &str) -> Result<bool, Error> {
    match std::fs::symlink_metadata(directory.join(name)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(storage(error)),
    }
}

async fn verify_projection(
    store: &Generation2Store,
    directory: &Path,
    keys: &BTreeMap<String, String>,
    observed: usize,
    history: &Published,
    initial_publication: bool,
    next_events: Option<&str>,
) -> Result<(), Error> {
    let prior = history.result.as_ref().map(|value| &value["result"]);
    let (_, projected) = result::verify_db_events(store, keys, observed, prior).await?;
    if let Some(name) = next_events {
        if file_present(directory, &format!("{name}.jsonl"))? {
            if !initial_publication && history.pending.is_none() {
                return Err(Error::InvariantViolation);
            }
            let metadata = if initial_publication {
                &projected
            } else {
                &projected["delta"]
            };
            result::verify_event_file(directory, name, metadata)?;
        }
    }
    Ok(())
}

async fn verify_completed_db(
    store: &Generation2Store,
    budget: &RequestBudget,
    residents: usize,
    saved: &Value,
    now: i64,
    fixture_clock: bool,
) -> Result<(), Error> {
    let (water, clock_review, unfinished): (Option<i64>, Option<String>, bool) = sqlx::query_as(
        "SELECT high_water_ms,review,
         EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)
         OR EXISTS(SELECT 1 FROM memory_jobs WHERE status NOT IN ('Committed','Superseded'))
         FROM resource_clock WHERE singleton=1",
    )
    .fetch_one(&store.resources().pool)
    .await
    .map_err(storage)?;
    if unfinished
        || clock_review.is_some()
        || (!fixture_clock && water.is_some_and(|water| water > now))
    {
        return Err(Error::InvariantViolation);
    }
    let (usage, evidence, boundaries) = evidence::report(store, budget, residents).await?;
    if !usage.settled
        || usage.unknown != 0
        || usage.unreported != 0
        || usage.overran
        || usage.known as u64 > budget.allowance()
        || saved["completion"]["databaseReleased"] != true
        || saved["completion"]["missing"] != 0
        || saved["normalBoundary"] != boundaries
        || saved["retryEvidence"] != evidence
        || saved["usage"]
            != json!({
                "requests":usage.requests,"knownTokens":usage.known,"unknown":0,
                "unconfirmedReportedUsage":0,"settled":true,
            })
    {
        return Err(Error::InvariantViolation);
    }
    Ok(())
}

pub(in crate::local_evaluation::selected) fn history_summary(
    root: &Path,
    directory: &Path,
    header: &Value,
) -> Result<(&'static str, Option<u32>), Error> {
    let (last, generation, pending) = read_parent(directory, header)?;
    let Some(last) = last else {
        return Ok((
            if pending.is_some() {
                "interrupted"
            } else {
                "unconfirmed"
            },
            None,
        ));
    };
    let collection = directory;
    let tracked = shared::optional(collection, "comparison-resume-binding", 4096)?.is_some();
    let outcome = &last["result"];
    let state = shared::text(outcome, "state")?;
    let trials = outcome["trials"]
        .as_array()
        .ok_or(Error::InvariantViolation)?;
    if state == "completed"
        && (outcome["resolved"] != true || trials.iter().any(|trial| trial["state"] != "completed"))
    {
        return Err(Error::InvariantViolation);
    }
    for (position, trial) in trials.iter().enumerate() {
        let id = shared::text(trial, "trialId")?;
        if trial["resultSha256"].is_null() {
            if trial["state"] == "completed" {
                return Err(Error::InvariantViolation);
            }
            continue;
        }
        let (directory, _pins) = RootStorage::pin_trial(root, id).map_err(storage)?;
        let child = shared::optional(&directory, "selected-started", START_LIMIT)?
            .ok_or(Error::InvariantViolation)?;
        if child["trialId"] != id
            || child["comparisonId"] != header["comparisonId"]
            || child["planSha256"] != header["planSha256"]
        {
            return Err(Error::InvariantViolation);
        }
        let history = shared::read_history(&directory, &child)?;
        let latest = history.result.as_ref().ok_or(Error::InvariantViolation)?;
        if pending.is_none()
            && (history.pending.is_some() || shared::result_hash(latest)? != trial["resultSha256"])
        {
            return Err(Error::InvariantViolation);
        }
        verify_files(&directory, latest, &history)?;
        if state == "completed" && tracked {
            let proof = shared::optional(&directory, "comparison-handoff", 4096)?
                .ok_or(Error::InvariantViolation)?;
            let at = proof["atUtcMs"].as_i64().ok_or(Error::InvariantViolation)?;
            let before = child["window"]["startedAtUtcMs"]
                .as_i64()
                .ok_or(Error::InvariantViolation)?;
            let deadline = child["window"]["deadlineAtUtcMs"]
                .as_i64()
                .ok_or(Error::InvariantViolation)?;
            if !(before..deadline).contains(&at)
                || proof["trialId"] != id
                || proof["resultSha256"] != trial["resultSha256"]
                || latest["result"]["completion"]["state"] != "completed"
                || latest["result"]["completion"]["normal"] != trial["maxTurns"]
                || shared::optional(collection, &format!("trial-{}-handoff", position + 1), 4096)?
                    != Some(proof)
            {
                return Err(Error::InvariantViolation);
            }
        }
    }
    Ok((
        if pending.is_some() {
            "interrupted"
        } else {
            shared::history_status(Some(state))
        },
        Some(generation),
    ))
}
