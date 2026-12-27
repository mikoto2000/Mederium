use crate::local_evaluation::{
    selected::{
        multi::{import::ImportedPreview, ComparisonRun, ComparisonSelection},
        Preview as SelectedPreview, SelectedRun, Selection,
    },
    EvaluationView, LocalEvaluation,
};
use crate::{
    catalog::{self, SampleDraft},
    generation2::Generation2Store,
    resource_driver::{OperationContext, ResourceControl, ResourceDriver, WorldWriteScope},
    resource_player::{
        ObservationBookmarkPage, ObservationPage, ObservationTurnRecord, PlayerChange,
        PlayerSettingsSnapshot, PlayerStoreSnapshot, PlayerUsageEvidence, PlayerWorldConfiguration,
    },
    runtime::{SystemClock, SystemRandom},
};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::{Manager, State};
#[cfg(not(feature = "diagnostic-dev"))]
mod observation_window;
#[cfg(not(feature = "diagnostic-dev"))]
mod stop_notification;
#[cfg(all(windows, not(feature = "diagnostic-dev")))]
mod tray;
#[cfg(all(
    test,
    windows,
    feature = "custom-protocol",
    not(feature = "diagnostic-dev")
))]
pub(crate) use observation_window::ObservationOpen;
#[cfg(all(
    test,
    windows,
    feature = "custom-protocol",
    not(feature = "diagnostic-dev")
))]
pub(crate) use stop_notification::native_sink;
mod companion;
mod resident_files;
mod world_set_files;
type NativeDriver = ResourceDriver<SystemClock, SystemRandom>;
struct ApplicationService {
    driver: Arc<NativeDriver>,
    native_inference_ready: bool,
    credential_storage_ready: bool,
    resident_files_enabled: bool,
    resident_import_previews: resident_files::ImportPreviews,
    world_sets: world_set_files::WorldSets,
    browser_storage_disabled: Arc<AtomicBool>,
    #[cfg(not(feature = "diagnostic-dev"))]
    observation_open: observation_window::ObservationOpen,
}
impl ApplicationService {
    fn inference_enabled(&self) -> bool {
        self.native_inference_ready && self.credentials_enabled()
    }
    fn credentials_enabled(&self) -> bool {
        self.credential_storage_ready && self.browser_storage_disabled.load(Ordering::Acquire)
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    #[cfg(not(feature = "diagnostic-dev"))]
    observation_open_request: String,
    #[cfg(not(feature = "diagnostic-dev"))]
    observation_open_target: Option<crate::resource_driver::ObservationStopTarget>,
    app_version: &'static str,
    local_evaluation_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    resident_file_support: Option<&'static str>,
    world_set_available: bool,
    browser_storage_disabled: bool,
    real_inference_enabled: bool,
    start_preparation: Vec<&'static str>,
    observation_preparation: &'static str,
    active_probe_review_id: Option<String>,
    credential_storage_enabled: bool,
    automatic_run_enabled: bool,
    lifecycle: &'static str,
    turn_timing: Option<crate::resource_driver::TurnTiming>,
    run_intent: bool,
    busy: bool,
    last_error: Option<String>,
    observation_generation: String,
    operation_context: OperationContext,
    settings: PlayerSettingsSnapshot,
    #[serde(flatten)]
    simulation: PlayerStoreSnapshot,
}
fn safe(error: Error) -> String {
    if let Some(problem) = crate::local_evaluation::definition_limits::size_problem(error) {
        return problem;
    }
    match error {
        Error::InvalidInput => "InvalidInput",
        Error::Conflict => "Conflict",
        Error::GateClosed | Error::MemoryOrganizationFailed => "GateClosed",
        Error::TurnCommunicationFailed => "TurnCommunicationFailed",
        Error::TurnResponseIncomplete => "TurnResponseIncomplete",
        Error::TurnResponseInvalid => "TurnResponseInvalid",
        Error::TurnRetriesExhausted => "TurnRetriesExhausted",
        Error::TurnRetryEndUnconfirmed => "TurnRetryEndUnconfirmed",
        Error::TurnInterrupted => "TurnInterrupted",
        Error::BudgetInsufficient => "BudgetInsufficient",
        Error::AccountingReviewRequired => "AccountingReviewRequired",
        Error::ConnectionResponseCheckRequired => "ConnectionResponseCheckRequired",
        Error::AlreadySent => "AlreadySent",
        Error::StaleBudgetSnapshot => "StaleBudgetSnapshot",
        Error::CredentialUnavailable => "CredentialUnavailable",
        Error::ConnectionAddressUnresolved => "ConnectionAddressUnresolved",
        Error::ConnectionNetworkUnavailable => "ConnectionNetworkUnavailable",
        Error::ConnectionRouteChanged => "ConnectionRouteChanged",
        Error::ConnectionRouteBlocked => "ConnectionRouteBlocked",
        Error::ConnectionTimedOut => "ConnectionTimedOut",
        Error::RouteReviewExpired => "RouteReviewExpired",
        Error::ModelListAuthenticationRejected => "ModelListAuthenticationRejected",
        Error::ModelListEndpointNotFound => "ModelListEndpointNotFound",
        Error::ModelListHttpRejected => "ModelListHttpRejected",
        Error::ModelListResponseInvalid => "ModelListResponseInvalid",
        Error::ModelListCommunicationFailed => "ModelListCommunicationFailed",
        Error::ModelContractMissing => "ModelContractMissing",
        Error::ModelContractChanged => "ModelContractChanged",
        Error::RequestBodyTooLarge => "RequestBodyTooLarge",
        Error::ModelContextExceeded => "ModelContextExceeded",
        Error::ProviderContextExceeded => "ProviderContextExceeded",
        Error::ProbeContextLimitRequired => "ProbeContextLimitRequired",
        Error::MemoryCapacityExceeded => "MemoryLongCapacityExceeded",
        Error::MemoryConfigurationBlocked => "MemoryConfigurationBlocked",
        Error::MemoryBackgroundExceedsContext => "MemoryBackgroundExceedsContext",
        Error::MemoryContextStillTooLarge => "MemoryContextStillTooLarge",
        Error::ModelVerificationRequired => "ModelVerificationRequired",
        Error::ModelFixedSnapshotRequired => "ModelFixedSnapshotRequired",
        Error::ModelCapabilitiesChanged => "ModelCapabilitiesChanged",
        Error::ModelSourceRequired => "ModelSourceRequired",
        Error::ModelInUse => "ModelInUse",
        Error::CompanionModelInUse => "CompanionModelInUse",
        Error::SendingDisabled => "SendingDisabled",
        Error::RouteApprovalRequired => "RouteApprovalRequired",
        Error::WorldBudgetUnconfigured => "WorldBudgetUnconfigured",
        Error::WorldDeletionPending => "WorldDeletionPending",
        Error::WorldDeletionMetadataUnknown => "WorldDeletionMetadataUnknown",
        Error::ModelApiFormatInvalid => "ModelApiFormatInvalid",
        Error::ModelReasoningUnavailable => "ModelReasoningUnavailable",
        _ => "Storage",
    }
    .into()
}
fn gateway_safe(error: crate::resource_gateway::ResourceGatewayFailure) -> String {
    safe(error.public_error())
}
fn output<T: Serialize>(value: Result<T, Error>) -> Result<serde_json::Value, String> {
    serde_json::to_value(value.map_err(safe)?).map_err(|_| safe(Error::Storage))
}
fn arguments<T: serde::de::DeserializeOwned>(
    request: &tauri::ipc::Request<'_>,
) -> Result<T, String> {
    match request.body() {
        tauri::ipc::InvokeBody::Json(value) => {
            serde_json::from_value(value.clone()).map_err(|_| safe(Error::InvalidInput))
        }
        _ => Err(safe(Error::InvalidInput)),
    }
}
fn max_tokens(value: &str) -> Result<i64, String> {
    let amount = value
        .parse::<i64>()
        .map_err(|_| safe(Error::InvalidInput))?;
    if amount <= 0 || value != amount.to_string() {
        return Err(safe(Error::InvalidInput));
    }
    Ok(amount)
}
macro_rules! args {
    ($name:ident { $($field:ident : $kind:ty),* $(,)? }) => {
        #[derive(Deserialize)]
        #[serde(rename_all="camelCase",deny_unknown_fields)]
        struct $name { $($field:$kind),* }
    };
}
args!(ChangeArgs {
    command_id: String,
    value: PlayerChange,
    expected_accepted: i64,
    expected_applied: i64,
    world_scope: Option<WorldWriteScope>
});
args!(CreateObservationWorldArgs {
    world: catalog::WorldDto,
    place: catalog::PlaceDto,
    operation_context: OperationContext
});
args!(TransferLocalResidentArgs {
    operation_id: uuid::Uuid,
    source: crate::resident_transfer::SourceGuard,
    destination: crate::resident_transfer::DestinationGuard,
    kind: crate::resident_transfer::LocalTransferKind,
    operation_context: OperationContext
});
args!(SelectObservationScopeArgs {
    destination: crate::resident_transfer::DestinationGuard,
    operation_context: OperationContext
});
args!(DeleteProfileArgs {
    id: String,
    revision: i64,
    operation_context: OperationContext
});
args!(CorrectDefinitionArgs {
    kind: crate::generation2::DefinitionTarget,
    id: String,
    revision: i64,
    markdown: String,
    operation_context: OperationContext
});
args!(SamplesArgs {
    value: SampleDraft,
    operation_context: OperationContext
});
args!(DeleteWorldArgs {
    id: String,
    revision: i64,
    name: String,
    operation_context: OperationContext
});
args!(WorldArgs {
    command_id: String,
    world_id: String,
    revision: i64,
    value: PlayerWorldConfiguration
});
args!(VigorArgs {
    command_id: String,
    world_id: String,
    revision: i64,
    value: String
});
args!(AlertArgs {
    world_id: String,
    period_id: String,
    alert_revision: i64
});
args!(PeriodArgs {
    command_id: String,
    world_id: String,
    revision: i64
});
args!(CareArgs {
    command_id: String,
    world_id: String
});
args!(TokenModelArgs {
    command_id: String,
    value: crate::resource_model::TokenModelSetting,
    format_candidate_id: Option<String>
});
args!(ModeArgs {
    command_id: String,
    revision: i64
});
args!(RouteArgs { connection_id:String,connection_revision:i64,network_interface:Option<u32> });
args!(RouteApprovalArgs {
    command_id: String,
    review_id: String,
    consent: String
});
args!(ModelsArgs {
    request_id: String,
    connection_id: String,
    connection_revision: i64,
    operation_context: OperationContext
});
args!(MemoryAssessmentArgs {
    agent_id: String,
    consent: crate::resource_binding::MemoryTraitConsent,
    operation_context: OperationContext
});
args!(AssessmentArgs {
    agent_id: String,
    operation_context: OperationContext
});
args!(RetryArgs {
    agent_id: String,
    old_execution_id: String
});
args!(ModelFormatArgs {
    profile_id: String,
    profile_revision: i64,
    connection_revision: i64,
    try_none: bool,
    operation_context: OperationContext
});
args!(FormatApprovalArgs {
    command_id: String,
    review_id: String,
    operation_context: OperationContext
});
args!(ProbeArgs {
    profile_id: String,
    max_tokens: String
});
args!(ApprovalArgs {
    command_id: String,
    review_id: String
});
args!(ExecuteArgs { review_id: String });
args!(KnownSettlementArgs {
    execution_id: String,
    usage_revision: i64
});
args!(MemoryArgs {
    job_id: String,
    choice: crate::memory::player::PlayerMemoryAction
});
args!(UsageArgs {
    execution_id: String,
    value: PlayerUsageEvidence
});
#[derive(Deserialize)]
enum PlayerControl {
    Start,
    Pause,
    Stop,
}
args!(ControlArgs { action:PlayerControl,operation_context:Option<OperationContext> });
args!(ObservationHistoryArgs {
    world_id: String,
    place_id: String,
    before_sequence: String,
});
#[tauri::command]
async fn observation_history(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<ObservationPage, String> {
    let args: ObservationHistoryArgs = arguments(&request)?;
    state
        .driver
        .store()
        .observation_history(&args.world_id, &args.place_id, &args.before_sequence)
        .await
        .map_err(safe)
}

args!(ObservationBookmarksArgs {
    world_id: String,
    place_id: String,
    before_sequence: Option<String>,
});
args!(ObservationTurnRecordsArgs {
    world_id: String,
    place_id: String,
    turn_number: i64,
});
args!(SetObservationBookmarkArgs {
    world_id: String,
    place_id: String,
    sequence_key: String,
    saved: bool,
});

#[tauri::command]
async fn observation_bookmarks(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<ObservationBookmarkPage, String> {
    let args: ObservationBookmarksArgs = arguments(&request)?;
    state
        .driver
        .store()
        .observation_bookmarks(
            &args.world_id,
            &args.place_id,
            args.before_sequence.as_deref(),
        )
        .await
        .map_err(safe)
}

#[tauri::command]
async fn observation_turn_records(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Vec<ObservationTurnRecord>, String> {
    let args: ObservationTurnRecordsArgs = arguments(&request)?;
    state
        .driver
        .store()
        .observation_turn_records(&args.world_id, &args.place_id, args.turn_number)
        .await
        .map_err(safe)
}

#[tauri::command]
async fn set_observation_bookmark(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let args: SetObservationBookmarkArgs = arguments(&request)?;
    state
        .driver
        .store()
        .set_observation_bookmark(
            &args.world_id,
            &args.place_id,
            &args.sequence_key,
            args.saved,
        )
        .await
        .map_err(safe)
}

#[tauri::command]
async fn snapshot(state: State<'_, ApplicationService>) -> Result<Snapshot, String> {
    crate::profile::measure(
        crate::profile::Operation::Snapshot,
        crate::profile::Ids::default(),
        async {
            let operation_context = state.driver.snapshot_context().await;
            let simulation = state.driver.store().player_snapshot().await?;
            let settings = state.driver.store().player_settings().await?;
            let mut start_preparation = Vec::new();
            if !state.inference_enabled() {
                start_preparation.push("InferenceUnavailable");
            }
            if simulation.catalog.connections.is_empty() {
                start_preparation.push("ConnectionMissing");
            }
            if simulation.catalog.profiles.is_empty() || settings.token_models.is_empty() {
                start_preparation.push("ModelMissing");
            }
            if settings.world_tokens.is_none() {
                start_preparation.push("BudgetMissing");
            }
            if !settings.native_mode {
                start_preparation.push("SendingDisabled");
            }
            let participants = simulation
                .memberships
                .iter()
                .filter(|member| member.present)
                .count();
            if participants == 0 {
                start_preparation.push("ParticipantMissing");
            } else if simulation.resident_preparation.len() == participants {
                start_preparation.push("ParticipantsUnready");
            }
            let status = state.driver.status().await;
            let observation_preparation = if status.run_intent || status.busy {
                "Active"
            } else if !start_preparation.is_empty() {
                "Incomplete"
            } else if settings
                .clock_review
                .as_deref()
                .is_some_and(|review| review != "unobserved")
            {
                start_preparation.push("ClockReviewRequired");
                "Incomplete"
            } else {
                match state.driver.observation_preparation().await? {
                    "Incomplete" => {
                        start_preparation.push("ParticipantsUnready");
                        "Incomplete"
                    }
                    "AccountingReview" => {
                        start_preparation.push("AccountingReviewRequired");
                        "Incomplete"
                    }
                    availability => availability,
                }
            };
            if state.driver.snapshot_context().await != operation_context {
                return Err(Error::Conflict);
            }
            #[cfg(not(feature = "diagnostic-dev"))]
            let (observation_open_request, observation_open_target) =
                state.observation_open.request();
            Ok::<_, Error>(Snapshot {
                #[cfg(not(feature = "diagnostic-dev"))]
                observation_open_request: observation_open_request.to_string(),
                #[cfg(not(feature = "diagnostic-dev"))]
                observation_open_target,
                turn_timing: status.turn_timing,
                app_version: env!("CARGO_PKG_VERSION"),
                local_evaluation_available: !cfg!(feature = "diagnostic-dev"),
                resident_file_support: state.resident_files_enabled.then_some("memory"),
                world_set_available: state.resident_files_enabled,
                browser_storage_disabled: state.browser_storage_disabled.load(Ordering::Acquire),
                real_inference_enabled: state.inference_enabled(),
                start_preparation,
                observation_preparation,
                active_probe_review_id: if state.inference_enabled()
                    && !status.busy
                    && !status.run_intent
                {
                    state.driver.active_probe_review_id().await?
                } else {
                    None
                },
                credential_storage_enabled: state.credentials_enabled(),
                automatic_run_enabled: state.inference_enabled(),
                lifecycle: status.lifecycle,
                run_intent: status.run_intent,
                busy: status.busy,
                last_error: status.last_error.map(safe),
                observation_generation: status.observation_generation.to_string(),
                operation_context,
                settings,
                simulation,
            })
        },
    )
    .await
    .map_err(safe)
}
#[tauri::command]
async fn sample_definitions() -> SampleDraft {
    catalog::sample_draft()
}
#[tauri::command]
async fn load_samples(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: SamplesArgs = arguments(&request)?;
    output(
        state
            .driver
            .register_samples_with_context(a.value, Some(&a.operation_context))
            .await,
    )
}
#[tauri::command]
async fn apply_change(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ChangeArgs = arguments(&request)?;
    output(
        state
            .driver
            .accept_change_scoped(
                &a.command_id,
                a.value.into(),
                a.expected_accepted,
                a.expected_applied,
                a.world_scope,
            )
            .await,
    )
}
#[tauri::command]
async fn create_observation_world(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: CreateObservationWorldArgs = arguments(&request)?;
    output(
        state
            .driver
            .create_observation_world(a.world, a.place, &a.operation_context)
            .await,
    )
}
#[tauri::command]
async fn transfer_local_resident(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: TransferLocalResidentArgs = arguments(&request)?;
    output(
        state
            .driver
            .transfer_local_resident(
                a.operation_id,
                &a.source,
                &a.destination,
                a.kind,
                &a.operation_context,
            )
            .await,
    )
}
#[tauri::command]
async fn select_observation_scope(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: SelectObservationScopeArgs = arguments(&request)?;
    output(
        state
            .driver
            .select_observation_scope(&a.destination, &a.operation_context)
            .await,
    )
}
#[tauri::command]
async fn delete_world(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: DeleteWorldArgs = arguments(&request)?;
    output(
        state
            .driver
            .delete_world_scoped(&a.id, a.revision, &a.name, &a.operation_context)
            .await,
    )
}
#[tauri::command]
async fn delete_profile(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let a: DeleteProfileArgs = arguments(&request)?;
    state
        .driver
        .delete_profile(&a.id, a.revision, &a.operation_context)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn correct_definition(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: CorrectDefinitionArgs = arguments(&request)?;
    output(
        state
            .driver
            .correct_definition(a.kind, &a.id, a.revision, &a.markdown, &a.operation_context)
            .await,
    )
}
#[tauri::command]
async fn review_resident_registration(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let args: crate::resource_driver::RegistrationRequest = arguments(&request)?;
    output(
        state
            .driver
            .review_resident_registration(&args, state.inference_enabled())
            .await,
    )
}
#[tauri::command]
async fn register_resident(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let args: crate::resource_driver::RegistrationRequest = arguments(&request)?;
    output(
        state
            .driver
            .register_resident_scoped(args, state.inference_enabled())
            .await,
    )
}
#[tauri::command]
async fn simulation_control(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ControlArgs = arguments(&request)?;
    let result = match a.action {
        PlayerControl::Start => {
            state
                .driver
                .control_scoped(
                    ResourceControl::Start,
                    state.inference_enabled(),
                    a.operation_context
                        .as_ref()
                        .ok_or_else(|| safe(Error::GateClosed))?,
                )
                .await
        }
        PlayerControl::Pause => state.driver.control(ResourceControl::Pause, false).await,
        PlayerControl::Stop => state.driver.control(ResourceControl::Stop, false).await,
    };
    output(result)
}
#[tauri::command]
async fn care(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: CareArgs = arguments(&request)?;
    output(state.driver.care(&a.command_id, &a.world_id).await)
}
#[tauri::command]
async fn repair_known_usage(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: KnownSettlementArgs = arguments(&request)?;
    output(
        state
            .driver
            .repair_known_usage(&a.execution_id, a.usage_revision)
            .await,
    )
}
#[tauri::command]
async fn world_usage_chart(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let query: crate::resource_ledger::world_usage_chart::WorldUsageChartQuery =
        arguments(&request)?;
    output(state.driver.world_usage_chart(&query).await)
}
#[tauri::command]
async fn query_usage(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let query: crate::resource_ledger::usage_report::UsageQuery = arguments(&request)?;
    output(state.driver.query_usage(&query).await)
}
#[tauri::command]
async fn export_usage<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    let query: crate::resource_ledger::usage_report::UsageQuery = arguments(&request)?;
    let _guard = crate::usage_export::ExportGuard::acquire().map_err(safe)?;
    let bytes = state.driver.export_usage(&query).await.map_err(safe)?;
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|_| safe(Error::Storage))?.0 as isize;
    #[cfg(not(windows))]
    let owner = 0_isize;
    let (sender, receiver) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = sender.send(crate::usage_export::choose_csv(owner));
        })
        .map_err(|_| safe(Error::Storage))?;
    let selected = receiver
        .await
        .map_err(|_| safe(Error::Storage))?
        .map_err(safe)?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::usage_export::write_selected(selected, &bytes)
    })
    .await
    .map_err(|_| safe(Error::Storage))?
    .map_err(safe)
}
#[tauri::command]
async fn dismiss_budget_alert(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: AlertArgs = arguments(&request)?;
    output(
        state
            .driver
            .dismiss_budget_alert(&a.world_id, &a.period_id, a.alert_revision)
            .await,
    )
}
#[tauri::command]
async fn save_world_vigor(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: VigorArgs = arguments(&request)?;
    output(
        state
            .driver
            .configure_world_vigor(&a.command_id, &a.world_id, a.revision, &a.value)
            .await,
    )
}
#[tauri::command]
async fn save_world_tokens(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: WorldArgs = arguments(&request)?;
    output(
        state
            .driver
            .configure_world(&a.command_id, &a.world_id, a.revision, a.value)
            .await,
    )
}
#[tauri::command]
async fn renew_world_period(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: PeriodArgs = arguments(&request)?;
    output(
        state
            .driver
            .renew_world_period(&a.command_id, &a.world_id, a.revision)
            .await,
    )
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GenerationTimeoutArgs {
    connection_id: String,
    revision: i64,
    expected_seconds: u16,
    seconds: u16,
}

#[tauri::command]
async fn save_generation_timeout(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: GenerationTimeoutArgs = arguments(&request)?;
    output(
        state
            .driver
            .save_generation_timeout(&a.connection_id, a.revision, a.expected_seconds, a.seconds)
            .await,
    )
}

#[tauri::command]
async fn save_token_model(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: TokenModelArgs = arguments(&request)?;
    output(
        state
            .driver
            .save_token_model_with_candidate(
                &a.command_id,
                a.value,
                a.format_candidate_id.as_deref(),
            )
            .await,
    )
}
#[tauri::command]
async fn enable_native(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ModeArgs = arguments(&request)?;
    output(
        state
            .driver
            .enable_native_mode(&a.command_id, a.revision, state.inference_enabled())
            .await,
    )
}
#[tauri::command]
async fn review_connection_route(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: RouteArgs = arguments(&request)?;
    output(
        state
            .driver
            .review_connection_route(
                &a.connection_id,
                a.connection_revision,
                a.network_interface,
                state.inference_enabled(),
            )
            .await,
    )
}
#[tauri::command]
async fn approve_connection_route(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: RouteApprovalArgs = arguments(&request)?;
    let consent = match a.consent.as_str() {
        "Denied" => crate::route_policy::PlaintextConsent::Denied,
        "BodyOnly" => crate::route_policy::PlaintextConsent::BodyOnly,
        "DedicatedKeyAndBody" => crate::route_policy::PlaintextConsent::DedicatedKeyAndBody,
        _ => return Err(safe(Error::InvalidInput)),
    };
    output(
        state
            .driver
            .approve_connection_route(
                &a.command_id,
                &a.review_id,
                consent,
                state.inference_enabled(),
            )
            .await,
    )
}
#[tauri::command]
async fn list_connection_models(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ModelsArgs = arguments(&request)?;
    output(
        state
            .driver
            .list_connection_models_scoped(
                &a.request_id,
                &a.connection_id,
                a.connection_revision,
                state.inference_enabled(),
                &a.operation_context,
            )
            .await,
    )
}
#[tauri::command]
async fn assess_stamina(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let a: AssessmentArgs = arguments(&request)?;
    state
        .driver
        .assess_stamina_scoped(&a.agent_id, state.inference_enabled(), &a.operation_context)
        .await
        .map(|_| ())
        .map_err(gateway_safe)
}
#[tauri::command]
async fn assess_memory_traits(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let a: MemoryAssessmentArgs = arguments(&request)?;
    state
        .driver
        .assess_memory_traits_scoped(
            &a.agent_id,
            a.consent,
            state.inference_enabled(),
            &a.operation_context,
        )
        .await
        .map_err(gateway_safe)
}
#[tauri::command]
async fn review_stamina_retry(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: RetryArgs = arguments(&request)?;
    output(
        state
            .driver
            .review_stamina_retry(&a.agent_id, &a.old_execution_id, state.inference_enabled())
            .await,
    )
}
#[tauri::command]
async fn approve_stamina_retry(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ApprovalArgs = arguments(&request)?;
    output(
        state
            .driver
            .approve_stamina_retry(&a.command_id, &a.review_id, state.inference_enabled())
            .await,
    )
}
#[tauri::command]
async fn execute_stamina_retry(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let a: ExecuteArgs = arguments(&request)?;
    state
        .driver
        .execute_approved_stamina_retry(&a.review_id, state.inference_enabled())
        .await
        .map_err(gateway_safe)
}
#[tauri::command]
async fn review_model_format(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ModelFormatArgs = arguments(&request)?;
    output(
        state
            .driver
            .review_model_format(
                &a.profile_id,
                a.profile_revision,
                a.connection_revision,
                a.try_none,
                state.inference_enabled(),
                &a.operation_context,
            )
            .await,
    )
}

#[tauri::command]
async fn cancel_model_format_review(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let a: ExecuteArgs = arguments(&request)?;
    state
        .driver
        .cancel_model_format_review(&a.review_id)
        .await
        .map_err(safe)
}

#[tauri::command]
async fn execute_model_format(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: FormatApprovalArgs = arguments(&request)?;
    let result = state
        .driver
        .execute_model_format(
            &a.review_id,
            &a.command_id,
            state.inference_enabled(),
            &a.operation_context,
        )
        .await
        .map_err(gateway_safe)?;
    output(Ok(result))
}

#[tauri::command]
async fn review_connection_probe(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ProbeArgs = arguments(&request)?;
    output(
        state
            .driver
            .review_connection_probe(
                &a.profile_id,
                max_tokens(&a.max_tokens)?,
                state.inference_enabled(),
            )
            .await,
    )
}
#[tauri::command]
async fn approve_connection_probe(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ApprovalArgs = arguments(&request)?;
    output(
        state
            .driver
            .approve_connection_probe(&a.command_id, &a.review_id, state.inference_enabled())
            .await,
    )
}
#[tauri::command]
async fn execute_connection_probe(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let a: ExecuteArgs = arguments(&request)?;
    state
        .driver
        .execute_approved_connection_probe(&a.review_id, state.inference_enabled())
        .await
        .map_err(gateway_safe)
}
#[tauri::command]
async fn review_memory_recovery(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: MemoryArgs = arguments(&request)?;
    let q = state
        .driver
        .review_memory_recovery(&a.job_id, a.choice.choice(), state.inference_enabled())
        .await
        .map_err(safe)?;
    Ok(
        serde_json::json!({"reviewId":q.review_id,"jobId":q.job_id,"agentId":q.agent_id,"maxGenerations":q.max_generations,"maxMetadataRequests":q.max_metadata_requests,"maxTokens":q.max_tokens,"connectionName":q.connection_name,"modelId":q.model_id,"modelName":q.model_name,"expiresAtMs":q.expires_at_ms}),
    )
}
#[tauri::command]
async fn approve_memory_recovery(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ApprovalArgs = arguments(&request)?;
    output(
        state
            .driver
            .approve_memory_recovery(&a.command_id, &a.review_id, state.inference_enabled())
            .await,
    )
}
#[tauri::command]
async fn execute_memory_recovery(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let a: ExecuteArgs = arguments(&request)?;
    let outcome = state
        .driver
        .execute_approved_memory_recovery(&a.review_id, state.inference_enabled())
        .await
        .map_err(gateway_safe)?;
    memory_recovery_completion(outcome)
}

fn memory_recovery_completion(outcome: crate::memory::MemoryRunOutcome) -> Result<(), String> {
    use crate::memory::MemoryRunOutcome;
    match outcome {
        MemoryRunOutcome::Committed => Ok(()),
        MemoryRunOutcome::Blocked(reason) => Err(reason.code().into()),
    }
}

#[tauri::command]
async fn review_clock(state: State<'_, ApplicationService>) -> Result<serde_json::Value, String> {
    output(state.driver.review_clock_confirmation().await)
}
#[tauri::command]
async fn approve_clock(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ApprovalArgs = arguments(&request)?;
    output(
        state
            .driver
            .approve_clock_confirmation(&a.command_id, &a.review_id)
            .await,
    )
}
#[tauri::command]
async fn review_usage(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: UsageArgs = arguments(&request)?;
    output(
        state
            .driver
            .review_usage_confirmation(&a.execution_id, a.value)
            .await,
    )
}
#[tauri::command]
async fn approve_usage(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<serde_json::Value, String> {
    let a: ApprovalArgs = arguments(&request)?;
    output(
        state
            .driver
            .approve_usage_confirmation(&a.command_id, &a.review_id)
            .await,
    )
}
#[tauri::command]
async fn set_credential(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<crate::credential_commands::CredentialReceipt, String> {
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes,
        _ => return Err(safe(Error::InvalidInput)),
    };
    let input = crate::credential_input::decode_set(bytes).map_err(safe)?;
    let (command, secret) = input.into_parts();
    state
        .driver
        .store_credential(&command, secret, state.credentials_enabled())
        .await
        .map_err(safe)
}
#[tauri::command]
async fn delete_credential(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<crate::credential_commands::CredentialReceipt, String> {
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes,
        _ => return Err(safe(Error::InvalidInput)),
    };
    let command = crate::credential_input::decode_delete(bytes).map_err(safe)?;
    state
        .driver
        .remove_credential(&command, state.credentials_enabled())
        .await
        .map_err(safe)
}
fn local_evaluation_request<'a, R: tauri::Runtime>(
    window: &tauri::WebviewWindow<R>,
    request: &tauri::ipc::Request<'_>,
    evaluation: &'a Option<LocalEvaluation>,
) -> Result<&'a LocalEvaluation, &'static str> {
    if window.label() != "main" {
        return Err("GateClosed");
    }
    if !matches!(request.body(), tauri::ipc::InvokeBody::Json(value) if value.as_object().is_some_and(serde_json::Map::is_empty))
    {
        return Err("InvalidInput");
    }
    evaluation.as_ref().ok_or("EvaluationStorageUnavailable")
}

#[tauri::command]
fn local_evaluation_status<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
) -> Result<EvaluationView, &'static str> {
    Ok(local_evaluation_request(&window, &request, evaluation.inner())?.view())
}

