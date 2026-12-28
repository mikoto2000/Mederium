//! Standalone foreground worker for the same Native evaluation service used by the desktop.
mod args;
mod control;
#[cfg(feature = "local-evaluation-fixture")]
mod fixture;
mod plan;
mod settings;
mod signals;
mod workspace;

use self::{
    args::{Command, Kind},
    control::Worker,
    signals::Signals,
    workspace::{absolute, Workspace},
};
use super::{
    definition_limits::start_problem,
    selected::resume_service::{Mode, Reference, Scope},
    LocalEvaluation,
};
use crate::{credentials::bind_evaluation_workspace, generation2::Generation2Store};
use serde_json::{json, Value};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

const HELP: &str = "\
mederium-local-evaluation --workspace <new-or-initialized-directory> <command>
  init
  start synthetic
  config apply --file <settings.json>
  prepare-single --plan <plan.json>
  credential set|delete <connection-id>
  route review <connection-id> [--interface <index>]
  model check <profile-id> --confirm-unmetered
  preview --plan <plan.json>
  start --plan <plan.json> --confirm <confirmation> --confirm-unmetered
  status|stop <run-id>
  history [--offset <offset>]
  resume-preview <single|comparison> <run-id>
  resume <single|comparison> <run-id> --confirm <confirmationId> --confirm-unmetered
  publish <single|comparison> <run-id> --confirm <confirmationId>";

pub fn run() -> ExitCode {
    match run_command() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", json!({"error":error}));
            ExitCode::FAILURE
        }
    }
}

fn run_command() -> Result<(), String> {
    let raw = std::env::args_os()
        .skip(1)
        .map(|value| value.into_string().map_err(|_| "InvalidArguments"))
        .collect::<Result<Vec<_>, _>>()?;
    if raw == ["--help"] || raw == ["-h"] {
        println!("{HELP}");
        #[cfg(feature = "local-evaluation-fixture")]
        println!("  fixture setup  (offline fixture build only)");
        return Ok(());
    }
    if raw == ["--version"] {
        return emit(&json!({
            "version": env!("CARGO_PKG_VERSION"),
            "offlineFixture": cfg!(feature = "local-evaluation-fixture"),
            "sourceRevision": env!("MEDERIUM_EVALUATION_REVISION"),
        }));
    }
    let args = args::parse(&raw)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(8 * 1024 * 1024)
        .build()
        .map_err(|_| "EvaluationWorkerUnavailable")?;
    runtime.block_on(dispatch(args))
}

fn emit(value: &Value) -> Result<(), String> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, value).map_err(|_| "EvaluationOutputUnavailable")?;
    stdout
        .write_all(b"\n")
        .and_then(|()| stdout.flush())
        .map_err(|_| "EvaluationOutputUnavailable".into())
}

async fn dispatch(args: args::Args) -> Result<(), String> {
    let root = absolute(&args.workspace).map_err(|_| "EvaluationWorkspaceUnavailable")?;
    if args.command == Command::Init {
        let id = Workspace::init(&root).await?;
        return emit(&json!({"workspaceId": id, "workspace": root}));
    }
    let workspace = Workspace::open(root)?;
    match args.command {
        Command::Status(id) => return emit(&json!(control::read(&workspace.control(), &id)?)),
        Command::Stop(id) => return emit(&json!(control::stop(&workspace.control(), &id)?)),
        _ => {}
    }
    let _owner = workspace.lock()?;
    let evaluation = LocalEvaluation::new(workspace.results());
    #[cfg(feature = "local-evaluation-fixture")]
    let evaluation = fixture::attach(evaluation);
    match args.command {
        Command::History(offset) => {
            return emit(
                &evaluation
                    .evaluation_history(offset)
                    .map_err(start_problem)?,
            );
        }
        Command::Synthetic => {
            let signals = Signals::install(None)?;
            let view = json!(evaluation.start()?);
            return supervise(
                &workspace,
                &evaluation,
                Run::Synthetic,
                run_id(&view["run"], Run::Synthetic)?,
                false,
                &signals,
            )
            .await;
        }
        _ => {}
    }

    bind_evaluation_workspace(workspace.id()).map_err(start_problem)?;
    let (store, _catalog_pins) = workspace.open_catalog().await?;
    let store = Arc::new(store);
    let result = dispatch_catalog(&workspace, &evaluation, &store, args.command).await;
    store.resources().close().await;
    result
}

