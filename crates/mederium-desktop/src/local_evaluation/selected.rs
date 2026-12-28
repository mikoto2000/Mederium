//! The normal product's selected-definition evaluation. The fixed fixture keeps its own result format.
#[path = "selected_accounting.rs"]
pub(crate) mod accounting;
#[path = "selected_public_evidence.rs"]
mod evidence;
#[path = "selected_initial_deadline.rs"]
mod initial_deadline;
#[path = "selected_intake.rs"]
pub(crate) mod intake;
#[path = "selected_limits.rs"]
mod limits;
#[path = "multi.rs"]
pub(crate) mod multi;
#[path = "selected_plan.rs"]
mod plan;
#[path = "selected_resume.rs"]
pub(crate) mod resume_service;
#[path = "selected_turn_boundary.rs"]
mod turn_boundary;
pub(crate) use plan::{RequestBudget, Selection};

use super::{definition_limits::start_problem, storage::TrialStorage};
use crate::{
    generation2::Generation2Store,
    inference_mode::InferenceMode,
    resource_driver::{selected::SelectedBackend, ResourceControl, ResourceDriver, TurnTiming},
    resource_player::PlayerWorldConfiguration,
    resource_turn_runner::ResourceTurnOutcome,
    runtime::{SystemClock, SystemRandom},
};
use initial_deadline::InitialDeadline;
use limits::TrialLimits;
use mederium_domain::Error;
use mederium_engine::{Clock, RandomSource};
use plan::{value_digest, Frozen, TrialSetup};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::{
    os::windows::ffi::OsStrExt,
    path::Path,
    sync::{atomic::Ordering, Arc, Mutex},
    time::Duration,
};
use tokio::sync::{watch, Notify};
use uuid::Uuid;

#[derive(Clone, Default)]
pub(super) struct SelectedEvaluation {
    lifecycle: Arc<Mutex<Lifecycle>>,
    idle: Arc<Notify>,
    #[cfg(any(test, feature = "local-evaluation-fixture"))]
    pub(super) wire: Option<Arc<dyn crate::transport::RawWire>>,
    #[cfg(test)]
    duration_override: Option<Duration>,
    #[cfg(test)]
    fixture_ports: bool,
    #[cfg(test)]
    pub(in crate::local_evaluation) comparison_probe: Option<Arc<multi::tests::ComparisonProbe>>,
}

#[derive(Clone)]
struct TrialClock {
    clock: SystemClock,
    #[cfg(test)]
    fixture_utc: Option<i64>,
}

impl Clock for TrialClock {
    fn monotonic_millis(&self) -> u64 {
        self.clock.monotonic_millis()
    }

    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        #[cfg(test)]
        if let Some(start) = self.fixture_utc {
            return start
                .checked_add((self.monotonic_millis() / 1000) as i64)
                .ok_or(Error::Overflow);
        }
        self.clock.accounting_utc_seconds()
    }
}

struct TrialRandom {
    #[cfg(test)]
    fixture: bool,
}

impl RandomSource for TrialRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        #[cfg(test)]
        if self.fixture {
            return Ok(1 << 32);
        }
        SystemRandom.next_u64()
    }
}

#[derive(Default)]
struct Lifecycle {
    revision: u64,
    current: Option<ActiveRun>,
    suspended: bool,
    closing: bool,
}

struct ActiveRun {
    view: SelectedRun,
    stop: watch::Sender<bool>,
    interrupted: bool,
    comparison: Option<multi::ComparisonRun>,
}

impl Lifecycle {
    fn stop(&mut self, interrupted: bool) -> Option<SelectedRun> {
        self.revision = self.revision.saturating_add(1);
        self.current.as_mut().map(|run| {
            if run.view.state == "running" {
                run.view.state = "stopping";
                run.interrupted = interrupted;
                if let Some(comparison) = &mut run.comparison {
                    comparison.state = "stopping";
                }
                run.stop.send_replace(true);
            }
            run.view.clone()
        })
    }

