//! Local, fixed garden evaluation. No application datastore or provider ports.
use mederium_engine::{
    garden_evaluation::{Garden, ENGINE_VERSION, MAX_TURNS, RESIDENT},
    resource_turn::Outcome,
};
use serde::Serialize;
use serde_json::{json, Value};
#[cfg(any(feature = "app-shell", test))]
use std::path::Path;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;
use uuid::Uuid;

#[path = "local_evaluation/definition_limits.rs"]
pub(crate) mod definition_limits;
#[path = "local_evaluation_storage.rs"]
mod storage;
use storage::TrialStorage;

#[cfg(feature = "local-evaluation-cli")]
pub(crate) mod cli;
mod resume;
pub(crate) mod selected;

const FIXTURE: &str = "庭 v1";
const FORMAT_VERSION: u8 = 1;
const TURN_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone)]
pub(super) struct LocalEvaluation {
    root: PathBuf,
    selected: selected::SelectedEvaluation,
    #[cfg(any(feature = "app-shell", test))]
    comparison_import: Arc<selected::multi::import::Session>,
    #[cfg(all(test, feature = "app-shell"))]
    pub(super) comparison_plan_picker: Option<Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>>,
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
    #[cfg(any(feature = "app-shell", test))]
    pub(super) fn in_product_data(app_data: &Path) -> Self {
        // The managed worker already excludes the product and development data trees.
        Self::new(app_data.join("local-evaluation"))
    }

    #[cfg(all(test, feature = "app-shell"))]
    pub(crate) fn with_selected_fixture(
        app_data: &Path,
        wire: Arc<dyn crate::transport::RawWire>,
    ) -> Self {
        let mut evaluation = Self::in_product_data(app_data);
        evaluation.selected.wire = Some(wire);
        evaluation
    }

    fn new(root: PathBuf) -> Self {
        Self {
            root,
            selected: selected::SelectedEvaluation::default(),
            #[cfg(any(feature = "app-shell", test))]
            comparison_import: Default::default(),
            #[cfg(all(test, feature = "app-shell"))]
            comparison_plan_picker: None,
            current: Arc::new(Mutex::new(None)),
        }
    }

    pub(crate) async fn preview_selected(
        &self,
        store: &crate::generation2::Generation2Store,
        selection: &selected::Selection,
    ) -> Result<selected::Preview, mederium_domain::Error> {
        selected::preview(store, selection, &self.root).await
    }

    pub(crate) async fn start_selected(
        &self,
        store: Arc<crate::generation2::Generation2Store>,
        selection: selected::Selection,
        confirmation: &str,
        confirmed_unmetered: bool,
    ) -> Result<selected::SelectedRun, String> {
        self.selected
            .start(
                store,
                &self.root,
                selection,
                confirmation,
                confirmed_unmetered,
            )
            .await
    }

    #[cfg(test)]
    pub(crate) fn observe_comparison(
        &mut self,
        probe: Arc<selected::multi::tests::ComparisonProbe>,
    ) {
        self.selected.comparison_probe = Some(probe);
    }

    #[cfg(any(feature = "app-shell", test))]
    pub(crate) async fn preview_comparison(
        &self,
        store: &crate::generation2::Generation2Store,
        selection: selected::multi::ComparisonSelection,
    ) -> Result<selected::Preview, mederium_domain::Error> {
        self.selected
            .preview_comparison(store, &self.root, selection)
            .await
    }

    #[cfg(any(feature = "app-shell", test))]
    pub(crate) async fn import_comparison_plan(
        &self,
        store: &crate::generation2::Generation2Store,
        path: PathBuf,
    ) -> Result<selected::multi::import::ImportedPreview, String> {
        let loaded = tokio::task::spawn_blocking(move || selected::multi::import::read(&path))
            .await
            .map_err(|_| "ComparisonImport:plan:UnsafeOrUnreadable".to_owned())??;
        self.comparison_import
            .import(&self.selected, store, &self.root, loaded)
            .await
    }

    #[cfg(any(feature = "app-shell", test))]
    pub(crate) async fn recheck_comparison_plan(
        &self,
        store: &crate::generation2::Generation2Store,
        import_id: Uuid,
        selection: selected::multi::ComparisonSelection,
    ) -> Result<selected::multi::import::ImportedPreview, String> {
        self.comparison_import
            .recheck(&self.selected, store, &self.root, import_id, selection)
            .await
    }

    pub(crate) async fn start_comparison(
        &self,
        store: Arc<crate::generation2::Generation2Store>,
        selection: selected::multi::ComparisonSelection,
        confirmation: &str,
        confirmed_unmetered: bool,
    ) -> Result<selected::multi::ComparisonRun, String> {
        self.selected
            .start_comparison(
                store,
                &self.root,
                selection,
                confirmation,
                confirmed_unmetered,
            )
            .await
    }

    pub(crate) fn evaluation_history(
        &self,
        offset: usize,
    ) -> Result<Value, mederium_domain::Error> {
        selected::resume_service::history(&self.root, offset)
    }

    pub(crate) async fn preview_evaluation_resume(
        &self,
        source: &crate::generation2::Generation2Store,
        reference: selected::resume_service::Reference,
    ) -> Result<Value, mederium_domain::Error> {
        self.selected
            .preview_resume(&self.root, source, reference)
            .await
    }

    pub(crate) async fn confirm_evaluation_resume(
        &self,
        source: Arc<crate::generation2::Generation2Store>,
        reference: selected::resume_service::Reference,
        confirmation: &str,
        mode: selected::resume_service::Mode,
        confirmed_unmetered: bool,
    ) -> Result<(), &'static str> {
        self.selected
            .confirm_resume(
                &self.root,
                source,
                reference,
                confirmation,
                mode,
                confirmed_unmetered,
            )
            .await
    }

    pub(crate) fn comparison_status(
        &self,
    ) -> Result<Option<selected::multi::ComparisonRun>, mederium_domain::Error> {
        self.selected.comparison_status(&self.root)
    }

    pub(crate) fn stop_comparison(&self) -> Option<selected::multi::ComparisonRun> {
        self.selected.stop_comparison()
    }

    pub(crate) fn selected_status(&self) -> Option<selected::SelectedRun> {
        self.selected.status()
    }

    pub(crate) fn stop_selected(&self) -> Option<selected::SelectedRun> {
        self.selected.stop()
    }

    pub(super) fn notify_selected_power(&self, suspended: bool) {
        self.selected.notify_power(suspended);
    }

    #[cfg(any(feature = "app-shell", test))]
    pub(super) fn shutdown_selected(&self) {
        self.selected.request_shutdown();
    }

    pub(super) async fn wait_selected_idle(&self) {
        self.selected.wait_idle().await;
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

#[cfg(test)]
#[test]
fn selected_plan_bounds_the_shared_request_allowance() {
    use crate::local_evaluation::selected::test_single_limits;
    assert_eq!(test_single_limits(2, 32_768).unwrap(), (64, 64 * 32_768));
    assert!(test_single_limits(0, 32_768).is_err());
}
