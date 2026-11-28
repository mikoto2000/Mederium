use crate::{catalog::*, process_lock::DatastoreLock, storage::SqliteStore};
use mederium_domain::Error;
use serde::Serialize;
use tauri::{Manager, State};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

struct ApplicationService {
    store: Mutex<SqliteStore>,
    _lock: DatastoreLock,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    catalog: Catalog,
    lifecycle: String,
    run_intent: bool,
    real_inference_enabled: bool,
    credential_storage_enabled: bool,
    automatic_run_enabled: bool,
}
fn safe(error: Error) -> String {
    match error {
        Error::InvalidInput => "InvalidInput",
        Error::Conflict => "Conflict",
        Error::GateClosed => "GateClosed",
        Error::AccountingReviewRequired => "AccountingReviewRequired",
        _ => "Storage",
    }
    .into()
}

#[tauri::command]
async fn snapshot(state: State<'_, ApplicationService>) -> Result<Snapshot, String> {
    let s = state.store.lock().await;
    let catalog = s.catalog().await.map_err(safe)?;
    let (lifecycle, run_intent) = s.lifecycle().await.map_err(safe)?;
    Ok(Snapshot {
        catalog,
        lifecycle,
        run_intent,
        real_inference_enabled: false,
        credential_storage_enabled: false,
        automatic_run_enabled: false,
    })
}
#[tauri::command]
async fn save_world(state: State<'_, ApplicationService>, value: WorldDto) -> Result<(), String> {
    state
        .store
        .lock()
        .await
        .save_world_dto(value)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_place(state: State<'_, ApplicationService>, value: PlaceDto) -> Result<(), String> {
    state
        .store
        .lock()
        .await
        .save_place_dto(value)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_agent(state: State<'_, ApplicationService>, value: AgentDto) -> Result<(), String> {
    state
        .store
        .lock()
        .await
        .save_agent_dto(value)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_connection(
    state: State<'_, ApplicationService>,
    value: ConnectionDto,
) -> Result<(), String> {
    state
        .store
        .lock()
        .await
        .save_connection(value)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn save_profile(
    state: State<'_, ApplicationService>,
    value: ProfileDto,
) -> Result<(), String> {
    state
        .store
        .lock()
        .await
        .save_profile(value)
        .await
        .map_err(safe)
}
#[tauri::command]
async fn load_samples(state: State<'_, ApplicationService>) -> Result<(), String> {
    state.store.lock().await.load_samples().await.map_err(safe)
}
#[tauri::command]
async fn set_credential(
    state: State<'_, ApplicationService>,
    connection_id: String,
    secret: String,
) -> Result<(), String> {
    let _secret = Zeroizing::new(secret);
    let _actor = state.store.lock().await;
    let _ = connection_id;
    // Fail closed until product secret/IPC release verification completes G1.
    Err(safe(Error::GateClosed))
}
#[tauri::command]
async fn delete_credential(
    state: State<'_, ApplicationService>,
    connection_id: String,
) -> Result<(), String> {
    let _actor = state.store.lock().await;
    let _ = connection_id;
    Err(safe(Error::GateClosed))
}

pub fn run() {
    #[cfg(not(windows))]
    compile_error!("Native execution is Windows-only until G6 is satisfied");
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
            let store = tauri::async_runtime::block_on(async {
                let s = SqliteStore::open(&dir.join("mederium.db")).await?;
                s.recover().await?;
                Ok::<_, Error>(s)
            })
            .map_err(|_| std::io::Error::other("StorageRecoveryFailed"))?;
            app.manage(ApplicationService {
                store: Mutex::new(store),
                _lock: lock,
            });
            Ok(())
        })
        .run(tauri::generate_context!());
    if result.is_err() {
        eprintln!("Mederium could not open its local datastore or window.");
        std::process::exit(1);
    }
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
        delete_credential
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_command_registry_enforces_local_permissions_and_never_returns_a_secret() {
        let dir = std::env::temp_dir().join(format!("mederium-ipc-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let state = ApplicationService {
            store: Mutex::new(tauri::async_runtime::block_on(SqliteStore::memory()).unwrap()),
            _lock: DatastoreLock::acquire(&dir).unwrap(),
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
        let secret = "IPC-PRODUCT-DUMMY-NOT-A-KEY";
        let result=invoke("set_credential",serde_json::json!({"connectionId":"11111111-1111-4111-8111-111111111111","secret":secret}),local).unwrap_err();
        assert_eq!(result, serde_json::json!("GateClosed"));
        assert!(!snapshot.to_string().contains(secret));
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
