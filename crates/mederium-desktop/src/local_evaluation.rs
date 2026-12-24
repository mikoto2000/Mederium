//! Local, fixed garden evaluation. No application datastore or provider ports.
use mederium_engine::{
    garden_evaluation::{Garden, ENGINE_VERSION, MAX_TURNS, RESIDENT},
    resource_turn::Outcome,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;
use uuid::Uuid;

#[path = "local_evaluation_storage.rs"]
mod storage;
use storage::TrialStorage;

const FIXTURE: &str = "庭 v1";
const FORMAT_VERSION: u8 = 1;
const TURN_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone)]
pub(super) struct LocalEvaluation {
    root: PathBuf,
    current: Arc<Mutex<Option<Session>>>,
}

struct Session {
    view: RunView,
    stop: watch::Sender<bool>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct EvaluationView {
    fixture: &'static str,
    resident: &'static str,
    max_turns: u8,
    cost: u8,
    destination: Option<&'static str>,
    storage_root: String,
    run: Option<RunView>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RunView {
    trial_id: String,
    state: RunState,
    directory: String,
    result_path: Option<String>,
    turns: Vec<TurnView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum RunState {
    Running,
    Stopping,
    Completed,
    Stopped,
    Interrupted,
    StorageFailed,
}
impl RunState {
    fn active(self) -> bool {
        matches!(self, Self::Running | Self::Stopping)
    }
}

#[derive(Clone, Debug, Serialize)]
struct TurnView {
    number: u8,
    outcome: &'static str,
    speech: Option<String>,
    activity: String,
}

impl LocalEvaluation {
    pub(super) fn in_product_data(app_data: &Path) -> Self {
        // The managed worker already excludes the product and development data trees.
        Self::new(app_data.join("local-evaluation"))
    }

    fn new(root: PathBuf) -> Self {
        Self {
            root,
            current: Arc::new(Mutex::new(None)),
        }
    }

    pub(super) fn view(&self) -> EvaluationView {
        let current = self.current.lock().unwrap();
        self.view_with(current.as_ref())
    }

    fn view_with(&self, current: Option<&Session>) -> EvaluationView {
        EvaluationView {
            fixture: FIXTURE,
            resident: RESIDENT,
            max_turns: MAX_TURNS,
            cost: 0,
            destination: None,
            storage_root: self.root.display().to_string(),
            run: current.map(|session| session.view.clone()),
        }
    }

    pub(super) fn start(&self) -> Result<EvaluationView, &'static str> {
        let mut current = self.current.lock().unwrap();
        if current
            .as_ref()
            .is_some_and(|session| session.view.state.active())
        {
            return Err("EvaluationAlreadyRunning");
        }

        let garden = Garden::new().map_err(|_| "EvaluationEngineUnavailable")?;
        let trial_id = Uuid::new_v4().to_string();
        let storage = TrialStorage::new(&self.root, &trial_id).map_err(|error| {
            if error.kind() == std::io::ErrorKind::WouldBlock {
                "EvaluationAlreadyRunning"
            } else {
                "EvaluationStorageUnavailable"
            }
        })?;
        let header = manifest(&trial_id);
        storage
            .publish("started", &header)
            .map_err(|_| "EvaluationStorageUnavailable")?;

        let (stop, requested) = watch::channel(false);
        *current = Some(Session {
            view: RunView {
                trial_id,
                state: RunState::Running,
                directory: storage.directory.display().to_string(),
                result_path: None,
                turns: Vec::new(),
            },
            stop,
        });
        let view = self.view_with(current.as_ref());
        let evaluation = self.clone();
        tokio::spawn(async move { evaluation.run(storage, garden, header, requested).await });
        Ok(view)
    }

    pub(super) fn stop(&self) -> EvaluationView {
        let mut current = self.current.lock().unwrap();
        if let Some(session) = current
            .as_mut()
            .filter(|session| session.view.state.active())
        {
            session.view.state = RunState::Stopping;
            session.stop.send_replace(true);
        }
        self.view_with(current.as_ref())
    }

    async fn run(
        &self,
        storage: TrialStorage,
        mut garden: Garden,
        mut header: Value,
        mut stop: watch::Receiver<bool>,
    ) {
        let mut turns = Vec::with_capacity(usize::from(MAX_TURNS));
        // Reserve each turn at the same boundary that accepts a stop request.
        // The engine runs outside the mutex; an already accepted turn can finish.
        let (state, reason) = loop {
            if *self.current.lock().unwrap().as_ref().unwrap().stop.borrow() {
                break (RunState::Stopped, "StoppedAtTurnBoundary");
            }
            let Ok(Some(turn)) = garden.advance() else {
                break (RunState::Interrupted, "EngineFailed");
            };
            let outcome = match turn.outcome {
                Outcome::Spoken => "spoken",
                Outcome::Silent => "silent",
                _ => break (RunState::Interrupted, "EngineFailed"),
            };
            turns.push(TurnView {
                number: turn.number,
                outcome,
                speech: turn.speech,
                activity: turn.activity,
            });
            self.current.lock().unwrap().as_mut().unwrap().view.turns = turns.clone();

            if turn.number == MAX_TURNS {
                break (RunState::Completed, "FixedTurnLimitReached");
            }
            if !*stop.borrow() {
                tokio::select! {
                    () = tokio::time::sleep(TURN_INTERVAL) => {},
                    _ = stop.changed() => {},
                }
            }
        };

        header["turns"] = json!(turns);
        header["completion"] = json!({"state": state, "reason": reason});
        let result_path = storage.publish("result", &header).ok();
        let mut current = self.current.lock().unwrap();
        let view = &mut current.as_mut().unwrap().view;
        view.state = if result_path.is_some() {
            state
        } else {
            RunState::StorageFailed
        };
        view.result_path = result_path.map(|path| path.display().to_string());
        drop(storage);
    }
}

fn manifest(trial_id: &str) -> Value {
    json!({
        "formatVersion": FORMAT_VERSION,
        "trialId": trial_id,
        "fixture": {"name": "庭", "version": 1},
        "producer": {"name": "mederium_engine::resource_turn::Turn", "version": ENGINE_VERSION},
        "maxTurns": MAX_TURNS,
        "cost": 0,
        "destination": null,
    })
}

#[cfg(test)]
#[path = "local_evaluation_tests.rs"]
mod tests;