#[tauri::command]
async fn start_local_evaluation<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
) -> Result<EvaluationView, &'static str> {
    local_evaluation_request(&window, &request, evaluation.inner())?.start()
}

#[tauri::command]
fn stop_local_evaluation<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
) -> Result<EvaluationView, &'static str> {
    Ok(local_evaluation_request(&window, &request, evaluation.inner())?.stop())
}

fn selected_evaluation<'a, R: tauri::Runtime>(
    window: &tauri::WebviewWindow<R>,
    evaluation: &'a Option<LocalEvaluation>,
) -> Result<&'a LocalEvaluation, String> {
    if window.label() != "main" {
        return Err(safe(Error::GateClosed));
    }
    evaluation
        .as_ref()
        .ok_or_else(|| "EvaluationStorageUnavailable".into())
}

args!(StartSelectedEvaluation {
    selection: Selection,
    confirmation: String,
    confirmed_unmetered: bool
});

#[tauri::command]
async fn preview_selected_evaluation<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
    state: State<'_, ApplicationService>,
) -> Result<SelectedPreview, String> {
    let service = selected_evaluation(&window, evaluation.inner())?;
    let selection = arguments(&request)?;
    service
        .preview_selected(state.driver.store(), &selection)
        .await
        .map_err(safe)
}