async fn dispatch_catalog(
    workspace: &Workspace,
    evaluation: &LocalEvaluation,
    store: &Arc<Generation2Store>,
    command: Command,
) -> Result<(), String> {
    #[cfg(feature = "local-evaluation-fixture")]
    if matches!(
        &command,
        Command::ConfigApply(_)
            | Command::CredentialSet(_)
            | Command::CredentialDelete(_)
            | Command::Route { .. }
            | Command::ModelCheck { .. }
    ) {
        return Err("OfflineFixtureDisallowsNativeConfiguration".into());
    }
    let result = match command {
        #[cfg(feature = "local-evaluation-fixture")]
        Command::FixtureSetup => fixture::setup(store).await?,
        Command::ConfigApply(file) => settings::apply(store.clone(), &file).await?,
        Command::PrepareSingle(plan) => plan::prepare_single(store, &input_path(&plan)?).await?,
        Command::CredentialSet(id) => settings::credential(store, &id, true).await?,
        Command::CredentialDelete(id) => settings::credential(store, &id, false).await?,
        Command::Route {
            connection,
            interface,
        } => settings::route(store.clone(), &connection, interface).await?,
        Command::ModelCheck { profile } => settings::model_check(store.clone(), &profile).await?,
        Command::Preview(path) => {
            let checked =
                plan::review(evaluation, store, workspace.id(), &input_path(&path)?).await?;
            checked.preview
        }
        Command::Start { plan, confirmation } => {
            let checked =
                plan::review(evaluation, store, workspace.id(), &input_path(&plan)?).await?;
            if checked.preview["confirmation"].as_str() != Some(confirmation.as_str()) {
                return Err("EvaluationConfirmationChanged".into());
            }
            let signals = Signals::install(Some(evaluation))?;
            let (kind, started) = match checked.selection {
                plan::Selected::Single(selection) => (
                    Run::Single,
                    json!(
                        evaluation
                            .start_selected(
                                store.clone(),
                                selection,
                                &checked.native_confirmation,
                                true,
                            )
                            .await?
                    ),
                ),
                plan::Selected::Comparison(selection) => (
                    Run::Comparison,
                    json!(
                        evaluation
                            .start_comparison(
                                store.clone(),
                                selection,
                                &checked.native_confirmation,
                                true,
                            )
                            .await?
                    ),
                ),
            };
            return supervise(
                workspace,
                evaluation,
                kind,
                run_id(&started, kind)?,
                false,
                &signals,
            )
            .await;
        }
        Command::ResumePreview { kind, id } => evaluation
            .preview_evaluation_resume(store, reference(kind, id))
            .await
            .map_err(start_problem)?,
        Command::Resume {
            kind,
            id,
            confirmation,
        } => {
            return continue_run(
                workspace,
                evaluation,
                store,
                kind,
                id,
                &confirmation,
                Mode::Resume,
            )
            .await;
        }
        Command::Publish {
            kind,
            id,
            confirmation,
        } => {
            return continue_run(
                workspace,
                evaluation,
                store,
                kind,
                id,
                &confirmation,
                Mode::Publish,
            )
            .await;
        }
        _ => return Err("InvalidArguments".into()),
    };
    emit(&result)
}

fn input_path(path: &Path) -> Result<PathBuf, &'static str> {
    absolute(path).map_err(|_| "EvaluationInputUnavailable")
}

impl From<Kind> for Run {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Single => Self::Single,
            Kind::Comparison => Self::Comparison,
        }
    }
}

fn reference(kind: Kind, id: String) -> Reference {
    let kind = match kind {
        Kind::Single => Scope::Single,
        Kind::Comparison => Scope::Comparison,
    };
    Reference { kind, id }
}

