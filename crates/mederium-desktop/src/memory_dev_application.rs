//! Independent developer entry: fixed developer store, read-only IPC, no driver.
use crate::memory::inspector::{
    InspectorAgent, InspectorDetail, InspectorStepDetail, MemoryInspector,
};
use std::sync::Arc;
use tauri::{Manager, State};
struct InspectorService(Option<MemoryInspector>);
fn unavailable<T>(result: Result<T, mederium_domain::Error>) -> Result<T, String> {
    result.map_err(|_| "DeveloperDataUnavailable".into())
}
#[tauri::command]
async fn dev_memory_agents(
    state: State<'_, InspectorService>,
) -> Result<Vec<InspectorAgent>, String> {
    let inspector = state.0.as_ref().ok_or("DeveloperDataUnavailable")?;
    unavailable(inspector.agents().await)
}
#[tauri::command]
async fn dev_memory_detail(
    state: State<'_, InspectorService>,
    agent_id: String,
    job_id: Option<String>,
    source_after: Option<i64>,
    experience_after: i64,
) -> Result<InspectorDetail, String> {
    let inspector = state.0.as_ref().ok_or("DeveloperDataUnavailable")?;
    unavailable(
        inspector
            .detail(&agent_id, job_id.as_deref(), source_after, experience_after)
            .await,
    )
}
#[tauri::command]
async fn dev_memory_step(
    state: State<'_, InspectorService>,
    step_id: String,
) -> Result<InspectorStepDetail, String> {
    let inspector = state.0.as_ref().ok_or("DeveloperDataUnavailable")?;
    unavailable(inspector.step(&step_id).await)
}
fn context<R: tauri::Runtime>(
    mut context: tauri::Context<R>,
) -> Result<tauri::Context<R>, std::io::Error> {
    if cfg!(debug_assertions) {
        let id = env!("MEDERIUM_WORKTREE_ID");
        if id.len() != 64 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(std::io::Error::other("DeveloperIdentityUnavailable"));
        }
        context.config_mut().app.app_directories_override =
            Some(tauri::utils::config::AppDirectoriesOverride::Root(
                format!("$DATA/dev.mederium.memory-inspector/worktrees/{id}").into(),
            ));
    }
    Ok(context)
}
fn commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        dev_memory_agents,
        dev_memory_detail,
        dev_memory_step
    ])
}
pub fn run() {
    #[cfg(not(windows))]
    compile_error!("Developer desktop validation is Windows-only");
    let context = context(tauri::generate_context!("tauri.memory-dev.conf.json"))
        .expect("DeveloperStorageIsolationUnavailable");
    let result = commands(tauri::Builder::default())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("developer-navigation-guard")
                .on_navigation(|_, url| {
                    crate::webview_security::allowed_navigation(url, cfg!(debug_assertions))
                })
                .build(),
        )
        .setup(|app| {
            app.manage(crate::profile::ProfileRun::from_environment(
                &app.path().app_data_dir()?.join("profiles-dev"),
            ));
            let path = app
                .path()
                .app_data_dir()?
                .join("generation-2")
                .join("mederium.db");
            let inspector =
                tauri::async_runtime::block_on(MemoryInspector::open_read_only(&path)).ok();
            app.manage(InspectorService(inspector));
            let window = app
                .get_webview_window("dev-memory")
                .ok_or_else(|| std::io::Error::other("DeveloperWindowMissing"))?;
            #[cfg(windows)]
            crate::webview_security::install(
                &window,
                Arc::new(std::sync::atomic::AtomicBool::new(false)),
            )
            .map_err(|_| std::io::Error::other("DeveloperBrowserStorageUnavailable"))?;
            Ok(())
        })
        .run(context);
    if result.is_err() {
        eprintln!("DeveloperInspectorUnavailable");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn developer_registry_and_storage_are_separate_and_only_reads_are_registered() {
        let webview_data = tempfile::tempdir().unwrap();
        let app = commands(tauri::test::mock_builder())
            .manage(InspectorService(None))
            .build(context(tauri::generate_context!("tauri.memory-dev.conf.json")).unwrap())
            .unwrap();
        let root = app.path().app_data_dir().unwrap();
        assert_eq!(app.config().identifier, "dev.mederium.memory-inspector");
        assert!(root
            .to_string_lossy()
            .contains("dev.mederium.memory-inspector"));
        assert!(!root.to_string_lossy().contains("dev.mederium.desktop"));
        assert_eq!(app.path().app_config_dir().unwrap(), root);
        let window = tauri::WebviewWindowBuilder::new(&app, "dev-memory", Default::default())
            .data_directory(webview_data.path().join("dev-memory"))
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
        assert_eq!(
            invoke(
                "dev_memory_agents",
                serde_json::json!({}),
                "http://tauri.localhost"
            )
            .unwrap_err(),
            serde_json::json!("DeveloperDataUnavailable")
        );
        assert!(invoke(
            "dev_memory_agents",
            serde_json::json!({}),
            "https://remote.invalid"
        )
        .is_err());
        let other_window =
            tauri::WebviewWindowBuilder::new(&app, "other-window", Default::default())
                .data_directory(webview_data.path().join("other-window"))
                .build()
                .unwrap();
        assert!(tauri::test::get_ipc_response(
            &other_window,
            tauri::webview::InvokeRequest {
                cmd: "dev_memory_agents".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "http://tauri.localhost".parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(serde_json::json!({})),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            }
        )
        .is_err());
        for cmd in [
            "snapshot",
            "save_world",
            "set_credential",
            "reconcile_execution",
            "simulation_control",
            "review_memory_recovery",
        ] {
            assert!(invoke(cmd, serde_json::json!({}), "http://tauri.localhost").is_err());
        }
    }
}
