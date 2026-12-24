//! The normal product's selected-definition evaluation. The fixed fixture keeps its own result format.
#[path = "selected_plan.rs"]
mod plan;
#[cfg(test)]
pub(super) use plan::limits;
pub(crate) use plan::{RequestBudget, Selection};

use super::storage::TrialStorage;
use crate::{
    generation2::Generation2Store,
    inference_mode::InferenceMode,
    resource_driver::{selected::SelectedBackend, ResourceControl, ResourceDriver, TurnTiming},
    resource_player::PlayerWorldConfiguration,
    resource_turn_runner::ResourceTurnOutcome,
    runtime::{SystemClock, SystemRandom},
};
use mederium_domain::Error;
use plan::{value_digest, Frozen};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::{
    os::windows::ffi::OsStrExt,
    path::Path,
    sync::{atomic::Ordering, Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;
use uuid::Uuid;

#[derive(Clone, Default)]
pub(super) struct SelectedEvaluation {
    current: Arc<Mutex<Option<(SelectedRun, watch::Sender<bool>)>>>,
    #[cfg(test)]
    pub(super) wire: Option<Arc<dyn crate::transport::RawWire>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SelectedRun {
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
    pub(super) fn status(&self) -> Option<SelectedRun> {
        self.current
            .lock()
            .unwrap()
            .as_ref()
            .map(|(view, _)| view.clone())
    }

    pub(super) fn stop(&self) -> Option<SelectedRun> {
        let mut current = self.current.lock().unwrap();
        current.as_mut().map(|(view, stop)| {
            if view.state == "running" {
                view.state = "stopping";
                stop.send_replace(true);
            }
            view.clone()
        })
    }

    pub(super) async fn start(
        &self,
        source: Arc<Generation2Store>,
        root: &Path,
        selection: Selection,
        confirmation: &str,
        confirmed_unmetered: bool,
    ) -> Result<SelectedRun, &'static str> {
        let frozen = Frozen::read(&source, &selection)
            .await
            .map_err(|_| "EvaluationSettingsUnavailable")?;
        if confirmation != frozen.confirmation {
            return Err("EvaluationConfirmationChanged");
        }
        if let Some(problem) = frozen.problem {
            return Err(problem);
        }
        if !confirmed_unmetered {
            return Err("EvaluationCostConfirmationRequired");
        }
        let mut current = self.current.lock().unwrap();
        if current
            .as_ref()
            .is_some_and(|(view, _)| matches!(view.state, "running" | "stopping"))
        {
            return Err("EvaluationAlreadyRunning");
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
            return Err("EvaluationStorageUnavailable");
        }
        let storage = TrialStorage::new(root, &trial).map_err(|error| {
            if error.kind() == std::io::ErrorKind::WouldBlock {
                "EvaluationAlreadyRunning"
            } else {
                "EvaluationStorageUnavailable"
            }
        })?;
        let header = json!({
            "kind": "selectedFreshEvaluation", "formatVersion": 2, "trialId": trial,
            "producer": {"name": "mederium-native", "version": env!("CARGO_PKG_VERSION")},
            "plan": frozen.plan,
            "planSha256": value_digest(&frozen.plan).map_err(|_| "EvaluationStorageUnavailable")?,
        });
        storage
            .publish("selected-started", &header)
            .map_err(|_| "EvaluationStorageUnavailable")?;
        let (stop, requested) = watch::channel(false);
        let view = SelectedRun {
            trial_id: trial,
            state: "running",
            max_turns: selection.max_turns,
            turns: vec![],
            result_path: None,
            directory: storage.directory.display().to_string(),
        };
        *current = Some((view.clone(), stop));
        let per_request = frozen.plan["model"]["contextLimit"].as_u64().unwrap() as u32;
        let budget = RequestBudget::new(frozen.requests, frozen.tokens, per_request, frozen.duration).bind(
            source,
            selection,
            frozen.confirmation.clone(),
            requested.clone(),
        );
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
        let mut usage = json!({"requests": 0, "knownTokens": 0, "unknown": 0});
        let directory = storage.directory.join("generation-2");
        let store = async {
            std::fs::create_dir(directory).map_err(|_| Error::Storage)?;
            Generation2Store::open(&storage.directory)
                .await
                .map(Arc::new)
        }
        .await;
        let state = match store {
            Ok(store) => {
                let state = Box::pin(self.cycle(&store, &frozen, &budget, target, stop, &mut turns))
                    .await;
                let result = settled_usage(&store, &budget).await;
                // Both the database and its owner lock live inside the pinned trial directory.
                store.resources().close().await;
                match result {
                    Ok((known, unknown, overran)) => {
                        usage = json!({"requests": budget.used(), "knownTokens": known, "unknown": unknown});
                        if state == "completed" && unknown != 0 {
                            "interrupted"
                        } else if overran || known as u64 > budget.allowance() {
                            "budget"
                        } else {
                            state
                        }
                    }
                    Err(_) => "storageFailed",
                }
            }
            Err(_) => "storageFailed",
        };
        let result = json!({
            "turns": turns,
            "completion": {"state": state, "normal": turns.len(), "missing": usize::from(target) - turns.len()},
            "usage": usage,
        });
        let stored = if state == "storageFailed" {
            None
        } else {
            value_digest(&result).ok().and_then(|digest| {
                header["result"] = result;
                header["resultSha256"] = json!(digest);
                storage.publish("selected-result", &header).ok()
            })
        };
        let mut current = self.current.lock().unwrap();
        let view = &mut current.as_mut().unwrap().0;
        view.state = if stored.is_some() {
            state
        } else {
            "storageFailed"
        };
        view.result_path = stored.map(|path| path.display().to_string());
        drop(storage);
    }

    async fn cycle(
        &self,
        store: &Arc<Generation2Store>,
        frozen: &Frozen,
        budget: &RequestBudget,
        target: u16,
        mut stop: watch::Receiver<bool>,
        turns: &mut Vec<PublicTurn>,
    ) -> &'static str {
        let clock = SystemClock::default();
        let driver_setup = async {
            frozen.install(store).await?;
            store
                .native_catalog()
                .set_inference_mode(&Uuid::new_v4().to_string(), 0, InferenceMode::Native)
                .await?;
            let driver = ResourceDriver::new(store.clone(), clock.clone(), SystemRandom).await?;
            driver
                .configure_world(
                    &Uuid::new_v4().to_string(),
                    &frozen.world.id,
                    0,
                    PlayerWorldConfiguration {
                        mode: "Capped".into(),
                        limit: Some(frozen.tokens.to_string()),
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
            #[cfg(test)]
            wire: self.wire.clone(),
        };
        let state = async {
            // The normal Native assessment and tick futures contain SQL and transport
            // state. Keep each operation out of the enclosing trial task's stack frame.
            if let Err(error) = Box::pin(backend.start(&driver, &frozen.resident.id, &stop)).await {
                return terminal(error, &stop, budget);
            }
            loop {
                if *stop.borrow() { return "stopped"; }
                if budget.expired() { return "budget"; }
                match Box::pin(driver.tick(&backend)).await {
                    Ok(Some(ResourceTurnOutcome::Completed { receipt, failure: None }))
                        if matches!(receipt.outcome.as_str(), "spoken" | "silent") => {
                        match public_turn(store, &receipt, turns.len() + 1).await {
                            Ok(turn) => turns.push(turn),
                            Err(_) => return "missing",
                        }
                        self.current.lock().unwrap().as_mut().unwrap().0.turns.clone_from(turns);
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
    let actual: (i64, String) =
        sqlx::query_as("SELECT number,outcome FROM simulation_turns WHERE id=?")
            .bind(&receipt.turn_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| Error::Storage)?;
    tx.commit().await.map_err(|_| Error::Storage)?;
    if actual != (expected as i64, receipt.outcome.clone()) {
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
        (actual.1.as_str(), speech.is_some(), silences),
        ("spoken", true, 0) | ("silent", false, 1)
    ) {
        return Err(Error::InvariantViolation);
    }
    Ok(PublicTurn {
        number: actual.0,
        outcome: actual.1,
        speech,
        activity,
    })
}

async fn settled_usage(
    store: &Generation2Store,
    budget: &RequestBudget,
) -> Result<(i64, i64, bool), Error> {
    let (known, unknown, overran): (i64, i64, bool) = sqlx::query_as(
        "SELECT COALESCE(sum(u.total),0), count(*) FILTER(
          WHERE u.total IS NULL OR NOT EXISTS(
            SELECT 1 FROM resource_communication_facts f WHERE f.execution_id=d.execution_id AND f.status='Response')),
          COALESCE(max(u.total>?),0)
         FROM resource_dispatch_claims d LEFT JOIN resource_effective_usage u USING(execution_id)")
        .bind(budget.ceiling())
        .fetch_one(&store.resources().pool).await.map_err(|_| Error::Storage)?;
    if unknown > i64::from(budget.used()) {
        return Err(Error::InvariantViolation);
    }
    Ok((known, unknown, overran))
}

#[cfg(test)]
#[path = "selected_tests.rs"]
pub(crate) mod tests;
