use crate::{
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
use zeroize::Zeroizing;

struct ApplicationService {
    driver: Arc<Driver>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    #[serde(flatten)]
    simulation: DriverSnapshot,
    real_inference_enabled: bool,
    credential_storage_enabled: bool,
    automatic_run_enabled: bool,
}
fn safe(error: Error) -> String {
    match error {
        Error::InvalidInput => "InvalidInput",
        Error::Conflict => "Conflict",
        Error::GateClosed => "GateClosed",
        Error::BudgetInsufficient => "BudgetInsufficient",
        Error::AccountingReviewRequired => "AccountingReviewRequired",
        _ => "Storage",
    }
    .into()
}
#[tauri::command]
async fn snapshot(state: State<'_, ApplicationService>) -> Result<Snapshot, String> {
    let simulation = state.driver.snapshot().await.map_err(safe)?;
    Ok(Snapshot {
        automatic_run_enabled: simulation.continuous_enabled,
        simulation,
        real_inference_enabled: false,
        credential_storage_enabled: false,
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
async fn load_samples(state: State<'_, ApplicationService>) -> Result<(), String> {
    state.driver.load_samples().await.map_err(safe)
}
#[tauri::command]
async fn simulation_control(
    state: State<'_, ApplicationService>,
    command_id: String,
    action: Control,
) -> Result<(), String> {
    state
        .driver
        .control(&command_id, action)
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
async fn grant_mock_requests(
    state: State<'_, ApplicationService>,
    command_id: String,
    agent_id: String,
    amount: i64,
    revision: i64,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(), String> {
    state
        .driver
        .accept_change(
            &command_id,
            Change::GrantMock {
                agent_id,
                amount,
                revision,
            },
            expected_accepted,
            expected_applied,
        )
        .await
        .map_err(safe)
}
#[tauri::command]
async fn set_credential(
    _state: State<'_, ApplicationService>,
    connection_id: String,
    secret: String,
) -> Result<(), String> {
    let _secret = Zeroizing::new(secret);
    let _ = connection_id;
    // G1 remains closed until product secret/IPC verification completes.
    Err(safe(Error::GateClosed))
}
#[tauri::command]
async fn delete_credential(
    _state: State<'_, ApplicationService>,
    connection_id: String,
) -> Result<(), String> {
    let _ = connection_id;
    Err(safe(Error::GateClosed))
}

pub fn run() {
    #[cfg(not(windows))]
    compile_error!("Native execution is Windows-only until G6 is satisfied");
    let context = application_context(tauri::generate_context!())
        .expect("Development datastore isolation could not be configured");
    let result = with_commands(tauri::Builder::default())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("navigation-guard")
                .on_navigation(|_, url| {
                    let embedded = url.scheme() == "tauri" && url.host_str() == Some("localhost")
                        || url.scheme() == "http" && url.host_str() == Some("tauri.localhost");
                    let dev = cfg!(debug_assertions)
                        && url.scheme() == "http"
                        && url.host_str() == Some("127.0.0.1")
                        && url.port() == Some(1426);
                    embedded || dev
                })
                .build(),
        )
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let lock = DatastoreLock::acquire(&dir)
                .map_err(|_| std::io::Error::other("DatastoreUnavailableOrAlreadyOpen"))?;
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
            #[cfg(windows)]
            {
                let hwnd = window.hwnd()?;
                // SAFETY: setup runs on the owning UI thread; the live main
                // window destroys the owned subscription in WM_NCDESTROY.
                unsafe { crate::power::install(hwnd.0.cast(), driver.clone()) }
                    .map_err(|_| std::io::Error::other("PowerNotificationUnavailable"))?;
                #[cfg(target_arch = "x86_64")]
                tauri::async_runtime::block_on(driver.enable_verified_windows_mock_continuous())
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
        snapshot,
        save_world,
        save_place,
        save_agent,
        save_connection,
        save_profile,
        load_samples,
        set_credential,
        delete_credential,
        simulation_control,
        set_member,
        introduce_theme,
        grant_mock_requests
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
        let dir = std::env::temp_dir().join(format!("mederium-ipc-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let state = ApplicationService {
            driver: Arc::new(tauri::async_runtime::block_on(async {
                Driver::with_datastore_lock(
                    SqliteStore::memory().await.unwrap(),
                    Box::<SystemClock>::default(),
                    Box::new(SystemRandom),
                    DatastoreLock::acquire(&dir).unwrap(),
                )
                .await
                .unwrap()
            })),
        };
        let app = with_commands(tauri::test::mock_builder())
            .manage(state)
            .build(tauri::generate_context!())
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: serde_json::Value, origin: &str| {
            tauri::test::get_ipc_response(
                &window,
                tauri::webview::InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: origin.parse().unwrap(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: tauri::test::INVOKE_KEY.into(),
                },
            )
        };
        let local = "http://tauri.localhost";
        let snapshot = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        assert_eq!(snapshot["realInferenceEnabled"], false);
        assert_eq!(snapshot["credentialStorageEnabled"], false);
        assert!(invoke(
            "simulation_control",
            serde_json::json!({"commandId":"ipc-stop","action":"stop"}),
            local
        )
        .is_ok());
        assert!(invoke("load_samples", serde_json::json!({}), local).is_ok());
        let sample = invoke("snapshot", serde_json::json!({}), local)
            .unwrap()
            .deserialize::<serde_json::Value>()
            .unwrap();
        let agent = sample["catalog"]["agents"][0]["id"].as_str().unwrap();
        assert!(invoke("set_member", serde_json::json!({"commandId":"ipc-join", "agentId":agent, "present":true, "revision":0, "expectedAccepted":0, "expectedApplied":0}), local).is_ok());
        assert!(invoke(
            "introduce_theme",
            serde_json::json!({"commandId":"ipc-theme", "text":"窓辺に花が置かれている。"}),
            local
        )
        .is_ok());
        assert!(invoke("grant_mock_requests", serde_json::json!({"commandId":"ipc-grant", "agentId":agent, "amount":5, "revision":0, "expectedAccepted":0, "expectedApplied":0}), local).is_ok());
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
        .is_ok());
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
        assert_eq!(updated["agents"][0]["remainingRequests"], 105);
        assert_eq!(updated["runIntent"], false);
        assert_eq!(updated["automaticRunEnabled"], false);
        let secret = "IPC-PRODUCT-DUMMY-NOT-A-KEY";
        let result=invoke("set_credential",serde_json::json!({"connectionId":"11111111-1111-4111-8111-111111111111","secret":secret}),local).unwrap_err();
        assert_eq!(result, serde_json::json!("GateClosed"));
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
        drop(window);
        drop(app);
        // The mock runtime may keep managed state until shutdown, so retain only
        // an empty test lock file. No keys or product datastore are written here.
    }
}
