//! Tauri's world-set adapter. Selected paths stay in Native.
use super::{arguments, safe, ApplicationService, OperationContext, SystemClock, SystemRandom};
use crate::{
    generation2::world_set_v3::Receipt,
    resident_portability::dialogs::{choose_file, Selection},
    usage_export::ExportGuard,
    world_set::{
        native::{FileError, Preview, Review, WorldSetFiles},
        v3,
    },
};
use mederium_domain::Error;
use serde::Deserialize;
use tauri::State;
use uuid::Uuid;

pub(super) type WorldSets = WorldSetFiles<SystemClock, SystemRandom>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportTarget {
    operation_context: OperationContext,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImportTarget {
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
struct ReviewExport {
    preview_id: Uuid,
    selection: v3::Selection,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewImport {
    preview_id: Uuid,
    selection: v3::Selection,
    additional_copy: bool,
}

fn available(state: &ApplicationService) -> Result<(), String> {
    if state.world_set_available {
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

pub(super) async fn native_dialog<R: tauri::Runtime, T: Send + 'static>(
    window: &tauri::WebviewWindow<R>,
    dialog: impl FnOnce(isize) -> Result<T, Error> + Send + 'static,
) -> Result<T, String> {
    let owner = window.hwnd().map_err(|_| safe(Error::Storage))?.0 as isize;
    let (send, receive) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = send.send(dialog(owner));
        })
        .map_err(|_| safe(Error::Storage))?;
    receive
        .await
        .map_err(|_| safe(Error::Storage))?
        .map_err(safe)
}

#[tauri::command]
pub(super) async fn preview_world_set_export(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Preview, String> {
    let target: ExportTarget = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .world_sets
        .preview_export(target.operation_context)
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn review_world_set_export(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Review, String> {
    let args: ReviewExport = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .world_sets
        .review(args.preview_id, args.selection, false, true)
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
        .export(preview_id, async {
            native_dialog(&window, |owner| choose_file(owner, Selection::SaveWorldSet))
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
            .preview_sample(target.operation_context, &sample_id)
            .await
            .map(Some)
            .map_err(public_error);
    }
    state
        .world_sets
        .preview_import(target.operation_context, async {
            native_dialog(&window, |owner| choose_file(owner, Selection::OpenWorldSet))
                .await
                .map_err(|_| Error::Storage)
        })
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn review_world_set_import(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Review, String> {
    let args: ReviewImport = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .world_sets
        .review(args.preview_id, args.selection, args.additional_copy, false)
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
    let PreviewId { preview_id } = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .world_sets
        .accept(preview_id)
        .await
        .map_err(public_error)
}

#[cfg(test)]
#[test]
fn world_set_ipc_binds_an_explicit_selection_and_rejects_paths() {
    let preview = Uuid::new_v4();
    for args in [
        serde_json::json!({"previewId": preview}),
        serde_json::json!({"previewId": preview, "selection": {"definitions": []}}),
        serde_json::json!({"previewId": preview, "selection": {"definitions": [], "memory": null}}),
        serde_json::json!({"previewId": preview, "path": "invalid", "selection": {"definitions": [], "memory": []}}),
    ] {
        assert!(serde_json::from_value::<ReviewExport>(args).is_err());
    }
    assert!(serde_json::from_value::<ReviewExport>(serde_json::json!({
        "previewId": preview, "selection": {"definitions": [], "memory": []}
    }))
    .is_ok());
    assert!(serde_json::from_value::<PreviewId>(serde_json::json!({
        "previewId": preview, "selection": {"definitions": [], "memory": []}
    }))
    .is_err());
}
