use super::*;
use crate::catalog::{AgentDto, PlaceDto, WorldDto};
#[cfg(test)]
use accounting::handoff_settled;
use plan::FrozenModel;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    time::Instant,
};

#[path = "multi_result.rs"]
pub(super) mod result;

fn storage(_: impl std::error::Error) -> Error {
    Error::Storage
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ComparisonSelection {
    format_version: u8,
    conditions: [Condition; 2],
    differences: Vec<ChangedDefinition>,
    residents: [Resident; 3],
    profile_id: String,
    repetitions: u8,
    max_turns: u16,
    turn_interval_seconds: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Condition {
    world: TextDefinition,
    place: TextDefinition,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TextDefinition {
    name: String,
    markdown: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum ChangedDefinition {
    World,
    Place,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Resident {
    resident_key: String,
    soul: TextDefinition,
}

impl TextDefinition {
    fn validate(&self) -> Result<(), Error> {
        if self.markdown.trim().is_empty() || self.markdown.len() > 16 * 1024 {
            return Err(Error::InvalidInput);
        }
        mederium_domain::configuration::Definition {
            name: self.name.clone(),
            markdown: self.markdown.clone(),
            revision: 0,
        }
        .validate()
    }
}

impl ComparisonSelection {
    fn validate(&self) -> Result<(), Error> {
        let [a, b] = &self.conditions;
        let effective = [
            (ChangedDefinition::World, a.world != b.world),
            (ChangedDefinition::Place, a.place != b.place),
        ]
        .into_iter()
        .filter_map(|(field, changed)| changed.then_some(field))
        .collect::<BTreeSet<_>>();
        let declared: BTreeSet<_> = self.differences.iter().copied().collect();
        if self.format_version != 1
            || declared.is_empty()
            || declared.len() != self.differences.len()
            || effective != declared
        {
            return Err(Error::InvalidInput);
        }
        let mut keys = BTreeSet::new();
        for resident in &self.residents {
            let key = &resident.resident_key;
            if key.is_empty()
                || key.len() > 32
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                || !keys.insert(key)
            {
                return Err(Error::InvalidInput);
            }
            resident.soul.validate()?;
        }
        for condition in &self.conditions {
            condition.world.validate()?;
            condition.place.validate()?;
        }
        Ok(())
    }
}

struct Comparison {
    selection: ComparisonSelection,
    model: FrozenModel,
    limits: ComparisonLimits,
    preview: Preview,
}

impl Comparison {
    async fn read(
        store: &Generation2Store,
        root: &Path,
        selection: ComparisonSelection,
        memory_requests: u32,
    ) -> Result<Self, Error> {
        selection.validate()?;
        let model = FrozenModel::read(store, &selection.profile_id).await?;
        let limits = ComparisonLimits::new(
            selection.max_turns,
            selection.repetitions,
            model.profile.context_limit,
            selection.turn_interval_seconds,
            model.generation_timeout,
            memory_requests,
        )?;
        let definitions = serde_json::to_value(&selection).map_err(storage)?;
        let definition_id = value_digest(&definitions)?;
        let order: Vec<Value> = (1..=selection.repetitions)
            .flat_map(|repetition| {
                ["A", "B"]
                    .map(|condition| json!({"condition": condition, "repetition": repetition}))
            })
            .collect();
        let problem = comparison_problem(&model);
        let settings: crate::resource_model::TokenModelSetting =
            serde_json::from_str(&model.token_model.3).map_err(storage)?;
        let plan = json!({
            "definitionId": definition_id, "definition": definitions, "model": model.plan,
            "reasoning": {
                "decision": settings.reasoning.mode_for(crate::resource_ledger::TokenPurpose::Decision),
                "utterance": settings.reasoning.mode_for(crate::resource_ledger::TokenPurpose::Utterance),
                "summary": settings.reasoning.mode_for(crate::resource_ledger::TokenPurpose::Summary),
            },
            "promptVersions": {
                "decision": crate::resource_decision_contract::DECISION_VERSION,
                "utterance": crate::resource_decision_contract::UTTERANCE_VERSION,
                "decisionCorrection": crate::resource_payload::DECISION_CORRECTION_VERSION,
                "memoryTraits": crate::memory_trait_contract::VERSION,
                "memoryAssessment": crate::memory::h1::VERSION,
                "summary": crate::memory::payload::SUMMARY_VERSION,
            },
            "measurementMethod": if model.local_count { Some("LocalApproximation") } else { None },
            "order": order, "costCeiling": if problem.is_none() { Some(0) } else { None },
            "retryPolicy": limits.per_trial.policy(),
            "perTrial": {
                "preparationRequests": limits.preparation, "turnRequests": limits.turns,
                "memoryRequests": limits.memory, "requests": limits.requests(),
                "tokens": limits.tokens(), "deadlineSeconds": limits.seconds,
            },
            "total": {
                "trials": limits.trials, "requests": limits.trials * limits.requests(),
                "tokens": limits.total_tokens(), "deadlineSeconds": limits.total_seconds(),
            },
            "publicScope": ["UtterancePublished","ActivityChanged","AgentJoined","AgentLeft","SilenceRecorded"],
        });
        if serde_json::to_vec(&plan).map_err(storage)?.len() > 120 * 1024 {
            return Err(Error::InvalidInput);
        }
        let confirmation =
            value_digest(&json!({"plan": plan, "modelConfirmation": model.confirmation}))?;
        Ok(Self {
            selection,
            model,
            limits,
            preview: Preview {
                plan,
                confirmation,
                problem,
                storage_root: root.display().to_string(),
                data_scope: [
                    "各住人の持続力・記憶特性評価に本人のSOUL",
                    "判断・発話に条件別WORLD・PLACE、本人のSOULと試行内の経験",
                    "記憶整理に試行内の記憶素材",
                ],
            },
        })
    }

    fn frozen_trial(&self, slot: usize) -> (TrialSetup, BTreeMap<String, String>) {
        let condition = &self.selection.conditions[slot % 2];
        let world_id = Uuid::new_v4().to_string();
        let world = WorldDto {
            id: world_id.clone(),
            revision: 0,
            name: condition.world.name.clone(),
            markdown: condition.world.markdown.clone(),
            interval_seconds: self.selection.turn_interval_seconds,
        };
        let place = PlaceDto {
            id: Uuid::new_v4().to_string(),
            world_id: world_id.clone(),
            revision: 0,
            name: condition.place.name.clone(),
            markdown: condition.place.markdown.clone(),
        };
        let mut keys = BTreeMap::new();
        let residents = self
            .selection
            .residents
            .iter()
            .map(|resident| {
                let id = Uuid::new_v4().to_string();
                keys.insert(id.clone(), resident.resident_key.clone());
                AgentDto {
                    id,
                    world_id: world_id.clone(),
                    revision: 0,
                    name: resident.soul.name.clone(),
                    markdown: resident.soul.markdown.clone(),
                    icon_data_url: None,
                    model_profile_id: None,
                }
            })
            .collect();
        (
            TrialSetup {
                world,
                place,
                residents,
                model: self.model.clone(),
                tokens: self.limits.tokens(),
            },
            keys,
        )
    }
}

fn comparison_problem(model: &FrozenModel) -> Option<&'static str> {
    model.problem.or(if !model.local_count {
        Some("EvaluationLocalCountingRequired")
    } else if !model.profile.count_towards_world_budget {
        Some("EvaluationWorldBudgetRequired")
    } else {
        None
    })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComparisonRun {
    #[serde(skip_serializing_if = "Option::is_none")]
    stop_reason: Option<&'static str>,
    comparison_id: String,
    pub(super) state: &'static str,
    directory: String,
    result_path: Option<String>,
    trials: Vec<TrialProgress>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TrialProgress {
    trial_id: String,
    condition: &'static str,
    repetition: u8,
    state: &'static str,
    normal_turns: usize,
    max_turns: u16,
    result_sha256: Option<String>,
}

impl ComparisonRun {
    pub(super) fn record_normal(&mut self, normal_turns: usize) {
        if let Some(trial) = self
            .trials
            .iter_mut()
            .find(|trial| trial.state == "running")
        {
            trial.normal_turns = normal_turns;
        }
    }
}

impl SelectedEvaluation {
    fn comparison_memory_allowance(&self) -> u32 {
        #[cfg(test)]
        if let Some(memory) = self
            .comparison_probe
            .as_ref()
            .and_then(|probe| probe.memory_allowance)
        {
            return memory;
        }
        MEMORY_REQUESTS
    }

    pub(in crate::local_evaluation) async fn preview_comparison(
        &self,
        store: &Generation2Store,
        root: &Path,
        selection: ComparisonSelection,
    ) -> Result<Preview, Error> {
        Ok(
            Comparison::read(store, root, selection, self.comparison_memory_allowance())
                .await?
                .preview,
        )
    }

    pub(in crate::local_evaluation) fn comparison_status(
        &self,
        root: &Path,
    ) -> Result<Option<ComparisonRun>, Error> {
        let current = self
            .lifecycle
            .lock()
            .unwrap()
            .current
            .as_ref()
            .and_then(|run| run.comparison.clone());
        if current.is_some() {
            return Ok(current);
        }
        let Some(stamp) =
            super::super::storage::RootStorage::prior_comparison(root).map_err(storage)?
        else {
            return Ok(None);
        };
        let id = stamp["comparisonId"].as_str().ok_or(Error::Storage)?;
        if stamp["formatVersion"] != 1
            || !Uuid::parse_str(id).is_ok_and(|parsed| parsed.to_string() == id && !parsed.is_nil())
        {
            return Err(Error::Storage);
        }
        let directory = root.join(id);
        let manifest = super::super::storage::RootStorage::read_comparison_started(root, id)
            .map_err(storage)?;
        if manifest["comparisonId"] != id || stamp["manifestSha256"] != value_digest(&manifest)? {
            return Err(Error::Storage);
        }
        let planned = manifest["trials"]
            .as_array()
            .filter(|rows| matches!(rows.len(), 2 | 4))
            .ok_or(Error::Storage)?;
        let mut trials = Vec::with_capacity(planned.len());
        for (slot, trial) in planned.iter().enumerate() {
            let condition = ["A", "B"][slot % 2];
            let repetition = (slot / 2 + 1) as u8;
            let trial_id = trial["trialId"].as_str().ok_or(Error::Storage)?;
            if !Uuid::parse_str(trial_id)
                .is_ok_and(|parsed| parsed.to_string() == trial_id && !parsed.is_nil())
                || trial["condition"] != condition
                || trial["repetition"] != repetition
            {
                return Err(Error::Storage);
            }
            let max_turns = trial["maxTurns"]
                .as_u64()
                .filter(|n| (1..=100).contains(n))
                .ok_or(Error::Storage)? as u16;
            let intent = directory.join(format!("trial-{}-intent.json", slot + 1));
            let state = match std::fs::symlink_metadata(intent) {
                Ok(_) => "unconfirmed",
                Err(error) if error.kind() == io::ErrorKind::NotFound => "unstarted",
                Err(_) => return Err(Error::Storage),
            };
            trials.push(TrialProgress {
                trial_id: trial_id.into(),
                condition,
                repetition,
                state,
                normal_turns: 0,
                max_turns,
                result_sha256: None,
            });
        }
        Ok(Some(ComparisonRun {
            comparison_id: id.into(),
            stop_reason: None,
            state: "unconfirmed",
            directory: directory.display().to_string(),
            result_path: None,
            trials,
        }))
    }

    pub(in crate::local_evaluation) fn stop_comparison(&self) -> Option<ComparisonRun> {
        let mut lifecycle = self.lifecycle.lock().unwrap();
        if lifecycle.current.as_ref()?.comparison.is_none() {
            return None;
        }
        lifecycle.stop(false);
        lifecycle.current.as_ref()?.comparison.clone()
    }

    pub(in crate::local_evaluation) async fn start_comparison(
        &self,
        source: Arc<Generation2Store>,
        root: &Path,
        selection: ComparisonSelection,
        confirmation: &str,
        confirmed_unmetered: bool,
    ) -> Result<ComparisonRun, &'static str> {
        use super::super::storage::RootStorage;
        let comparison =
            Comparison::read(&source, root, selection, self.comparison_memory_allowance())
                .await
                .map_err(|_| "EvaluationSettingsUnavailable")?;
        if confirmation != comparison.preview.confirmation {
            return Err("EvaluationConfirmationChanged");
        }
        if let Some(problem) = comparison.preview.problem {
            return Err(problem);
        }
        if !confirmed_unmetered {
            return Err("EvaluationCostConfirmationRequired");
        }
        let mut lifecycle = self.lifecycle.lock().unwrap();
        if lifecycle.closing || lifecycle.suspended {
            return Err("EvaluationUnavailable");
        }
        if lifecycle.active() {
            return Err("EvaluationAlreadyRunning");
        }
        let id = Uuid::new_v4().to_string();
        if !database_path_fits(root, &id) {
            return Err("EvaluationStorageUnavailable");
        }
        let owner = RootStorage::lock(root).map_err(|error| {
            if error.kind() == io::ErrorKind::WouldBlock {
                "EvaluationAlreadyRunning"
            } else {
                "EvaluationStorageUnavailable"
            }
        })?;
        owner.check_comparison().map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                "EvaluationComparisonUnresolved"
            } else {
                "EvaluationStorageUnavailable"
            }
        })?;
        let files = owner
            .trial(&id)
            .map_err(|_| "EvaluationStorageUnavailable")?;
        let trials: Vec<_> = (1..=comparison.selection.repetitions)
            .flat_map(|repetition| {
                ["A", "B"].map(move |condition| TrialProgress {
                    trial_id: Uuid::new_v4().to_string(),
                    condition,
                    repetition,
                    state: "unstarted",
                    normal_turns: 0,
                    max_turns: comparison.selection.max_turns,
                    result_sha256: None,
                })
            })
            .collect();
        let view = ComparisonRun {
            comparison_id: id.clone(),
            stop_reason: None,
            state: "running",
            directory: files.directory.display().to_string(),
            result_path: None,
            trials,
        };
        let window = InitialDeadline::now(Duration::from_secs(comparison.limits.total_seconds()))
            .map_err(|_| "EvaluationUnavailable")?;
        let header = json!({
            "kind": "selectedFreshComparison", "formatVersion": 4, "comparisonId": id, "window": window,
            "producer": {
                "name": "mederium-native", "version": env!("CARGO_PKG_VERSION"),
                "os": std::env::consts::OS, "architecture": std::env::consts::ARCH,
                "appShell": cfg!(feature = "app-shell"), "schema": crate::resource_ledger::SCHEMAS.len(),
                "sourceSha": option_env!("MEDERIUM_EVALUATION_REVISION").filter(|revision| !revision.is_empty()),
            },
            "plan": comparison.preview.plan, "planSha256": value_digest(&comparison.preview.plan)
                .map_err(|_| "EvaluationStorageUnavailable")?,
            "trials": view.trials,
        });
        let manifest_sha = result::publish_checked(&files, "comparison-started", &header)
            .map_err(|_| "EvaluationStorageUnavailable")?;
        window
            .publish(&files, &id, &manifest_sha)
            .map_err(|_| "EvaluationStorageUnavailable")?;
        let stamp = owner
            .mark_comparison(
                &json!({"formatVersion": 1, "comparisonId": id, "manifestSha256": manifest_sha}),
            )
            .map_err(|_| "EvaluationStorageUnavailable")?;
        let (stop, requested) = watch::channel(false);
        lifecycle.current = Some(ActiveRun {
            view: SelectedRun {
                trial_id: id,
                stop_reason: None,
                state: "running",
                max_turns: comparison.selection.max_turns,
                turns: vec![],
                result_path: None,
                directory: view.directory.clone(),
            },
            stop,
            interrupted: false,
            comparison: Some(view.clone()),
        });
        let service = self.clone();
        tokio::spawn(async move {
            Box::pin(service.run_comparison(
                source, files, owner, stamp, comparison, window, header, requested,
            ))
            .await;
        });
        Ok(view)
    }

    async fn run_comparison(
        &self,
        source: Arc<Generation2Store>,
        files: TrialStorage,
        owner: Arc<super::super::storage::RootStorage>,
        stamp: super::super::storage::OpenComparison,
        comparison: Comparison,
        window: InitialDeadline,
        mut header: Value,
        stop: watch::Receiver<bool>,
    ) {
        let mut finish = "completed";
        let mut resolved = true;
        let mut terminal_reason = None;
        let mut previous_deadline = None;
        for slot in 0..comparison.limits.trials as usize {
            let current = FrozenModel::read(&source, &comparison.model.profile.id).await;
            if !current.is_ok_and(|model| {
                comparison_problem(&model).is_none()
                    && model.confirmation == comparison.model.confirmation
            }) {
                finish = "interrupted";
                break;
            }
            let duration = Duration::from_secs(comparison.limits.seconds);
            #[cfg(test)]
            let duration = self.duration_override.unwrap_or(duration).min(duration);
            let trial_window = match window.child(Instant::now(), duration) {
                Ok(window) => window,
                Err(Error::BudgetInsufficient) => {
                    finish = "budget";
                    break;
                }
                Err(_) => {
                    finish = "interrupted";
                    break;
                }
            };
            let (frozen, keys) = comparison.frozen_trial(slot);
            let trial_deadline = trial_window.deadline;
            let scope = {
                // Stop and power notifications share this lock with child DB creation.
                let mut lifecycle = self.lifecycle.lock().unwrap();
                let run = lifecycle.current.as_mut().unwrap();
                let now = Instant::now();
                if now >= trial_deadline || previous_deadline.is_some_and(|prior| now >= prior) {
                    finish = "budget";
                    break;
                }
                if *stop.borrow() {
                    finish = if run.interrupted {
                        "interrupted"
                    } else {
                        "stopped"
                    };
                    break;
                }
                let comparison_run = run.comparison.as_mut().unwrap();
                let comparison_id = &comparison_run.comparison_id;
                let trial = &mut comparison_run.trials[slot];
                let child_header = json!({
                    "kind": "selectedFreshComparisonTrial","formatVersion": 4, "comparisonId": comparison_id, "window": trial_window,
                    "trialId": trial.trial_id, "condition": trial.condition, "repetition": trial.repetition,
                    "planSha256": header["planSha256"], "worldId": frozen.world.id, "placeId": frozen.place.id,
                    "residentKeys": keys,
                });
                trial.state = "running";
                result::publish_checked(
                    &files,
                    &format!("trial-{}-intent", slot + 1),
                    &child_header,
                )
                .and_then(|_| owner.trial(&trial.trial_id).map_err(storage))
                .and_then(|child| {
                    let started_sha =
                        result::publish_checked(&child, "selected-started", &child_header)?;
                    trial_window.publish(&child, &trial.trial_id, &started_sha)?;
                    let db = child.allocate_database().map_err(storage)?;
                    Ok((child, db, child_header))
                })
            };
            let outcome = match scope {
                Ok((child, db, child_header)) => {
                    let budget = RequestBudget::new(comparison.limits.per_trial, trial_window)
                        .bind_comparison(source.clone(), &comparison.model, stop.clone());
                    #[cfg(test)]
                    let budget = budget.with_mock_retry_clock(self.fixture_ports);
                    Box::pin(self.run_comparison_trial(
                        child,
                        db,
                        child_header,
                        frozen,
                        budget,
                        comparison.selection.max_turns,
                        &keys,
                        stop.clone(),
                    ))
                    .await
                }
                Err(_) => ("storageFailed", 0, None, false, None),
            };
            let mut lifecycle = self.lifecycle.lock().unwrap();
            let run = lifecycle.current.as_mut().unwrap();
            let trial = &mut run.comparison.as_mut().unwrap().trials[slot];
            let (state, normal, digest, settled, reason) = outcome;
            trial.state = state;
            trial.normal_turns = normal;
            trial.result_sha256 = digest;
            resolved = settled;
            let expired = Instant::now() >= trial_deadline;
            if trial.state != "completed" || *stop.borrow() || !resolved || expired {
                finish = match (trial.state, *stop.borrow(), run.interrupted) {
                    ("completed" | "stopped", true, true) => "interrupted",
                    ("completed", true, false) => "stopped",
                    ("completed", false, _) if expired => "budget",
                    (state, _, _) => state,
                };
                if finish == state && finish != "completed" {
                    terminal_reason = reason;
                }
                break;
            }
            previous_deadline = Some(trial_deadline);
        }
        let mut lifecycle = self.lifecycle.lock().unwrap();
        let run = lifecycle.current.as_mut().unwrap();
        let view = run.comparison.as_mut().unwrap();
        if finish == "completed" && *stop.borrow() {
            finish = if run.interrupted {
                "interrupted"
            } else {
                "stopped"
            };
        }
        header["result"] = json!({"state": finish, "resolved": resolved, "trials": view.trials});
        let published = result::publish_checked(&files, "comparison-result", &header);
        let cleared = if published.is_ok() && resolved {
            stamp.clear()
        } else {
            drop(stamp);
            Ok(())
        };
        if published.is_err() || cleared.is_err() {
            finish = "storageFailed";
        } else {
            view.result_path = Some(
                files
                    .directory
                    .join("comparison-result.json")
                    .display()
                    .to_string(),
            );
        }
        view.state = finish;
        view.stop_reason = terminal_reason;
        run.view.state = finish;
        drop(files);
        drop(owner);
        self.idle.notify_waiters();
    }

    async fn run_comparison_trial(
        &self,
        child: TrialStorage,
        db: super::super::storage::TrialDatabase,
        mut header: Value,
        frozen: TrialSetup,
        budget: RequestBudget,
        target: u16,
        keys: &BTreeMap<String, String>,
        stop: watch::Receiver<bool>,
    ) -> (
        &'static str,
        usize,
        Option<String>,
        bool,
        Option<&'static str>,
    ) {
        let Ok(store) = db.open().await else {
            return ("storageFailed", 0, None, false, None);
        };
        let store = Arc::new(store);
        if intake::record_window(&store, &header, budget.window)
            .await
            .is_err()
        {
            store.resources().close().await;
            return ("storageFailed", 0, None, false, None);
        }
        #[cfg(test)]
        let _held_database = match &self.comparison_probe {
            Some(probe) => probe.before_run(&store, &child.directory).await,
            None => None,
        };
        let mut turns = vec![];
        let state =
            Box::pin(self.cycle(&store, &frozen, &budget, target, stop, &mut turns, true)).await;
        let report = evidence::report(&store, &budget, frozen.residents.len()).await;
        let events = result::write_events(&store, &child, keys, turns.len()).await;
        #[cfg(test)]
        if let Some(probe) = &self.comparison_probe {
            probe.audit(&store, &child.directory).await;
        }
        let released = match Arc::try_unwrap(store) {
            Ok(store) => db.close_checked(store).await.is_ok(),
            Err(store) => {
                store.resources().close().await;
                false
            }
        };
        let (
            Ok((
                accounting::Usage {
                    requests,
                    known,
                    unknown,
                    overran,
                    settled,
                    unreported,
                },
                retry_evidence,
                normal_boundary,
            )),
            Ok((turn_rows, events)),
        ) = (report, events)
        else {
            return ("storageFailed", turns.len(), None, false, None);
        };
        if !turn_rows
            .as_array()
            .zip(normal_boundary.as_array())
            .is_some_and(|(turns, normal)| {
                turns.len() == normal.len()
                    && turns.iter().zip(normal).all(|(turn, receipt)| {
                        turn["turnId"] == receipt["turnId"] && turn["number"] == receipt["number"]
                    })
            })
        {
            return ("storageFailed", turns.len(), None, false, None);
        }
        let resolved = released && settled && unknown == 0 && unreported == 0;
        let state = if !resolved && state != "stopped" {
            "interrupted"
        } else if budget.expired()
            || budget.denied.load(Ordering::Acquire)
            || overran
            || known as u64 > budget.allowance()
        {
            "budget"
        } else {
            evidence::completion_state(state, &retry_evidence)
        };
        let reason = evidence::stop_reason(state, unknown, &retry_evidence);
        header["result"] = json!({
            "turns": turn_rows, "events": events,
            "segment": evidence::segment(), "retryEvidence": retry_evidence, "normalBoundary": normal_boundary,
            "stopReason": reason,
            "completion": {"state": state, "normal": turns.len(), "missing": usize::from(target) - turns.len(), "databaseReleased": released},
            "usage": {"requests": requests, "knownTokens": known, "unknown": unknown,
                "unconfirmedReportedUsage": unreported, "settled": settled},
        });
        let publication = child.publish("selected-result", &header).map_err(storage);
        #[cfg(test)]
        if let Some(probe) = &self.comparison_probe {
            probe.pause(tests::HandoffPhase::Published).await;
        }
        let verified = publication
            .and_then(|_| result::verify_publication(&child, "selected-result", &header))
            .and_then(|hash| {
                result::verify_public_events(&child, &header["result"]["events"])?;
                Ok(hash)
            });
        #[cfg(test)]
        if let Some(probe) = &self.comparison_probe {
            probe.pause(tests::HandoffPhase::Verified).await;
        }
        match verified {
            Ok(hash) => (state, turns.len(), Some(hash), resolved, Some(reason)),
            Err(_) => ("storageFailed", turns.len(), None, false, None),
        }
    }
}

fn database_path_fits(root: &Path, id: &str) -> bool {
    root.join(id)
        .join("generation-2/mederium.db-journal")
        .as_os_str()
        .encode_wide()
        .count()
        <= 259
}

const MEMORY_REQUESTS: u32 = 128;

struct ComparisonLimits {
    preparation: u32,
    turns: u32,
    memory: u32,
    trials: u32,
    per_trial: TrialLimits,
    seconds: u64,
}

impl ComparisonLimits {
    fn new(
        turns: u16,
        repetitions: u8,
        context: u32,
        interval: u32,
        timeout: u16,
        memory_requests: u32,
    ) -> Result<Self, Error> {
        if !(1..=100).contains(&turns)
            || !(1..=2).contains(&repetitions)
            || !(1..=86_400).contains(&interval)
            || !(120..=600).contains(&timeout)
            || context == 0
            || memory_requests > MEMORY_REQUESTS
        {
            return Err(Error::InvalidInput);
        }
        let per_trial = TrialLimits::comparison(turns, context, memory_requests)?;
        Ok(Self {
            preparation: 24,
            turns: u32::from(turns) * 16,
            memory: memory_requests * 4,
            trials: 2 * u32::from(repetitions),
            per_trial,
            seconds: per_trial.seconds(turns, interval, timeout),
        })
    }

    fn requests(&self) -> u32 {
        self.per_trial.requests()
    }

    fn tokens(&self) -> u64 {
        self.per_trial.tokens()
    }

    fn total_tokens(&self) -> u64 {
        u64::from(self.trials) * self.tokens()
    }

    fn total_seconds(&self) -> u64 {
        u64::from(self.trials) * self.seconds
    }
}

#[cfg(test)]
#[path = "../../tests/support/multi_fresh.rs"]
pub(crate) mod tests;