#[tauri::command]
async fn start_selected_evaluation<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
    state: State<'_, ApplicationService>,
) -> Result<SelectedRun, String> {
    let service = selected_evaluation(&window, evaluation.inner())?;
    let command: StartSelectedEvaluation = arguments(&request)?;
    if !state.inference_enabled() {
        return Err(safe(Error::SendingDisabled));
    }
    service
        .start_selected(
            state.driver.store().clone(),
            command.selection,
            &command.confirmation,
            command.confirmed_unmetered,
        )
        .await
}

#[tauri::command]
fn selected_evaluation_status<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
) -> Result<Option<SelectedRun>, &'static str> {
    Ok(local_evaluation_request(&window, &request, evaluation.inner())?.selected_status())
}

#[tauri::command]
fn stop_selected_evaluation<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
) -> Result<Option<SelectedRun>, &'static str> {
    Ok(local_evaluation_request(&window, &request, evaluation.inner())?.stop_selected())
}

args!(StartComparisonEvaluation {
    selection: ComparisonSelection,
    confirmation: String,
    confirmed_unmetered: bool
});

#[tauri::command]
async fn preview_comparison_evaluation<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
    state: State<'_, ApplicationService>,
) -> Result<SelectedPreview, String> {
    let service = selected_evaluation(&window, evaluation.inner())?;
    service
        .preview_comparison(state.driver.store(), arguments(&request)?)
        .await
        .map_err(safe)
}