    fn active(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|run| matches!(run.view.state, "running" | "stopping"))
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SelectedRun {
    #[serde(skip_serializing_if = "Option::is_none")]
    stop_reason: Option<&'static str>,
    trial_id: String,
    state: &'static str,
    max_turns: u16,
    turns: Vec<PublicTurn>,
    result_path: Option<String>,
    directory: String,
}

#[derive(Clone, Serialize)]
struct PublicTurn {
    number: i64,
    outcome: String,
    speech: Option<String>,
    activity: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preview {
    plan: Value,
    confirmation: String,
    problem: Option<&'static str>,
    storage_root: String,
    data_scope: [&'static str; 3],
}

pub(crate) async fn preview(
    store: &Generation2Store,
    selection: &Selection,
    root: &Path,
) -> Result<Preview, Error> {
    let frozen = Frozen::read(store, selection).await?;
    Ok(Preview {
        plan: frozen.plan,
        confirmation: frozen.confirmation,
        problem: frozen.problem,
        storage_root: root.display().to_string(),
        data_scope: [
            "持続力・記憶特性の評価に選択したSOUL",
            "判断・発話にWORLD・PLACE・SOULと試行内の経験",
            "整理が必要な場合に試行内の記憶素材",
        ],
    })
}

impl SelectedEvaluation {
    fn uses_fixture_clock(&self) -> bool {
        #[cfg(test)]
        {
            self.fixture_ports
        }
        #[cfg(not(test))]
        {
            false
        }
    }

    pub(super) fn status(&self) -> Option<SelectedRun> {
        self.lifecycle
            .lock()
            .unwrap()
            .current
            .as_ref()
            .filter(|run| run.comparison.is_none())
            .map(|run| run.view.clone())
    }

    pub(super) fn stop(&self) -> Option<SelectedRun> {
        let mut lifecycle = self.lifecycle.lock().unwrap();
        if lifecycle
            .current
            .as_ref()
            .is_some_and(|run| run.comparison.is_some())
        {
            return None;
        }
        lifecycle.stop(false)
    }

    pub(super) fn notify_power(&self, suspended: bool) {
        let mut lifecycle = self.lifecycle.lock().unwrap();
        lifecycle.suspended = suspended;
        lifecycle.stop(true);
    }

    #[cfg(any(feature = "app-shell", test))]
    pub(super) fn request_shutdown(&self) {
        let mut lifecycle = self.lifecycle.lock().unwrap();
        lifecycle.closing = true;
        lifecycle.stop(true);
    }

    pub(super) async fn wait_idle(&self) {
        loop {
            let idle = self.idle.notified();
            tokio::pin!(idle);
            idle.as_mut().enable();
            if !self.lifecycle.lock().unwrap().active() {
                return;
            }
            idle.await;
        }
    }

    pub(super) async fn start(
        &self,
        source: Arc<Generation2Store>,
        root: &Path,
        selection: Selection,
        confirmation: &str,
        confirmed_unmetered: bool,
    ) -> Result<SelectedRun, String> {
        let frozen = Frozen::read(&source, &selection)
            .await
            .map_err(start_problem)?;
        if confirmation != frozen.confirmation {
            return Err("EvaluationConfirmationChanged".into());
        }
        if let Some(problem) = frozen.problem {
            return Err(problem.into());
        }
        if !confirmed_unmetered {
            return Err("EvaluationCostConfirmationRequired".into());
        }
        let mut lifecycle = self.lifecycle.lock().unwrap();
        if lifecycle.closing || lifecycle.suspended {
            return Err("EvaluationUnavailable".into());
        }
        if lifecycle.active() {
            return Err("EvaluationAlreadyRunning".into());
        }
        let trial = Uuid::new_v4().to_string();
        // The standard Win32 SQLite VFS needs room for its rollback side file.
        if root
            .join(&trial)
            .join("generation-2/mederium.db-journal")
            .as_os_str()
            .encode_wide()
            .count()
            > 259
        {
            return Err("EvaluationStorageUnavailable".into());
        }
        let storage = TrialStorage::new(root, &trial).map_err(|error| {
            if error.kind() == std::io::ErrorKind::WouldBlock {
                "EvaluationAlreadyRunning"
            } else {
                "EvaluationStorageUnavailable"
            }
        })?;
        let duration = frozen.duration;
        #[cfg(test)]
        let duration = self.duration_override.unwrap_or(duration);
        let window = InitialDeadline::now(duration).map_err(|_| "EvaluationUnavailable")?;
        let header = json!({
            "kind": "selectedFreshEvaluation", "formatVersion": 4, "trialId": trial, "window": window,
            "producer": {"name": "mederium-native", "version": env!("CARGO_PKG_VERSION")},
            "plan": frozen.plan,
            "planSha256": value_digest(&frozen.plan).map_err(|_| "EvaluationStorageUnavailable")?,
        });
        let started_sha = multi::result::publish_checked(&storage, "selected-started", &header)
            .map_err(|_| "EvaluationStorageUnavailable")?;
        window
            .publish(&storage, &trial, &started_sha)
            .map_err(|_| "EvaluationStorageUnavailable")?;
        let (stop, requested) = watch::channel(false);
        let view = SelectedRun {
            trial_id: trial,
            stop_reason: None,
            state: "running",
            max_turns: selection.max_turns,
            turns: vec![],
            result_path: None,
            directory: storage.directory.display().to_string(),
        };
        lifecycle.current = Some(ActiveRun {
            view: view.clone(),
            stop,
            interrupted: false,
            comparison: None,
        });
        let budget = RequestBudget::new(frozen.limits, window).bind(
            source,
            selection,
            frozen.confirmation.clone(),
            requested.clone(),
        );
        #[cfg(test)]
        let budget = budget.with_mock_retry_clock(self.fixture_ports);
        let service = self.clone();
        let target = view.max_turns;
        tokio::spawn(async move {
            Box::pin(service.run(storage, frozen, budget, target, header, requested)).await
        });
        Ok(view)
    }

    async fn run(
        &self,
        storage: TrialStorage,
        frozen: Frozen,
        budget: RequestBudget,
        target: u16,
        mut header: Value,
        stop: watch::Receiver<bool>,
    ) {
        let mut turns = Vec::new();
        let mut usage = Value::Null;
        let mut retry_evidence = Value::Null;
        let mut boundaries = Value::Null;
        let mut unresolved = 0;
        let state = match storage.open_database().await {
            Ok((store, database)) => {
                let store = Arc::new(store);
                let initialized = async {
                    intake::record_window(&store, &header, budget.window).await?;
                    resume_service::record_binding(
                        &storage,
                        &database,
                        &store,
                        &header,
                        &frozen.confirmation,
                    )
                    .await
                }
                .await;
                let state = if initialized.is_ok() {
                    Box::pin(self.cycle(
                        &store,
                        &frozen.setup,
                        &budget,
                        target,
                        stop,
                        &mut turns,
                        false,
                        false,
                    ))
                    .await
                } else {
                    "storageFailed"
                };
                let report = evidence::report(&store, &budget, frozen.setup.residents.len()).await;
                // Keep the directory and file handles alive until SQLite closes.
                store.resources().close().await;
                drop(store);
                drop(database);
                match report {
                    Ok((
                        accounting::Usage {
                            requests,
                            known,
                            unknown,
                            overran,
                            settled,
                            unreported,
                        },
                        facts,
                        normal,
                    )) if normal
                        .as_array()
                        .is_some_and(|rows| rows.len() == turns.len()) =>
                    {
                        retry_evidence = facts;
                        boundaries = normal;
                        unresolved = unknown;
                        usage = json!({"requests": requests, "knownTokens": known, "unknown": unknown,
                            "unconfirmedReportedUsage": unreported, "settled": settled});
                        if state == "completed" && !settled {
                            "interrupted"
                        } else if overran || known as u64 > budget.allowance() {
                            "budget"
                        } else {
                            evidence::completion_state(state, &retry_evidence)
                        }
                    }
                    _ => "storageFailed",
                }
            }
            Err(_) => "storageFailed",
        };
        let mut lifecycle = self.lifecycle.lock().unwrap();
        let run = lifecycle.current.as_mut().unwrap();
        let state = if state == "stopped" && run.interrupted {
            "interrupted"
        } else {
            state
        };
        let stop_reason = evidence::stop_reason(state, unresolved, &retry_evidence);
        let result = json!({
            "turns": turns,
            "completion": {"state": state, "normal": turns.len(), "missing": usize::from(target) - turns.len()},
            "usage": usage,
            "retryEvidence": retry_evidence, "normalBoundary": boundaries,
            "segment": evidence::segment(), "stopReason": stop_reason,
        });
        let stored = if state == "storageFailed" {
            None
        } else {
            value_digest(&result).ok().and_then(|digest| {
                header["result"] = result;
                header["resultSha256"] = json!(digest);
                multi::result::publish_checked(&storage, "selected-result", &header).ok()?;
                Some(storage.directory.join("selected-result.json"))
            })
        };
        let view = &mut run.view;
        view.state = if stored.is_some() {
            state
        } else {
            "storageFailed"
        };
        view.stop_reason = stored.as_ref().map(|_| stop_reason);
        view.result_path = stored.map(|path| path.display().to_string());
        drop(storage);
        self.idle.notify_waiters();
    }

    async fn cycle(
        &self,
        store: &Arc<Generation2Store>,
        setup: &TrialSetup,
        budget: &RequestBudget,
        target: u16,
        mut stop: watch::Receiver<bool>,
        turns: &mut Vec<PublicTurn>,
        comparison: bool,
        resumed: bool,
    ) -> &'static str {
        #[cfg(test)]
        let fixture_utc = if self.fixture_ports && resumed {
            let watermark = sqlx::query_scalar::<_, Option<i64>>(
                "SELECT high_water_ms FROM resource_clock WHERE singleton=1",
            )
            .fetch_one(&store.resources().pool)
            .await;
            match watermark {
                Ok(value) => Some(value.unwrap_or(1_800_000_000_000).saturating_add(999) / 1000),
                Err(_) => return "interrupted",
            }
        } else {
            self.fixture_ports.then_some(1_800_000_000)
        };
        let clock = TrialClock {
            clock: SystemClock::default(),
            #[cfg(test)]
            fixture_utc,
        };
        let random = TrialRandom {
            #[cfg(test)]
            fixture: self.fixture_ports,
        };
        let driver_setup = async {
            if resumed {
                return ResourceDriver::new(store.clone(), clock.clone(), random).await;
            }
            setup.install(store).await?;
            store
                .native_catalog()
                .set_inference_mode(&Uuid::new_v4().to_string(), 0, InferenceMode::Native)
                .await?;
            let driver = ResourceDriver::new(store.clone(), clock.clone(), random).await?;
            driver
                .configure_world(
                    &Uuid::new_v4().to_string(),
                    &setup.world.id,
                    0,
                    PlayerWorldConfiguration {
                        mode: "Capped".into(),
                        limit: Some(setup.tokens.to_string()),
                        cycle: "Manual".into(),
                        timezone: "UTC".into(),
                        alert_enabled: false,
                        alert_threshold: 20,
                    },
                )
                .await?;
            Ok::<_, Error>(driver)
        }
        .await;
        let Ok(driver) = driver_setup else {
            return "interrupted";
        };
        let backend = SelectedBackend {
            store,
            time: &clock,
            budget,
            #[cfg(any(test, feature = "local-evaluation-fixture"))]
            wire: self.wire.clone(),
        };
        let state = async {
            // The normal Native assessment and tick futures contain SQL and transport
            // state. Keep each operation out of the enclosing trial task's stack frame.
            if let Err(error) = Box::pin(backend.start(&driver, &setup.residents, &stop, resumed)).await {
                return terminal(error, &stop, budget);
            }
            #[cfg(test)]
            if comparison && !resumed && self.comparison_probe.as_ref().is_some_and(|probe| probe.small_memory) {
                for resident in &setup.residents {
                    crate::resource_binding::tests::set_test_short_capacity(store, &resident.id, 1).await;
                }
            }
            loop {
                if *stop.borrow() { return "stopped"; }
                if budget.expired() { return "budget"; }
                match Box::pin(driver.tick(&backend)).await {
                    Ok(Some(ResourceTurnOutcome::Completed { receipt, failure: None }))
                        if matches!(receipt.outcome.as_str(), "spoken" | "silent") => {
                        if comparison {
                            turns.push(PublicTurn {
                                number: (turns.len() + 1) as i64,
                                outcome: receipt.outcome,
                                speech: None,
                                activity: None,
                            });
                            let mut lifecycle = self.lifecycle.lock().unwrap();
                            if let Some(comparison) = lifecycle.current.as_mut().and_then(|run| run.comparison.as_mut()) {
                                comparison.record_normal(turns.len());
                            }
                        } else {
                            match public_turn(store, &receipt, turns.len() + 1).await {
                                Ok(turn) => turns.push(turn),
                                Err(_) => return "missing",
                            }
                            self.lifecycle.lock().unwrap().current.as_mut().unwrap().view.turns.clone_from(turns);
                        }
                        if turns.len() == usize::from(target) { return "completed"; }
                    }
                    Ok(Some(ResourceTurnOutcome::Completed { failure: Some(error), .. })) => {
                        return terminal(error.public_error(), &stop, budget);
                    }
                    Ok(Some(_)) => return "anomaly",
                    Ok(None) => {
                        let current = driver.status().await;
                        let Some(TurnTiming::Waiting { remaining_ms }) = current.turn_timing else {
                            return terminal(current.last_error.unwrap_or(Error::GateClosed), &stop, budget);
                        };
                        tokio::select! {
                            () = tokio::time::sleep(Duration::from_millis(remaining_ms.clamp(1, 1000))) => {},
                            _ = stop.changed() => {},
                        }
                    }
                    Err(error) => return terminal(error, &stop, budget),
                }
            }
        }.await;
        if driver.control(ResourceControl::Stop, false).await.is_err() {
            "interrupted"
        } else {
            state
        }
    }
}

fn terminal(error: Error, stop: &watch::Receiver<bool>, budget: &RequestBudget) -> &'static str {
    if *stop.borrow() {
        "stopped"
    } else if error == Error::BudgetInsufficient
        || budget.expired()
        || budget.denied.load(Ordering::Acquire)
    {
        "budget"
    } else if matches!(
        error,
        Error::TurnInterrupted
            | Error::TurnCommunicationFailed
            | Error::ConnectionTimedOut
            | Error::Storage
            | Error::Conflict
            | Error::AccountingReviewRequired
    ) {
        "interrupted"
    } else {
        "anomaly"
    }
}

async fn public_turn(
    store: &Generation2Store,
    receipt: &crate::generation2::TurnReceipt,
    expected: usize,
) -> Result<PublicTurn, Error> {
    let mut tx = store
        .resources()
        .pool
        .begin()
        .await
        .map_err(|_| Error::Storage)?;
    let rows = sqlx::query(
        "SELECT kind,payload FROM simulation_events WHERE turn_id=? AND visibility='Place'
        AND kind IN ('UtterancePublished','SilenceRecorded','ActivityChanged') ORDER BY sequence",
    )
    .bind(&receipt.turn_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| Error::Storage)?;
    let normal = turn_boundary::read_in(&mut tx).await?;
    tx.commit().await.map_err(|_| Error::Storage)?;
    if !normal.get(expected - 1).is_some_and(|record| {
        record.turn_id == receipt.turn_id
            && record.number == receipt.number
            && record.outcome == receipt.outcome
    }) {
        return Err(Error::InvariantViolation);
    }
    let mut speech = None;
    let mut activity = None;
    let mut silences = 0;
    for row in rows {
        let payload: Value =
            serde_json::from_str(row.get("payload")).map_err(|_| Error::Storage)?;
        match row.get::<&str, _>("kind") {
            "UtterancePublished" if speech.is_none() => {
                speech = Some(payload["text"].as_str().ok_or(Error::Storage)?.to_owned());
            }
            "SilenceRecorded" => silences += 1,
            "ActivityChanged" if activity.is_none() => {
                activity = Some(
                    payload["currentActivity"]
                        .as_str()
                        .ok_or(Error::Storage)?
                        .to_owned(),
                );
            }
            _ => return Err(Error::InvariantViolation),
        }
    }
    if !matches!(
        (receipt.outcome.as_str(), speech.is_some(), silences),
        ("spoken", true, 0) | ("silent", false, 1)
    ) {
        return Err(Error::InvariantViolation);
    }
    Ok(PublicTurn {
        number: expected as i64,
        outcome: receipt.outcome.clone(),
        speech,
        activity,
    })
}

#[cfg(test)]
#[path = "selected_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
pub(super) fn test_single_limits(turns: u16, context: u32) -> Result<(u32, u64), Error> {
    let limits = TrialLimits::single(turns, context)?;
    Ok((limits.requests(), limits.tokens()))
}
