use crate::{
    budget_management::{ActivityBudgetDto, BudgetGrantDto, GlobalBudgetDto},
    budget_timezone::BudgetTimezoneDto,
    catalog::*,
    driver::{Control, Driver, DriverSnapshot},
    management::Change,
    process_lock::DatastoreLock,
    runtime::{SystemClock, SystemRandom},
    storage::SqliteStore,
};
use mederium_domain::Error;
use serde::Serialize;
use std::sync::Arc;
use tauri::{Manager, State};

struct ApplicationService {
    driver: Arc<Driver>,
    native_inference_ready: bool,
    credential_storage_ready: bool,
    browser_storage_disabled: Arc<std::sync::atomic::AtomicBool>,
}
impl ApplicationService {
    fn inference_enabled(&self) -> bool {
        self.native_inference_ready && self.credentials_enabled()
    }
    fn credentials_enabled(&self) -> bool {
        self.credential_storage_ready
            && self
                .browser_storage_disabled
                .load(std::sync::atomic::Ordering::Acquire)
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    app_version: &'static str,
    browser_storage_disabled: bool,
    #[serde(flatten)]
    simulation: DriverSnapshot,
    real_inference_enabled: bool,
    counted_inference_enabled: bool,
    credential_storage_enabled: bool,
    automatic_run_enabled: bool,
}
fn safe(error: Error) -> String {
    match error {
        Error::InvalidInput => "InvalidInput",
        Error::Conflict => "Conflict",
        Error::DefinitionImmutable => "DefinitionImmutable",
        Error::StaleBudgetSnapshot => "StaleBudgetSnapshot",
        Error::InvariantViolation => "InvariantViolation",
        Error::GateClosed => "GateClosed",
        Error::ModelVerificationRequired => "ModelVerificationRequired",
        Error::ModelBillingMismatch => "ModelBillingMismatch",
        Error::ModelCapabilitiesChanged => "ModelCapabilitiesChanged",
        Error::ModelPricingChanged => "ModelPricingChanged",
        Error::ModelContractMissing => "ModelContractMissing",
        Error::ModelSourceRequired => "ModelSourceRequired",
        Error::ModelApiFormatInvalid => "ModelApiFormatInvalid",
        Error::ModelFixedSnapshotRequired => "ModelFixedSnapshotRequired",
        Error::ModelPricingInvalid => "ModelPricingInvalid",
        Error::ModelContractChanged => "ModelContractChanged",
        Error::ModelTariffRejected => "ModelTariffRejected",

        Error::BudgetInsufficient => "BudgetInsufficient",
        Error::AccountingReviewRequired => "AccountingReviewRequired",
        Error::CredentialUnavailable => "CredentialUnavailable",
        _ => "Storage",
    }
    .into()
}
#[tauri::command]
async fn list_connection_models(
    state: State<'_, ApplicationService>,
    connection_id: String,
    connection_revision: i64,
) -> Result<Vec<crate::model_catalog::DiscoveredModel>, String> {
    if !state.credentials_enabled() {
        return Err(safe(Error::GateClosed));
    }
    state
        .driver
        .list_connection_models(&connection_id, connection_revision)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn review_memory_recovery(
    state: State<'_, ApplicationService>,
    job_id: String,
    choice: crate::memory::player::PlayerMemoryAction,
) -> Result<crate::memory::player::PlayerMemoryReview, String> {
    state
        .driver
        .review_memory_recovery(&job_id, choice.choice())
        .await
        .map(Into::into)
        .map_err(safe)
}
#[tauri::command]
async fn approve_memory_recovery(
    state: State<'_, ApplicationService>,
    command_id: String,
    review_id: String,
) -> Result<crate::memory::player::PlayerMemoryReceipt, String> {
    state
        .driver
        .approve_memory_recovery(&command_id, &review_id)
        .await
        .map(Into::into)
        .map_err(safe)
}
#[tauri::command]
async fn review_connection_test(
    state: State<'_, ApplicationService>,
    world_id: String,
    profile_id: String,
    counting_command_id: Option<String>,
) -> Result<crate::inference_binding::ConnectionTestReview, String> {
    if let Some(command) = counting_command_id {
        if !state.inference_enabled() || !crate::native_gateway::COUNTED_PROVIDER_READY {
            return Err(safe(Error::GateClosed));
        }
        state
            .driver
            .review_counted_connection_test(&command, &world_id, &profile_id)
            .await
            .map_err(safe)
    } else {
        state
            .driver
            .review_connection_test(&world_id, &profile_id)
            .await
            .map_err(safe)
    }
}
#[tauri::command]
async fn approve_connection_test(
    state: State<'_, ApplicationService>,
    command_id: String,
    review_id: String,
) -> Result<crate::driver::ConnectionTestReceipt, String> {
    if !state.inference_enabled() {
        return Err(safe(Error::GateClosed));
    }
    state
        .driver
        .approve_connection_test(&command_id, &review_id)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn cancel_connection_test(state: State<'_, ApplicationService>) -> Result<(), String> {
    state.driver.cancel_connection_operation();
    Ok(())
}
#[tauri::command]
async fn save_connection_test_budget(
    state: State<'_, ApplicationService>,
    value: ActivityBudgetDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::ConnectionTestBudget(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_model_contract(
    state: State<'_, ApplicationService>,
    command_id: String,
    value: crate::model_contract_storage::ModelContractSettingDto,
) -> Result<crate::model_contract_storage::ModelContractReceipt, String> {
    state
        .driver
        .save_model_contract(&command_id, &value)
        .await
        .map_err(|e| match e {
            Error::GateClosed => "ModelSettingsUnavailable".into(),
            Error::Conflict => "ModelSettingsBusyOrChanged".into(),
            _ => safe(e),
        })
}
#[tauri::command]
async fn review_connection_route(
    state: State<'_, ApplicationService>,
    connection_id: String,
    connection_revision: i64,
    interface: Option<u32>,
) -> Result<crate::route_consents::RouteReviewDto, String> {
    state
        .driver
        .review_connection_route(&connection_id, connection_revision, interface)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn approve_connection_route(
    state: State<'_, ApplicationService>,
    command_id: String,
    review_id: String,
    plaintext: String,
) -> Result<crate::route_consents::RouteConsentReceipt, String> {
    use crate::route_policy::PlaintextConsent;
    let consent = match plaintext.as_str() {
        "Denied" => PlaintextConsent::Denied,
        "BodyOnly" => PlaintextConsent::BodyOnly,
        "DedicatedKeyAndBody" => PlaintextConsent::DedicatedKeyAndBody,
        _ => return Err(safe(Error::InvalidInput)),
    };
    state
        .driver
        .approve_connection_route(&command_id, &review_id, consent)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn snapshot(state: State<'_, ApplicationService>) -> Result<Snapshot, String> {
    let mut simulation = state
        .driver
        .snapshot_for_play(state.inference_enabled())
        .await
        .map_err(safe)?;
    if !state.inference_enabled()
        && simulation.inference_mode.mode == crate::inference_mode::InferenceMode::Native
    {
        simulation
            .allowed_controls
            .retain(|action| matches!(action, Control::Pause | Control::Stop));
        simulation.continuous_enabled = false;
    }
    Ok(Snapshot {
        app_version: env!("CARGO_PKG_VERSION"),
        browser_storage_disabled: state
            .browser_storage_disabled
            .load(std::sync::atomic::Ordering::Acquire),
        automatic_run_enabled: simulation.continuous_enabled,
        simulation,
        real_inference_enabled: state.inference_enabled(),
        counted_inference_enabled: state.inference_enabled()
            && crate::native_gateway::COUNTED_PROVIDER_READY,
        credential_storage_enabled: state.credentials_enabled(),
    })
}
#[tauri::command]
async fn save_world(
    state: State<'_, ApplicationService>,
    value: WorldDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::World(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_budget_timezone(
    state: State<'_, ApplicationService>,
    value: BudgetTimezoneDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::BudgetTimezone(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn confirm_budget_clock(
    state: State<'_, ApplicationService>,
    command_id: String,
    expected_revision: i64,
    approved_utc_ms: i64,
) -> Result<(), String> {
    state
        .driver
        .confirm_budget_calendar(&command_id, expected_revision, approved_utc_ms)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_money_policy(
    state: State<'_, ApplicationService>,
    command_id: String,
    value: crate::money_policy::MoneyPolicyChoice,
) -> Result<(), String> {
    state
        .driver
        .save_money_policy(&command_id, &value)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_global_budget(
    state: State<'_, ApplicationService>,
    value: GlobalBudgetDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::GlobalBudget(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_activity_budget(
    state: State<'_, ApplicationService>,
    value: ActivityBudgetDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::ActivityBudget(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn grant_activity_budget(
    state: State<'_, ApplicationService>,
    value: BudgetGrantDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::BudgetGrant(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_place(
    state: State<'_, ApplicationService>,
    value: PlaceDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::Place(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_agent(
    state: State<'_, ApplicationService>,
    value: AgentDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::Agent(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_connection(
    state: State<'_, ApplicationService>,
    value: ConnectionDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::Connection(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_profile(
    state: State<'_, ApplicationService>,
    value: ProfileDto,
    command_id: String,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::Profile(value),
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn sample_definitions() -> SampleDraft {
    sample_draft()
}
#[tauri::command]
async fn load_samples(
    state: State<'_, ApplicationService>,
    value: SampleDraft,
) -> Result<(), String> {
    state.driver.register_samples(value).await.map_err(safe)
}
#[tauri::command]
async fn accounting_execution(
    state: State<'_, ApplicationService>,
    execution_id: String,
) -> Result<Option<crate::reconciliation::AccountingExecutionView>, String> {
    state
        .driver
        .accounting_execution(&execution_id)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn reconcile_execution(
    state: State<'_, ApplicationService>,
    command_id: String,
    value: crate::reconciliation::ReconciliationInput,
) -> Result<(), String> {
    state
        .driver
        .reconcile_execution(&command_id, &value)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn simulation_control(
    state: State<'_, ApplicationService>,
    command_id: String,
    action: Control,
) -> Result<(), String> {
    state
        .driver
        .control_play(&command_id, action, state.inference_enabled())
        .await
        .map_err(safe)
}
#[tauri::command]
async fn set_member(
    state: State<'_, ApplicationService>,
    command_id: String,
    agent_id: String,
    present: bool,
    revision: i64,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::Member {
                agent_id,
                present,
                revision,
            },
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn introduce_theme(
    state: State<'_, ApplicationService>,
    command_id: String,
    text: String,
) -> Result<(), String> {
    state
        .driver
        .accept_change(&command_id, Change::Theme { text }, 0, 0)
        .await
        .map_err(safe)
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
    if !state.credentials_enabled() {
        return Err(safe(Error::GateClosed));
    }
    let (command, secret) = input.into_parts();
    state
        .driver
        .store_credential(&command, secret)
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
    if !state.credentials_enabled() {
        return Err(safe(Error::GateClosed));
    }
    state.driver.remove_credential(&command).await.map_err(safe)
}

fn navigation_guard() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::<tauri::Wry>::new("navigation-guard")
        .on_navigation(|_, url| {
            crate::webview_security::allowed_navigation(url, cfg!(debug_assertions))
        })
        .build()
}

// Developer verification binary only. No extra IPC handler or renderer bridge.
#[cfg(feature = "secret-boundary-proof")]
pub fn secret_verification_builder(
    driver: Arc<Driver>,
    browser_storage_disabled: Arc<std::sync::atomic::AtomicBool>,
) -> tauri::Builder<tauri::Wry> {
    with_commands(tauri::Builder::default())
        .plugin(navigation_guard())
        .manage(ApplicationService {
            driver,
            native_inference_ready: false,
            credential_storage_ready: true,
            browser_storage_disabled,
        })
}
#[cfg(feature = "secret-boundary-proof")]
pub fn secret_verification_context() -> tauri::Context<tauri::Wry> {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    context
}
#[cfg(all(
    any(feature = "secret-boundary-proof", feature = "playable-proof"),
    windows
))]
pub fn configure_secret_verification_webview(
    window: &tauri::WebviewWindow,
    browser_storage_disabled: Arc<std::sync::atomic::AtomicBool>,
) -> Result<(), Error> {
    crate::webview_security::install(window, browser_storage_disabled)
}
#[cfg(feature = "playable-proof")]
pub fn recording_verification_builder(
    driver: Arc<Driver>,
    browser_storage_disabled: Arc<std::sync::atomic::AtomicBool>,
) -> tauri::Builder<tauri::Wry> {
    with_commands(tauri::Builder::default())
        .plugin(navigation_guard())
        .manage(ApplicationService {
            driver,
            native_inference_ready: false,
            credential_storage_ready: false,
            browser_storage_disabled,
        })
}
#[cfg(feature = "playable-proof")]
pub fn recording_verification_context() -> tauri::Context<tauri::Wry> {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    context
}

pub fn run() {
    #[cfg(not(windows))]
    compile_error!("Native execution is Windows-only until G6 is satisfied");
    let context = application_context(tauri::generate_context!())
        .expect("Development datastore isolation could not be configured");
    let result = with_commands(tauri::Builder::default())
        .plugin(navigation_guard())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let lock = DatastoreLock::acquire(&dir)
                .map_err(|_| std::io::Error::other("DatastoreUnavailableOrAlreadyOpen"))?;
            app.manage(crate::profile::ProfileRun::from_environment(
                &dir.join("profiles"),
            ));
            let driver = Arc::new(
                tauri::async_runtime::block_on(async {
                    let store = SqliteStore::open(&dir.join("mederium.db")).await?;
                    Driver::with_datastore_lock(
                        store,
                        Box::<SystemClock>::default(),
                        Box::new(SystemRandom),
                        lock,
                    )
                    .await
                })
                .map_err(|_| std::io::Error::other("StorageRecoveryFailed"))?,
            );
            let window = app
                .get_webview_window("main")
                .ok_or_else(|| std::io::Error::other("MainWindowMissing"))?;
            let browser_storage_disabled = Arc::new(std::sync::atomic::AtomicBool::new(false));
            #[cfg(windows)]
            crate::webview_security::install(&window, browser_storage_disabled.clone())
                .map_err(|_| std::io::Error::other("BrowserStorageGateClosed"))?;
            #[cfg(windows)]
            {
                let hwnd = window.hwnd()?;
                // SAFETY: setup runs on the owning UI thread; the live main
                // window destroys the owned subscription in WM_NCDESTROY.
                unsafe { crate::power::install(hwnd.0.cast(), driver.clone()) }
                    .map_err(|_| std::io::Error::other("PowerNotificationUnavailable"))?;
                #[cfg(target_arch = "x86_64")]
                tauri::async_runtime::block_on(driver.enable_verified_windows_continuous())
                    .map_err(|_| std::io::Error::other("PowerSafetyGateClosed"))?;
            }
            let closing = driver.clone();
            let handle = app.handle().clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    if closing.request_shutdown() {
                        let driver = closing.clone();
                        let handle = handle.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = driver
                                .control(&uuid::Uuid::new_v4().to_string(), Control::Stop)
                                .await;
                            let _ = tokio::time::timeout(
                                std::time::Duration::from_secs(5),
                                driver.wait_idle(),
                            )
                            .await;
                            handle.exit(0);
                        });
                    }
                }
            });
            app.manage(ApplicationService {
                driver: driver.clone(),
                // G1/G2/G3 evidence and the authorized product campaign are
                // Windows x64 only. Per-model admission still rejects unknown
                // prices and unproven strict token bounds.
                native_inference_ready: cfg!(all(windows, target_arch = "x86_64")),
                // G1 release Wry/dummy OS evidence is Windows x64 only.
                credential_storage_ready: cfg!(all(windows, target_arch = "x86_64")),
                browser_storage_disabled,
            });
            tauri::async_runtime::spawn(driver.run_background());
            Ok(())
        })
        .run(context);
    if result.is_err() {
        eprintln!("Mederium could not open its local datastore or window.");
        std::process::exit(1);
    }
}

fn application_context<R: tauri::Runtime>(
    mut context: tauri::Context<R>,
) -> std::io::Result<tauri::Context<R>> {
    if let Some(root) = crate::development_storage::root(env!("MEDERIUM_WORKTREE_ID"))? {
        // Configure before Builder creates any webviews, plugins or the DB lock.
        context.config_mut().app.app_directories_override = Some(
            tauri::utils::config::AppDirectoriesOverride::Root(root.into()),
        );
    }
    Ok(context)
}

fn with_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        list_connection_models,
        snapshot,
        review_memory_recovery,
        approve_memory_recovery,
        save_model_contract,
        save_connection_test_budget,
        review_connection_test,
        approve_connection_test,
        cancel_connection_test,
        review_connection_route,
        approve_connection_route,
        save_budget_timezone,
        confirm_budget_clock,
        save_global_budget,
        save_money_policy,
        save_activity_budget,
        grant_activity_budget,
        save_world,
        save_place,
        save_agent,
        save_connection,
        save_profile,
        sample_definitions,
        load_samples,
        set_credential,
        delete_credential,
        simulation_control,
        reconcile_execution,
        accounting_execution,
        set_member,
        introduce_theme
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(debug_assertions)]
    fn development_context_isolates_db_lock_webview_cache_and_logs_before_setup() {
        let app = tauri::test::mock_builder()
            .build(application_context(tauri::generate_context!()).unwrap())
            .unwrap();
        let root = app.path().app_data_dir().unwrap();
        assert_eq!(app.config().identifier, "dev.mederium.desktop");
        assert_ne!(
            root,
            app.path().data_dir().unwrap().join("dev.mederium.desktop")
        );
        assert_eq!(app.path().app_config_dir().unwrap(), root);
        assert_eq!(app.path().app_local_data_dir().unwrap(), root);
        assert_eq!(app.path().app_cache_dir().unwrap(), root.join("caches"));
        assert_eq!(app.path().app_log_dir().unwrap(), root.join("logs"));
        assert!(root.to_string_lossy().contains("dev.mederium.development"));
    }
    #[test]
    fn actual_command_registry_enforces_local_permissions_and_never_returns_a_secret() {
        use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
        struct RegistryClock {
            utc: Arc<AtomicI64>,
            mono: Arc<AtomicU64>,
        }
        impl mederium_engine::Clock for RegistryClock {
            fn monotonic_millis(&self) -> u64 {
                self.mono.load(Ordering::SeqCst)
            }
            fn accounting_utc_seconds(&self) -> Result<i64, Error> {
                Ok(self.utc.load(Ordering::SeqCst))
            }
        }
        let test_utc = Arc::new(AtomicI64::new(0));
        let test_mono = Arc::new(AtomicU64::new(0));
        let dir = std::env::temp_dir().join(format!("mederium-ipc-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let mut state = ApplicationService {
            native_inference_ready: false,
            // Even a verified OS-store path cannot bypass browser readback.
            credential_storage_ready: true,
            browser_storage_disabled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            driver: Arc::new(tauri::async_runtime::block_on(async {
                Driver::with_datastore_lock(
                    SqliteStore::memory().await.unwrap(),
                    Box::new(RegistryClock {
                        utc: test_utc.clone(),
                        mono: test_mono.clone(),
                    }),
                    Box::new(SystemRandom),
                    DatastoreLock::acquire(&dir).unwrap(),
                )
                .await
                .unwrap()
            })),
        };
        state.native_inference_ready = true;
        assert!(!state.inference_enabled());
        state
            .browser_storage_disabled
            .store(true, Ordering::Release);
        assert!(state.inference_enabled());
        state.credential_storage_ready = false;
        assert!(!state.inference_enabled());
        state.native_inference_ready = false;
        state.credential_storage_ready = true;
        state
            .browser_storage_disabled
            .store(false, Ordering::Release);
        let app = with_commands(tauri::test::mock_builder())
            .manage(state)
            .build(tauri::generate_context!())
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke_body = |cmd: &str, body: tauri::ipc::InvokeBody, origin: &str| {
            tauri::test::get_ipc_response(
                &window,
                tauri::webview::InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: origin.parse().unwrap(),
                    body,
                    headers: Default::default(),
                    invoke_key: tauri::test::INVOKE_KEY.into(),
                },
            )
        };
        let invoke = |cmd: &str, body: serde_json::Value, origin: &str| {
            invoke_body(cmd, tauri::ipc::InvokeBody::Json(body), origin)
        };
        let invoke_raw = |cmd: &str, body: Vec<u8>, origin: &str| {
            invoke_body(cmd, tauri::ipc::InvokeBody::Raw(body), origin)
        };
        let local = "http://tauri.localhost";
        for command in [
            "dev_memory_agents",
            "dev_memory_detail",
            "dev_memory_step",
            "set_inference_mode",
            "grant_mock_requests",
        ] {
            assert!(invoke(command, serde_json::json!({}), local).is_err());
        }
        let snapshot = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert_eq!(snapshot["realInferenceEnabled"], false);
        assert_eq!(snapshot["countedInferenceEnabled"], false);
        assert_eq!(snapshot["credentialStorageEnabled"], false);
        assert_eq!(
            invoke(
                "review_connection_test",
                serde_json::json!({"worldId":"invalid","profileId":"invalid"}),
                local
            )
            .unwrap_err(),
            serde_json::json!("InvalidInput")
        );
        assert_eq!(invoke("approve_connection_test",serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"reviewId":uuid::Uuid::new_v4().to_string()}),local).unwrap_err(),serde_json::json!("GateClosed"));
        assert!(invoke("cancel_connection_test", serde_json::json!({}), local).is_ok());
        let invalid_contract = serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"value":{"id":"invalid","profileRevision":1,"connectionRevision":1,"revision":0,"spec":{"adapter":"CompatibleChatCompletions","outputParameter":"max_tokens","capabilities":{"source":"fixture","confirmedAtMs":0,"expiresAtMs":1000},"estimation":{"policy":"UnverifiedUtf8Bytes","bytesPerToken":4,"fixedOverheadTokens":128,"safetyMarginTokens":256,"evidence":{"source":"fixture","confirmedAtMs":0,"expiresAtMs":1000}},"pricing":{"kind":"Unknown"}}}});
        assert_eq!(
            invoke("save_model_contract", invalid_contract.clone(), local).unwrap_err(),
            serde_json::json!("InvalidInput")
        );
        assert!(invoke(
            "save_model_contract",
            invalid_contract,
            "https://remote.invalid"
        )
        .is_err());
        assert_eq!(invoke("review_connection_route",serde_json::json!({"connectionId":"invalid","connectionRevision":1,"interface":null}),local).unwrap_err(),serde_json::json!("InvalidInput"));
        let forged = serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"reviewId":uuid::Uuid::new_v4().to_string(),"plaintext":"BodyOnly","addresses":["127.0.0.1:8888"]});
        assert_eq!(
            invoke("approve_connection_route", forged.clone(), local).unwrap_err(),
            serde_json::json!("GateClosed")
        );
        assert!(invoke(
            "approve_connection_route",
            forged,
            "https://untrusted.invalid"
        )
        .is_err());
        assert_eq!(invoke("confirm_budget_clock",serde_json::json!({"commandId":"clock-without-review","expectedRevision":1,"approvedUtcMs":0}),local).unwrap_err(),serde_json::json!("Conflict"));
        assert!(invoke(
            "simulation_control",
            serde_json::json!({"commandId":"ipc-stop","action":"stop"}),
            local
        )
        .is_ok());
        assert!(invoke(
            "load_samples",
            serde_json::json!({"value": sample_draft()}),
            local
        )
        .is_ok());
        let definitions = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        for (command, original) in [
            ("save_world", definitions["catalog"]["world"].clone()),
            ("save_agent", definitions["catalog"]["agents"][0].clone()),
        ] {
            let mut replacement = original;
            replacement["markdown"] = serde_json::json!("replacement through direct IPC");
            assert_eq!(invoke(command, serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"expectedAccepted":1,"expectedApplied":1,"value":replacement}), local).unwrap_err(), serde_json::json!("DefinitionImmutable"));
        }
        let unchanged = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert_eq!(
            unchanged["catalog"]["world"]["markdown"],
            definitions["catalog"]["world"]["markdown"]
        );
        assert_eq!(
            unchanged["catalog"]["agents"][0]["markdown"],
            definitions["catalog"]["agents"][0]["markdown"]
        );
        let contract_connection = uuid::Uuid::new_v4().to_string();
        let contract_profile = uuid::Uuid::new_v4().to_string();
        assert!(invoke("save_connection", serde_json::json!({"commandId":"ipc-contract-connection","expectedAccepted":0,"expectedApplied":0,"value":{"id":contract_connection,"name":"fixture","url":"http://localhost:8888/v1","authMode":"none","revision":0}}),local).is_ok());
        assert!(invoke("save_profile", serde_json::json!({"commandId":"ipc-contract-profile","expectedAccepted":0,"expectedApplied":0,"value":{"id":contract_profile,"connectionId":contract_connection,"modelId":"fixture","contextLimit":8192,"maxOutput":1024,"billingClass":"Paid","verification":"Manual","source":"manual fixture","confirmedAt":"1970-01-01T00:00:00Z","revision":0}}),local).is_ok());
        let basis = serde_json::json!({"source":"manual fictitious contract","confirmedAtMs":0,"expiresAtMs":86400000});
        let contract_command = serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"value":{"id":contract_profile,"profileRevision":1,"connectionRevision":1,"revision":0,"spec":{"adapter":"CompatibleChatCompletions","outputParameter":"max_tokens","capabilities":basis,"estimation":{"policy":"UnverifiedUtf8Bytes","bytesPerToken":4,"fixedOverheadTokens":128,"safetyMarginTokens":256,"evidence":basis},"pricing":{"kind":"FixedRequest","moneyPerRequest":"9007199.254740993","evidence":basis}}}});
        assert!(invoke(
            "save_model_contract",
            contract_command.clone(),
            "https://remote.invalid"
        )
        .is_err());
        let mut missing_source = contract_command.clone();
        missing_source["commandId"] = serde_json::json!(uuid::Uuid::new_v4().to_string());
        missing_source["value"]["spec"]["capabilities"]["source"] = serde_json::json!("");
        assert_eq!(
            invoke("save_model_contract", missing_source, local).unwrap_err(),
            serde_json::json!("ModelSourceRequired")
        );
        let mut billing_mismatch = contract_command.clone();
        billing_mismatch["commandId"] = serde_json::json!(uuid::Uuid::new_v4().to_string());
        billing_mismatch["value"]["spec"]["pricing"] =
            serde_json::json!({"kind":"VerifiedNoCharge","evidence":basis});
        assert_eq!(
            invoke("save_model_contract", billing_mismatch, local).unwrap_err(),
            serde_json::json!("ModelBillingMismatch")
        );
        let saved = invoke("save_model_contract", contract_command.clone(), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert_eq!(saved["revision"], 1);
        let replayed = invoke("save_model_contract", contract_command, local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert_eq!(replayed["replayed"], true);
        let sample = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        let money_choice = serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"value":{"worldId":sample["catalog"]["world"]["id"],"profileId":contract_profile,"mode":"Uncapped","revision":0,"confirmed":true,"profileRevision":1,"connectionRevision":1,"contractRevision":1}});
        assert!(invoke(
            "save_money_policy",
            money_choice.clone(),
            "https://remote.invalid"
        )
        .is_err());
        assert!(invoke("save_money_policy", money_choice, local).is_ok());
        assert_eq!(
            sample["modelContracts"][0]["spec"]["pricing"]["moneyPerRequest"],
            "9007199.254740993"
        );
        assert_eq!(sample["realInferenceEnabled"], false);
        let agent = sample["catalog"]["agents"][0]["id"].as_str().unwrap();
        let world = sample["catalog"]["world"]["id"].as_str().unwrap();
        let ids: Vec<String> = (0..5).map(|_| uuid::Uuid::new_v4().to_string()).collect();
        assert!(invoke("save_global_budget",serde_json::json!({"commandId":"ipc-global","expectedAccepted":0,"expectedApplied":0,"value":{
            "id":world,"appDailyId":ids[0],"appMonthlyId":ids[1],"worldDailyId":ids[2],"worldMonthlyId":ids[3],"appDaily":"0","appMonthly":"0","worldDaily":"0","worldMonthly":"0","linked":true,"applyCurrent":false,"timezone":"UTC","revision":0
        }}),local).is_ok());
        let test_budget = serde_json::json!({"commandId":"ipc-test-budget","expectedAccepted":0,"expectedApplied":0,"value":{"id":world,"accountId":uuid::Uuid::new_v4().to_string(),"unit":"requests","refill":"manual","capacity":"10","timezone":"UTC","newAccount":true,"revision":0}});
        assert!(invoke(
            "save_connection_test_budget",
            test_budget.clone(),
            "https://remote.invalid"
        )
        .is_err());
        assert!(invoke("save_connection_test_budget", test_budget.clone(), local).is_ok());
        assert!(invoke("save_connection_test_budget", test_budget, local).is_ok());
        let activity = serde_json::json!({"commandId":"ipc-activity","expectedAccepted":0,"expectedApplied":0,"value":{
            "id":agent,"accountId":ids[4],"unit":"requests","refill":"manual","capacity":"9007199254740993","timezone":"UTC","newAccount":true,"revision":0
        }});
        assert!(invoke(
            "save_activity_budget",
            activity.clone(),
            "https://untrusted.invalid"
        )
        .is_err());
        assert!(invoke("save_activity_budget", activity, local).is_ok());
        let grant = serde_json::json!({"commandId":"ipc-activity-grant","expectedAccepted":0,"expectedApplied":0,"value":{"id":ids[4],"unit":"requests","amount":"1","revision":0}});
        assert!(invoke("grant_activity_budget", grant.clone(), local).is_ok());
        assert!(invoke("grant_activity_budget", grant, local).is_ok());
        assert!(invoke("set_member", serde_json::json!({"commandId":"ipc-join", "agentId":agent, "present":true, "revision":0, "expectedAccepted":0, "expectedApplied":0}), local).is_ok());
        assert!(invoke(
            "introduce_theme",
            serde_json::json!({"commandId":"ipc-theme", "text":"窓辺に花が置かれている。"}),
            local
        )
        .is_ok());
        assert!(invoke("grant_mock_requests", serde_json::json!({"commandId":"ipc-grant", "agentId":agent, "amount":5, "revision":0, "expectedAccepted":0, "expectedApplied":0}), local).is_err());
        assert!(invoke(
            "simulation_control",
            serde_json::json!({"commandId":"ipc-start", "action":"start"}),
            local
        )
        .is_err());
        assert!(invoke(
            "simulation_control",
            serde_json::json!({"commandId":"ipc-step", "action":"step"}),
            local
        )
        .is_err());
        assert!(invoke(
            "simulation_control",
            serde_json::json!({"commandId":"ipc-stop-again", "action":"stop"}),
            local
        )
        .is_ok());
        let updated = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert!(updated["agents"][0].get("remainingRequests").is_none());
        assert!(updated.get("memoryStatuses").is_none());
        assert_eq!(updated["memoryNotices"], serde_json::json!([]));
        assert_eq!(updated["runIntent"], false);
        assert_eq!(updated["automaticRunEnabled"], false);
        let actual = updated["budgets"]["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"].as_str() == Some(ids[4].as_str()))
            .unwrap();
        assert_eq!(actual["granted"].as_str(), Some("9007199254740994"));
        assert_eq!(actual["consumed"].as_str(), Some("0"));
        assert_eq!(updated["editingActivityBudgets"][0]["newAccount"], false);
        assert_eq!(updated["budgets"]["connectionTests"][0]["capacity"], "10");
        assert_eq!(
            updated["editingConnectionTestBudgets"][0]["newAccount"],
            false
        );
        let secret = "IPC-PRODUCT-DUMMY-NOT-A-KEY";
        let result=invoke("set_credential",serde_json::json!({"connectionId":"11111111-1111-4111-8111-111111111111","secret":secret}),local).unwrap_err();
        assert_eq!(result, serde_json::json!("InvalidInput"));
        let raw_set = serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"connectionId":"11111111-1111-4111-8111-111111111111","connectionRevision":1,"credentialRevision":0,"secret":secret});
        assert_eq!(
            invoke_raw(
                "set_credential",
                serde_json::to_vec(&raw_set).unwrap(),
                local
            )
            .unwrap_err(),
            serde_json::json!("GateClosed")
        );
        for field in [
            "commandId",
            "connectionId",
            "connectionRevision",
            "credentialRevision",
        ] {
            let mut malformed = raw_set.clone();
            malformed[field] = secret.into();
            let error = invoke_raw(
                "set_credential",
                serde_json::to_vec(&malformed).unwrap(),
                local,
            )
            .unwrap_err();
            assert_eq!(error, serde_json::json!("InvalidInput"));
            assert!(!error.to_string().contains(secret));
        }
        let remote = invoke_raw(
            "set_credential",
            serde_json::to_vec(&raw_set).unwrap(),
            "https://untrusted.invalid",
        )
        .unwrap_err();
        assert!(!remote.to_string().contains(secret));
        let mut raw_delete = raw_set.clone();
        raw_delete.as_object_mut().unwrap().remove("secret");
        assert_eq!(
            invoke_raw(
                "delete_credential",
                serde_json::to_vec(&raw_delete).unwrap(),
                local
            )
            .unwrap_err(),
            serde_json::json!("GateClosed")
        );
        let after_secret = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert!(!after_secret.to_string().contains(secret));
        assert!(invoke("get_credential", serde_json::json!({}), local).is_err());
        assert!(invoke("report", serde_json::json!({}), local).is_err());
        assert!(invoke("plugin:shell|execute", serde_json::json!({}), local).is_err());
        assert!(invoke(
            "snapshot",
            serde_json::json!({}),
            "https://untrusted.invalid"
        )
        .is_err());
        test_utc.store(172800, Ordering::SeqCst);
        test_mono.store(1, Ordering::SeqCst);
        let review = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert_eq!(review["budgetCalendar"]["review"], "forward");
        assert_eq!(review["runIntent"], false);
        let approve = serde_json::json!({"commandId":"ipc-clock-review","expectedRevision":review["budgetCalendar"]["revision"],"approvedUtcMs":review["budgetCalendar"]["observedUtcMs"]});
        assert!(invoke(
            "confirm_budget_clock",
            approve.clone(),
            "https://untrusted.invalid"
        )
        .is_err());
        assert!(invoke("confirm_budget_clock", approve.clone(), local).is_ok());
        assert!(invoke("confirm_budget_clock", approve, local).is_ok());
        let confirmed = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert!(confirmed["budgetCalendar"]["review"].is_null());
        assert_eq!(confirmed["runIntent"], false);
        assert_eq!(confirmed["lifecycle"], "Paused");
        let zone = serde_json::json!({"commandId":"ipc-timezone","expectedAccepted":0,"expectedApplied":0,"value":{"id":world,"timezone":"Asia/Tokyo","revision":0}});
        assert!(invoke(
            "save_budget_timezone",
            zone.clone(),
            "https://untrusted.invalid"
        )
        .is_err());
        assert!(invoke("save_budget_timezone", zone.clone(), local).is_ok());
        assert!(invoke("save_budget_timezone", zone, local).is_ok());
        let changed = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert_eq!(changed["budgets"]["timezone"]["timezone"], "Asia/Tokyo");
        assert_eq!(changed["budgets"]["timezone"]["revision"], 1);
        assert_eq!(changed["runIntent"], false);
        let mode_command = serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"expectedRevision":0,"mode":"Native"});
        let execution_id = uuid::Uuid::new_v4().to_string();
        assert!(invoke(
            "accounting_execution",
            serde_json::json!({"executionId":execution_id}),
            "https://untrusted.invalid"
        )
        .is_err());
        assert_eq!(
            invoke(
                "accounting_execution",
                serde_json::json!({"executionId":execution_id}),
                local
            )
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap(),
            serde_json::Value::Null
        );
        let manual = serde_json::json!({"commandId":uuid::Uuid::new_v4().to_string(),"value":{"executionId":execution_id,"expectedRevision":0,"source":"BillingRecord","money":"0"}});
        assert!(invoke(
            "reconcile_execution",
            manual.clone(),
            "https://untrusted.invalid"
        )
        .is_err());
        assert_eq!(
            invoke("reconcile_execution", manual, local).unwrap_err(),
            serde_json::json!("GateClosed")
        );
        assert!(invoke(
            "set_inference_mode",
            mode_command.clone(),
            "https://untrusted.invalid"
        )
        .is_err());
        assert!(invoke("set_inference_mode", mode_command, local).is_err());
        assert_eq!(invoke("simulation_control",serde_json::json!({"commandId":"renderer-cannot-open-gate","action":"step","nativeAllowed":true}),local).unwrap_err(),serde_json::json!("InvalidInput"));
        let closed_native = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert!(closed_native.get("inferenceMode").is_none());
        assert_eq!(closed_native["runIntent"], false);
        assert_eq!(closed_native["realInferenceEnabled"], false);
        assert!(!closed_native["allowedControls"]
            .as_array()
            .unwrap()
            .iter()
            .any(|action| matches!(action.as_str(), Some("start" | "resume" | "step"))));
        drop(window);
        drop(app);
        // The mock runtime may keep managed state until shutdown, so retain only
        // an empty test lock file. No keys or product datastore are written here.
    }
}