#[tauri::command]
async fn import_comparison_evaluation_plan<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
    state: State<'_, ApplicationService>,
) -> Result<Option<ImportedPreview>, String> {
    use crate::resident_portability::dialogs::{choose_file, Selection};
    let service = local_evaluation_request(&window, &request, evaluation.inner())?;
    let _dialog = crate::usage_export::ExportGuard::acquire().map_err(safe)?;
    let choose = || {
        resident_files::native_dialog(&window, |owner| {
            choose_file(owner, Selection::OpenComparisonPlan)
        })
    };
    #[cfg(test)]
    let path = if let Some(picker) = &service.comparison_plan_picker {
        picker()
    } else {
        choose().await?
    };
    #[cfg(not(test))]
    let path = choose().await?;
    match path {
        Some(path) => service
            .import_comparison_plan(state.driver.store(), path)
            .await
            .map(Some),
        None => Ok(None),
    }
}

args!(RecheckComparisonEvaluationPlan {
    import_id: uuid::Uuid,
    selection: ComparisonSelection
});

#[tauri::command]
async fn recheck_comparison_evaluation_plan<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
    state: State<'_, ApplicationService>,
) -> Result<ImportedPreview, String> {
    let service = selected_evaluation(&window, evaluation.inner())?;
    let args: RecheckComparisonEvaluationPlan = arguments(&request)?;
    service
        .recheck_comparison_plan(state.driver.store(), args.import_id, args.selection)
        .await
}

