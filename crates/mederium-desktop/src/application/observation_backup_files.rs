//! Tauri's observation-backup adapter. Selected paths stay in Native.
use super::{arguments, safe, ApplicationService, OperationContext};
use crate::{
    generation2::{observation_backup_accept::Receipt, world_set_storage::Scope},
    observation_backup::native::{ObservationBackupFiles, Preview},
    resident_portability::dialogs::{choose_file, Selection},
    usage_export::ExportGuard,
    world_set::native::FileError,
};
use mederium_domain::Error;
use serde::Deserialize;
use tauri::State;
use uuid::Uuid;

pub(super) type ObservationBackups =
    ObservationBackupFiles<super::SystemClock, super::SystemRandom>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Target {
    scope: Option<Scope>,
    operation_context: OperationContext,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewId {
    preview_id: Uuid,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Accept {
    preview_id: Uuid,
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
        FileError::Expired => "ObservationBackupPreviewExpired".into(),
        FileError::TooLarge => "ObservationBackupTooLarge".into(),
        FileError::Format(code) => code.into(),
        FileError::AlreadyStarted => "ObservationBackupPreviewAlreadyStarted".into(),
    }
}

#[tauri::command]
pub(super) async fn preview_observation_backup_export(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Preview, String> {
    let target: Target = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    let scope = target.scope.ok_or_else(|| safe(Error::InvalidInput))?;
    state
        .observation_backups
        .preview_export(scope, target.operation_context)
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn export_observation_backup<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    let PreviewId { preview_id } = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .observation_backups
        .export(preview_id, async {
            super::resident_files::native_dialog(&window, |owner| {
                choose_file(owner, Selection::SaveObservationBackup)
            })
            .await
            .map_err(|_| Error::Storage)
        })
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn preview_observation_backup_import<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<Preview>, String> {
    let target: Target = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .observation_backups
        .preview_import(target.scope, target.operation_context, async {
            super::resident_files::native_dialog(&window, |owner| {
                choose_file(owner, Selection::OpenObservationBackup)
            })
            .await
            .map_err(|_| Error::Storage)
        })
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn cancel_observation_backup_preview(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let PreviewId { preview_id } = arguments(&request)?;
    available(&state)?;
    state
        .observation_backups
        .cancel(preview_id)
        .await
        .map_err(public_error)
}

#[tauri::command]
pub(super) async fn accept_observation_backup(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Receipt, String> {
    let args: Accept = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    state
        .observation_backups
        .accept(args.preview_id, args.name.as_deref())
        .await
        .map_err(public_error)
}
