//! Tauri's world-set adapter. Selected paths stay in Native.
use super::{arguments, safe, ApplicationService, OperationContext, SystemClock, SystemRandom};
use crate::{
    generation2::world_set_storage::{Receipt, Scope},
    resident_portability::dialogs::{choose_file, Selection},
    usage_export::ExportGuard,
    world_set::native::{FileError, MemoryReview, Preview, WorldSetFiles},
};
use mederium_domain::Error;
use serde::Deserialize;
use tauri::State;
use uuid::Uuid;

pub(super) type WorldSets = WorldSetFiles<SystemClock, SystemRandom>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Target {
    scope: Option<Scope>,
    operation_context: OperationContext,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImportTarget {
    scope: Option<Scope>,
    operation_context: OperationContext,
    sample_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewId {
    preview_id: Uuid,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Save {
    preview_id: Uuid,
    resident_keys: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewSave {
    preview_id: Uuid,
    resident_keys: Vec<String>,
    memory_keys: Vec<String>,
}

#[cfg(test)]
#[test]
fn world_set_save_ipc_requires_an_explicit_array_even_when_empty() {
    let preview = Uuid::new_v4();
    for args in [
        serde_json::json!({"previewId": preview}),
        serde_json::json!({"previewId": preview, "residentKeys": null}),
    ] {
        assert!(serde_json::from_value::<Save>(args).is_err());
    }
    let empty = serde_json::json!({"previewId": preview, "residentKeys": []});
    assert!(serde_json::from_value::<Save>(empty).is_ok());
    for invalid in [
        serde_json::json!({"previewId": preview, "residentKeys": []}),
        serde_json::json!({"previewId": preview, "residentKeys": [], "memoryKeys": null}),
        serde_json::json!({"previewId": preview, "memoryKeys": []}),
    ] {
        assert!(serde_json::from_value::<ReviewSave>(invalid).is_err());
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Accept {
    preview_id: Uuid,
    additional_copy: bool,
    name: Option<String>,
}

fn available(state: &ApplicationService) -> Result<(), String> {
    if state.resident_files_enabled {
        Ok(())
    } else {
        Err(safe(Error::GateClosed))
    }
}

fn public_error(error: FileError) -> String {
    match error {
        FileError::Domain(error) => safe(error),
        FileError::Expired => "WorldSetPreviewExpired".into(),
        FileError::TooLarge => "WorldSetTooLarge".into(),
        FileError::Format(code) => code.into(),
    }
}

#[tauri::command]
pub(super) async fn preview_world_set_export(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Preview, String> {
    let target: Target = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    let scope = target.scope.ok_or_else(|| safe(Error::InvalidInput))?;
    state
        .world_sets
        .preview_export(scope, target.operation_context)
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn export_world_set<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    let Save {
        preview_id,
        resident_keys,
    } = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .world_sets
        .export(preview_id, resident_keys, async {
            super::resident_files::native_dialog(&window, |owner| {
                choose_file(owner, Selection::SaveWorldSet)
            })
            .await
            .map_err(|_| Error::Storage)
        })
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn review_world_set_export(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<MemoryReview, String> {
    let args: ReviewSave = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .world_sets
        .review_memory_export(args.preview_id, args.resident_keys, args.memory_keys)
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn export_reviewed_world_set<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    let PreviewId { preview_id } = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .world_sets
        .export_reviewed_memory(preview_id, async {
            super::resident_files::native_dialog(&window, |owner| {
                choose_file(owner, Selection::SaveWorldSet)
            })
            .await
            .map_err(|_| Error::Storage)
        })
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn preview_world_set_import<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<Preview>, String> {
    let target: ImportTarget = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    if let Some(sample_id) = target.sample_id {
        return state
            .world_sets
            .preview_sample(target.scope, target.operation_context, &sample_id)
            .await
            .map(Some)
            .map_err(public_error);
    }
    state
        .world_sets
        .preview_import(target.scope, target.operation_context, async {
            super::resident_files::native_dialog(&window, |owner| {
                choose_file(owner, Selection::OpenWorldSet)
            })
            .await
            .map_err(|_| Error::Storage)
        })
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn cancel_world_set_preview(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let PreviewId { preview_id } = arguments(&request)?;
    available(&state)?;
    state.world_sets.cancel(preview_id).await;
    Ok(())
}

#[tauri::command]
pub(super) async fn accept_world_set(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Receipt, String> {
    let args: Accept = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .world_sets
        .accept(args.preview_id, args.additional_copy, args.name.as_deref())
        .await
        .map_err(public_error)
}

#[cfg(all(test, feature = "custom-protocol"))]
mod tests {
    use super::*;
    use crate::{
        application::{with_commands, NativeDriver},
        generation2::Generation2Store,
        resident_transfer::DestinationGuard,
        resource_driver::ResourceControl,
        world_set::{initial_memory_archive, sample_fixture},
    };
    use serde_json::{json, Value};
    use std::{
        collections::BTreeMap,
        sync::{atomic::AtomicBool, Arc},
    };
    use tauri::{async_runtime::block_on, test, Manager};

    #[test]
    fn world_set_memory_ipc_binds_an_explicit_plaintext_review_and_creates_a_stopped_world() {
        const BODY: &str = "[E001] IPC の合成本文\r\n📖";
        let scratch = tempfile::tempdir().unwrap();
        let fixture_file = scratch.path().join("fixture.mederium-world-set.zip");
        let output_file = scratch.path().join("reviewed.mederium-world-set.zip");
        let sample = sample_fixture("rain-window").unwrap().package;
        let resident = &sample.metadata.residents[0];
        let name = resident.name.clone();
        let world_bytes = initial_memory_archive::encode(
            &sample,
            &BTreeMap::from([(resident.resident_key.clone(), BODY.to_owned())]),
        )
        .unwrap();
        std::fs::write(&fixture_file, world_bytes).unwrap();
        let driver = block_on(async {
            let store = Arc::new(Generation2Store::open(scratch.path()).await.unwrap());
            let driver = NativeDriver::new(store, SystemClock::default(), SystemRandom)
                .await
                .unwrap();
            driver.control(ResourceControl::Stop, false).await.unwrap();
            driver
        });
        let app = with_commands(test::mock_builder())
            .manage(ApplicationService {
                driver: driver.clone(),
                world_sets: WorldSets::new(driver.clone()),
                native_inference_ready: false,
                credential_storage_ready: false,
                resident_files_enabled: true,
                resident_import_previews: Default::default(),
                browser_storage_disabled: Arc::new(AtomicBool::new(true)),
                #[cfg(not(feature = "diagnostic-dev"))]
                observation_open: Default::default(),
            })
            .build(tauri::generate_context!())
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let other_window = tauri::WebviewWindowBuilder::new(&app, "other", Default::default())
            .build()
            .unwrap();
        let invoke_from =
            |window: &tauri::WebviewWindow<test::MockRuntime>, cmd: &str, body: Value| {
                test::get_ipc_response(
                    window,
                    tauri::webview::InvokeRequest {
                        cmd: cmd.into(),
                        callback: tauri::ipc::CallbackFn(0),
                        error: tauri::ipc::CallbackFn(1),
                        url: "http://tauri.localhost".parse().unwrap(),
                        body: tauri::ipc::InvokeBody::Json(body),
                        headers: Default::default(),
                        invoke_key: test::INVOKE_KEY.into(),
                    },
                )
                .map(|response| response.deserialize::<Value>().unwrap())
            };
        let invoke = |cmd, body| invoke_from(&window, cmd, body);
        let service = app.state::<ApplicationService>();
        // The file chooser is the only boundary replaced by the synthetic path.
        let import = block_on(service.world_sets.preview_import(
            None,
            driver.operation_context(),
            async { Ok(Some(fixture_file.clone())) },
        ))
        .unwrap()
        .unwrap();
        let public_import = serde_json::to_value(&import).unwrap();
        assert_eq!(public_import["includesPrivateMemory"], true);
        assert!(!public_import.to_string().contains("IPC の合成本文"));
        let import_args = json!({"previewId": import.id, "additionalCopy": false});
        let accepted = invoke("accept_world_set", import_args.clone()).unwrap();
        assert_eq!(invoke("accept_world_set", import_args).unwrap(), accepted);
        let scope: Scope = serde_json::from_value(json!({
            "worldId": accepted["worldId"], "worldRevision": 1, "placeId": accepted["placeId"], "placeRevision": 1,
        })).unwrap();
        block_on(async {
            let store = driver.store();
            assert!(store.catalog().await.unwrap().world.is_none());
            let (resident, place_present, profile): (String, bool, Option<String>) = sqlx::query_as(
                "SELECT a.id, m.present, a.model_profile_id FROM agents a JOIN memberships m ON m.agent_id=a.id
                 WHERE a.world_id=? AND a.data->>'name'=?",
            ).bind(&scope.world_id).bind(&name).fetch_one(&store.resources().pool).await.unwrap();
            assert!(!place_present && profile.is_none());
            let active = store
                .native_catalog()
                .active_memory(&resident)
                .await
                .unwrap();
            assert_eq!(active.summary, BODY);
            let network_facts: i64 = sqlx::query_scalar(
                "SELECT (SELECT count(*) FROM resource_executions) + (SELECT count(*) FROM resource_dispatch_claims)",
            ).fetch_one(&store.resources().pool).await.unwrap();
            assert_eq!(network_facts, 0);
            driver
                .select_observation_scope(
                    &DestinationGuard {
                        world_id: scope.world_id.clone(),
                        world_revision: 1,
                        place_id: scope.place_id.clone(),
                        place_revision: 1,
                    },
                    &driver.operation_context(),
                )
                .await
                .unwrap();
        });
        let preview = invoke(
            "preview_world_set_export",
            json!({
                "scope": {
                    "worldId": scope.world_id, "worldRevision": scope.world_revision,
                    "placeId": scope.place_id, "placeRevision": scope.place_revision,
                },
                "operationContext": driver.operation_context(),
            }),
        )
        .unwrap();
        let resident_key = preview["places"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|place| place["residents"].as_array().unwrap())
            .find(|resident| resident["name"] == name)
            .unwrap()["selectionKey"]
            .clone();
        let invalid = json!({"previewId": preview["id"], "residentKeys": [resident_key.clone()]});
        assert!(invoke("review_world_set_export", invalid).is_err());
        let selection = json!({
            "previewId": preview["id"], "residentKeys": [resident_key.clone()], "memoryKeys": [resident_key.clone()],
        });
        let review = invoke("review_world_set_export", selection.clone()).unwrap();
        for (command, args) in [
            ("review_world_set_export", selection),
            (
                "export_reviewed_world_set",
                json!({"previewId": Uuid::nil()}),
            ),
        ] {
            let rejection = invoke_from(&other_window, command, args).unwrap_err();
            assert!(
                rejection.as_str().is_some_and(|message| {
                    message.starts_with(&format!("{command} not allowed on window \"other\","))
                        || message == format!("Command {command} not allowed by ACL")
                }),
                "{command}: {rejection}"
            );
        }
        assert_eq!(review["plainZip"], true);
        assert_eq!(review["includesPrivateMemory"], true);
        assert_eq!(review["residents"][0]["name"], name);
        assert_eq!(review["residents"][0]["selectionKey"], resident_key);
        assert!(!review.to_string().contains("IPC の合成本文"));
        let id = Uuid::parse_str(review["id"].as_str().unwrap()).unwrap();
        assert!(block_on(
            service
                .world_sets
                .export_reviewed_memory(id, async { Ok(Some(output_file.clone())) })
        )
        .unwrap());
        let exported =
            initial_memory_archive::decode(&std::fs::read(&output_file).unwrap()).unwrap();
        assert_eq!(exported.package().metadata.residents.len(), 1);
        assert_eq!(exported.body(resident_key.as_str().unwrap()), Some(BODY));
    }
}