#[tauri::command]
async fn start_comparison_evaluation<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
    state: State<'_, ApplicationService>,
) -> Result<ComparisonRun, String> {
    let service = selected_evaluation(&window, evaluation.inner())?;
    let command: StartComparisonEvaluation = arguments(&request)?;
    if !state.inference_enabled() {
        return Err(safe(Error::SendingDisabled));
    }
    service
        .start_comparison(
            state.driver.store().clone(),
            command.selection,
            &command.confirmation,
            command.confirmed_unmetered,
        )
        .await
}

#[tauri::command]
fn comparison_evaluation_status<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
) -> Result<Option<ComparisonRun>, String> {
    local_evaluation_request(&window, &request, evaluation.inner())
        .map_err(str::to_owned)?
        .comparison_status()
        .map_err(safe)
}

#[tauri::command]
fn stop_comparison_evaluation<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
) -> Result<Option<ComparisonRun>, &'static str> {
    Ok(local_evaluation_request(&window, &request, evaluation.inner())?.stop_comparison())
}

args!(EvaluationHistoryRequest { offset: usize });
args!(EvaluationResumePreviewRequest {
    reference: crate::local_evaluation::selected::resume_service::Reference
});
args!(EvaluationResumeRequest {
    reference: crate::local_evaluation::selected::resume_service::Reference,
    confirmation_id: String,
    kind: crate::local_evaluation::selected::resume_service::Mode,
    confirmed_unmetered: Option<bool>
});

