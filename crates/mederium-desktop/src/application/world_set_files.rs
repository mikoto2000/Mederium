//! Tauri's world-set adapter. Selected paths stay in Native.
use super::{arguments, safe, ApplicationService, OperationContext, SystemClock, SystemRandom};
use crate::{
    generation2::world_set_storage::{Receipt, Scope},
    resident_portability::dialogs::{choose_file, Selection},
    usage_export::ExportGuard,
    world_set::native::{FileError, Preview, WorldSetFiles},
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