async fn continue_run(
    workspace: &Workspace,
    evaluation: &LocalEvaluation,
    store: &Arc<Generation2Store>,
    kind: Kind,
    id: String,
    confirmation: &str,
    mode: Mode,
) -> Result<(), String> {
    let signals = Signals::install(Some(evaluation))?;
    let publish = mode == Mode::Publish;
    evaluation
        .confirm_evaluation_resume(
            store.clone(),
            reference(kind, id.clone()),
            confirmation,
            mode,
            !publish,
        )
        .await?;
    supervise(workspace, evaluation, kind.into(), &id, publish, &signals).await
}

#[derive(Clone, Copy)]
enum Run {
    Synthetic,
    Single,
    Comparison,
}
impl Run {
    fn kind(self) -> &'static str {
        match self {
            Self::Synthetic => "synthetic",
            Self::Single => "single",
            Self::Comparison => "comparison",
        }
    }

    fn id_field(self) -> &'static str {
        match self {
            Self::Synthetic | Self::Single => "trialId",
            Self::Comparison => "comparisonId",
        }
    }

    fn status(self, evaluation: &LocalEvaluation) -> Result<Value, String> {
        let mut progress = match self {
            Self::Synthetic => json!(evaluation.view())["run"].take(),
            Self::Single => json!(evaluation.selected_status()),
            Self::Comparison => json!(evaluation.comparison_status().map_err(start_problem)?),
        };
        if let Self::Single = self {
            let turns = progress["turns"].take();
            progress["normalTurns"] = json!(turns.as_array().map_or(0, Vec::len));
            if let Some(fields) = progress.as_object_mut() {
                fields.remove("turns");
            }
        }
        Ok(progress)
    }

    fn stop(self, evaluation: &LocalEvaluation) {
        match self {
            Self::Synthetic => {
                evaluation.stop();
            }
            Self::Single => {
                evaluation.stop_selected();
            }
            Self::Comparison => {
                evaluation.stop_comparison();
            }
        }
    }

    async fn drain(self, evaluation: &LocalEvaluation) {
        self.stop(evaluation);
        match self {
            Self::Synthetic => {
                while json!(evaluation.view())["run"]["state"] == "stopping" {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
            Self::Single | Self::Comparison => evaluation.wait_selected_idle().await,
        }
    }
}

fn run_id(started: &Value, kind: Run) -> Result<&str, &'static str> {
    started[kind.id_field()]
        .as_str()
        .ok_or("EvaluationStatusUnavailable")
}

async fn supervise(
    workspace: &Workspace,
    evaluation: &LocalEvaluation,
    kind: Run,
    id: &str,
    published_only: bool,
    signals: &Signals,
) -> Result<(), String> {
    let result = async {
        let mut worker = Worker::new(workspace.control(), id.into(), kind.kind())
            .map_err(|_| "EvaluationStatusUnavailable")?;
        let mut initial = true;
        let mut stopping = false;
        let mut tick = tokio::time::interval(Duration::from_millis(150));
        loop {
            if !stopping && (worker.requested() || signals.console_stop()) {
                kind.stop(evaluation);
                stopping = true;
            }
            let progress = kind.status(evaluation)?;
            if run_id(&progress, kind)? != id {
                return Err("EvaluationStatusUnavailable".into());
            }
            let status = worker
                .publish(progress)
                .await
                .map_err(|_| "EvaluationStatusUnavailable")?;
            let terminal = !matches!(status.state.as_str(), "running" | "stopping");
            if initial || terminal {
                emit(&json!(status))?;
                initial = false;
            }
            if terminal {
                let has_result = status.progress["resultPath"].is_string();
                return if matches!(status.state.as_str(), "completed" | "stopped") && has_result
                    || published_only && has_result
                {
                    Ok(())
                } else {
                    Err("EvaluationIncomplete".into())
                };
            }
            tick.tick().await;
        }
    }
    .await;
    if result.is_err() {
        kind.drain(evaluation).await;
    }
    result
}