#[tauri::command]
fn evaluation_history<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
) -> Result<serde_json::Value, String> {
    let service = selected_evaluation(&window, evaluation.inner())?;
    let args: EvaluationHistoryRequest = arguments(&request)?;
    service.evaluation_history(args.offset).map_err(safe)
}

#[tauri::command]
async fn preview_evaluation_resume<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
    state: State<'_, ApplicationService>,
) -> Result<serde_json::Value, String> {
    let service = selected_evaluation(&window, evaluation.inner())?;
    let args: EvaluationResumePreviewRequest = arguments(&request)?;
    service
        .preview_evaluation_resume(state.driver.store(), args.reference)
        .await
        .map_err(safe)
}

#[tauri::command]
async fn confirm_evaluation_resume<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
    evaluation: State<'_, Option<LocalEvaluation>>,
    state: State<'_, ApplicationService>,
) -> Result<(), String> {
    use crate::local_evaluation::selected::resume_service::Mode;
    let service = selected_evaluation(&window, evaluation.inner())?;
    let args: EvaluationResumeRequest = arguments(&request)?;
    if args.kind == Mode::Resume && !state.inference_enabled() {
        return Err(safe(Error::SendingDisabled));
    }
    service
        .confirm_evaluation_resume(
            state.driver.store().clone(),
            args.reference,
            &args.confirmation_id,
            args.kind,
            args.confirmed_unmetered.unwrap_or(false),
        )
        .await
        .map_err(str::to_owned)
}

fn navigation_guard() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::<tauri::Wry>::new("navigation-guard")
        .on_navigation(|_, url| {
            crate::webview_security::allowed_navigation(url, cfg!(debug_assertions))
        })
        .build()
}
#[cfg(any(feature = "secret-boundary-proof", feature = "playable-proof"))]
fn proof_context() -> tauri::Context<tauri::Wry> {
    let mut c = tauri::generate_context!();
    c.config_mut().app.windows.clear();
    c
}
#[cfg(feature = "secret-boundary-proof")]
pub fn secret_verification_builder(
    driver: Arc<NativeDriver>,
    browser_storage_disabled: Arc<AtomicBool>,
) -> tauri::Builder<tauri::Wry> {
    with_commands(tauri::Builder::default())
        .plugin(navigation_guard())
        .manage(ApplicationService {
            driver: driver.clone(),
            native_inference_ready: false,
            resident_files_enabled: false,
            resident_import_previews: Default::default(),
            world_sets: world_set_files::WorldSets::new(driver.clone()),
            credential_storage_ready: true,
            browser_storage_disabled,
            #[cfg(not(feature = "diagnostic-dev"))]
            observation_open: observation_window::ObservationOpen::default(),
        })
}
#[cfg(feature = "secret-boundary-proof")]
pub fn secret_verification_context() -> tauri::Context<tauri::Wry> {
    proof_context()
}
#[cfg(feature = "playable-proof")]
pub fn recording_verification_builder(
    driver: Arc<NativeDriver>,
    browser_storage_disabled: Arc<AtomicBool>,
) -> tauri::Builder<tauri::Wry> {
    with_commands(tauri::Builder::default())
        .plugin(navigation_guard())
        .manage(ApplicationService {
            driver: driver.clone(),
            native_inference_ready: false,
            resident_files_enabled: false,
            resident_import_previews: Default::default(),
            world_sets: world_set_files::WorldSets::new(driver.clone()),
            credential_storage_ready: false,
            browser_storage_disabled,
            #[cfg(not(feature = "diagnostic-dev"))]
            observation_open: observation_window::ObservationOpen::default(),
        })
}
#[cfg(feature = "playable-proof")]
pub fn recording_verification_context() -> tauri::Context<tauri::Wry> {
    proof_context()
}
#[cfg(all(
    windows,
    any(feature = "secret-boundary-proof", feature = "playable-proof")
))]
pub fn configure_secret_verification_webview(
    window: &tauri::WebviewWindow,
    browser_storage_disabled: Arc<AtomicBool>,
) -> Result<(), Error> {
    crate::webview_security::install(window, browser_storage_disabled)
}
pub fn run() {
    #[cfg(not(windows))]
    compile_error!("Native execution is Windows-only until G6 is satisfied");
    let context = application_context(tauri::generate_context!())
        .expect("Development datastore isolation could not be configured");
    let builder = with_commands(tauri::Builder::default()).plugin(navigation_guard());
    #[cfg(not(feature = "diagnostic-dev"))]
    let builder = builder.plugin(tauri_plugin_notification::init());
    let result = builder
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let evaluation = if cfg!(feature = "diagnostic-dev") {
                None
            } else {
                Some(LocalEvaluation::in_product_data(&dir))
            };
            app.manage(evaluation.clone());
            std::fs::create_dir_all(&dir)?;
            app.manage(crate::profile::ProfileRun::from_environment(
                &dir.join("profiles"),
            ));
            #[cfg(not(feature = "diagnostic-dev"))]
            let observation_open = observation_window::ObservationOpen::default();
            #[cfg(not(feature = "diagnostic-dev"))]
            let stop_notifications = Some(stop_notification::native_sink(
                app.handle(),
                observation_open.clone(),
            ));
            #[cfg(feature = "diagnostic-dev")]
            let stop_notifications = None;
            let driver = tauri::async_runtime::block_on(async {
                ResourceDriver::with_stop_notifications(
                    Arc::new(Generation2Store::open(&dir).await?),
                    SystemClock::default(),
                    SystemRandom,
                    stop_notifications,
                )
                .await
            })
            .map_err(|_| std::io::Error::other("StorageRecoveryFailed"))?;
            #[cfg(feature = "diagnostic-dev")]
            {
                let diagnostic = crate::diagnostic::DiagnosticRun::from_environment(
                    &dir.join("diagnostics"),
                    driver.diagnostic_run_id(),
                );
                driver
                    .store()
                    .resources()
                    .attach_diagnostics(diagnostic.link());
                app.manage(diagnostic);
            }
            let window = app
                .get_webview_window("main")
                .ok_or_else(|| std::io::Error::other("MainWindowMissing"))?;
            let browser = Arc::new(AtomicBool::new(false));
            #[cfg(windows)]
            crate::webview_security::install(&window, browser.clone())
                .map_err(|_| std::io::Error::other("BrowserStorageGateClosed"))?;
            #[cfg(windows)]
            {
                let hwnd = window.hwnd()?;
                let driver = driver.clone();
                let evaluation = evaluation.clone();
                let sink = Arc::new(move |event| {
                    let suspended = matches!(event, crate::runtime::PowerEvent::Suspend);
                    if let Some(evaluation) = &evaluation {
                        evaluation.notify_selected_power(suspended);
                    }
                    driver.notify_power(suspended);
                });
                // SAFETY: setup runs on the owning UI thread and the live window
                // releases the owned subscription in WM_NCDESTROY.
                unsafe { crate::power::install(hwnd.0.cast(), sink) }
                    .map_err(|_| std::io::Error::other("PowerNotificationUnavailable"))?;
            }
            let shutdown = shutdown_action(app.handle(), driver.clone(), evaluation);
            #[cfg(all(windows, not(feature = "diagnostic-dev")))]
            tray::install(&window, driver.clone(), observation_open.clone(), shutdown);
            #[cfg(feature = "diagnostic-dev")]
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    shutdown();
                }
            });
            let verified = cfg!(all(windows, target_arch = "x86_64"));
            app.manage(ApplicationService {
                driver: driver.clone(),
                native_inference_ready: verified,
                resident_files_enabled: verified && !cfg!(feature = "diagnostic-dev"),
                resident_import_previews: Default::default(),
                world_sets: world_set_files::WorldSets::new(driver.clone()),
                credential_storage_ready: verified,
                browser_storage_disabled: browser.clone(),
                #[cfg(not(feature = "diagnostic-dev"))]
                observation_open,
            });
            tauri::async_runtime::spawn(
                driver.run_background(move || verified && browser.load(Ordering::Acquire)),
            );
            Ok(())
        })
        .run(context);
    if result.is_err() {
        eprintln!("Mederium could not open its local datastore or window.");
        std::process::exit(1);
    }
}
fn shutdown_action<C, D>(
    handle: &tauri::AppHandle,
    driver: Arc<ResourceDriver<C, D>>,
    evaluation: Option<LocalEvaluation>,
) -> Arc<dyn Fn() + Send + Sync>
where
    C: mederium_engine::Clock + Send + Sync + 'static,
    D: mederium_engine::RandomSource + Send + Sync + 'static,
{
    let handle = handle.clone();
    Arc::new(move || {
        if !driver.request_shutdown() {
            return;
        }
        if let Some(evaluation) = &evaluation {
            evaluation.stop();
            evaluation.shutdown_selected();
        }
        let driver = driver.clone();
        let handle = handle.clone();
        let evaluation = evaluation.clone();
        tauri::async_runtime::spawn(async move {
            let _ = driver.control(ResourceControl::Stop, false).await;
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
                tokio::join!(driver.wait_idle(), async {
                    if let Some(evaluation) = evaluation {
                        evaluation.wait_selected_idle().await;
                    }
                });
            })
            .await;
            handle.exit(0);
        });
    })
}

fn application_context<R: tauri::Runtime>(
    mut context: tauri::Context<R>,
) -> std::io::Result<tauri::Context<R>> {
    if let Some(root) = crate::development_storage::root(env!("MEDERIUM_WORKTREE_ID"))? {
        context.config_mut().app.app_directories_override = Some(
            tauri::utils::config::AppDirectoriesOverride::Root(root.into()),
        );
    }
    Ok(context)
}
fn with_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        snapshot,
        observation_history,
        observation_bookmarks,
        observation_turn_records,
        set_observation_bookmark,
        companion::observation_companion,
        local_evaluation_status,
        start_local_evaluation,
        stop_local_evaluation,
        preview_selected_evaluation,
        start_selected_evaluation,
        selected_evaluation_status,
        stop_selected_evaluation,
        preview_comparison_evaluation,
        import_comparison_evaluation_plan,
        recheck_comparison_evaluation_plan,
        start_comparison_evaluation,
        comparison_evaluation_status,
        stop_comparison_evaluation,
        evaluation_history,
        preview_evaluation_resume,
        confirm_evaluation_resume,
        sample_definitions,
        load_samples,
        apply_change,
        create_observation_world,
        select_observation_scope,
        transfer_local_resident,
        delete_profile,
        delete_world,
        correct_definition,
        review_resident_registration,
        register_resident,
        resident_files::export_resident_file,
        resident_files::preview_resident_file,
        resident_files::cancel_resident_file_preview,
        resident_files::accept_resident_file,
        world_set_files::preview_world_set_export,
        world_set_files::export_world_set,
        world_set_files::preview_world_set_import,
        world_set_files::cancel_world_set_preview,
        world_set_files::accept_world_set,
        simulation_control,
        care,
        save_world_tokens,
        save_world_vigor,
        dismiss_budget_alert,
        world_usage_chart,
        query_usage,
        export_usage,
        repair_known_usage,
        renew_world_period,
        save_token_model,
        save_generation_timeout,
        enable_native,
        review_connection_route,
        approve_connection_route,
        list_connection_models,
        assess_stamina,
        assess_memory_traits,
        review_stamina_retry,
        approve_stamina_retry,
        execute_stamina_retry,
        review_model_format,
        cancel_model_format_review,
        execute_model_format,
        review_connection_probe,
        approve_connection_probe,
        execute_connection_probe,
        review_memory_recovery,
        approve_memory_recovery,
        execute_memory_recovery,
        review_clock,
        approve_clock,
        review_usage,
        approve_usage,
        set_credential,
        delete_credential
    ])
}
#[cfg(test)]
#[path = "../tests/support/startup_lifecycle.rs"]
mod startup_lifecycle_tests;
#[cfg(test)]
#[path = "application/resource_registry_tests.rs"]
mod tests;
