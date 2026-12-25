//! Native-owned file selection and confirmation for definition-only world sets.
use super::{arguments, safe, ApplicationService, OperationContext};
use crate::{
    generation2::world_set_storage::{Acceptance, Receipt, Scope},
    resident_portability::{
        dialogs::{choose_file, Selection},
        files,
    },
    usage_export::ExportGuard,
    world_set::{self, CheckedPackage, MemoryCapacity, Package, Stamina},
};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use tauri::State;
use tokio::sync::Mutex;
use uuid::Uuid;

const PREVIEW_TTL_MS: u64 = 300_000;
pub(super) type Previews = Arc<Mutex<Option<Pending>>>;

pub(super) struct Pending {
    id: Uuid,
    context: OperationContext,
    expires: u64,
    action: Action,
}

enum Action {
    Export {
        scope: Scope,
        revisions: Vec<(String, i64)>,
        digest: String,
    },
    Import {
        scope: Option<Scope>,
        package: Box<CheckedPackage>,
        existing: bool,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Preview {
    id: Uuid,
    version: u32,
    name: String,
    places: Vec<PlacePreview>,
    same_name: bool,
    existing: Option<Receipt>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlacePreview {
    name: String,
    initial: bool,
    residents: Vec<ResidentPreview>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResidentPreview {
    name: String,
    stamina_assessed: bool,
    memory_assessed: bool,
}

impl Preview {
    fn new(id: Uuid, package: &Package) -> Self {
        let metadata = &package.metadata;
        Self {
            id,
            version: 1,
            name: metadata.name.clone(),
            places: metadata
                .places
                .iter()
                .map(|place| PlacePreview {
                    name: place.name.clone(),
                    initial: metadata.initial_place_key == place.place_key,
                    residents: metadata
                        .residents
                        .iter()
                        .filter(|resident| resident.place_key == place.place_key)
                        .map(|resident| ResidentPreview {
                            name: resident.name.clone(),
                            stamina_assessed: matches!(
                                resident.initial_profile.stamina,
                                Stamina::Assessed { .. }
                            ),
                            memory_assessed: matches!(
                                resident.initial_profile.memory,
                                MemoryCapacity::Assessed { .. }
                            ),
                        })
                        .collect(),
                })
                .collect(),
            same_name: false,
            existing: None,
        }
    }
}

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

async fn remember(
    state: &ApplicationService,
    id: Uuid,
    context: OperationContext,
    action: Action,
) -> Result<(), String> {
    let mut slot = state.world_set_previews.lock().await;
    state
        .driver
        .check_world_set_context(&context)
        .map_err(safe)?;
    let expires = state
        .driver
        .world_set_now()
        .checked_add(PREVIEW_TTL_MS)
        .ok_or_else(|| safe(Error::Overflow))?;
    *slot = Some(Pending {
        id,
        context,
        expires,
        action,
    });
    let previews = state.world_set_previews.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(PREVIEW_TTL_MS)).await;
        clear(&previews, id).await;
    });
    Ok(())
}

async fn clear(slot: &Previews, id: Uuid) {
    let mut slot = slot.lock().await;
    if slot.as_ref().is_some_and(|preview| preview.id == id) {
        *slot = None;
    }
}

async fn pending(state: &ApplicationService, id: Uuid) -> Result<Option<Pending>, String> {
    let mut slot = state.world_set_previews.lock().await;
    if slot.as_ref().is_none_or(|current| current.id != id) {
        return Ok(None);
    }
    let current = slot.take().ok_or_else(|| safe(Error::InvariantViolation))?;
    if state.driver.world_set_now() >= current.expires {
        return Err("WorldSetPreviewExpired".into());
    }
    state
        .driver
        .check_world_set_context(&current.context)
        .map_err(safe)?;
    Ok(Some(current))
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
    let id = Uuid::new_v4();
    let capture = state
        .driver
        .capture_world_definitions(&scope, id, &target.operation_context)
        .await
        .map_err(safe)?;
    let preview = Preview::new(id, &capture.package);
    let digest = tokio::task::spawn_blocking(move || {
        world_set::encode(&capture.package).map(|bytes| world_set::sha256(&bytes))
    })
    .await
    .map_err(|_| safe(Error::Storage))?
    .map_err(safe)?;
    remember(
        &state,
        id,
        target.operation_context,
        Action::Export {
            scope,
            revisions: capture.revisions,
            digest,
        },
    )
    .await?;
    Ok(preview)
}

#[tauri::command]
pub(super) async fn export_world_set<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    let PreviewId { preview_id } = arguments(&request)?;
    available(&state)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    let preview = pending(&state, preview_id)
        .await?
        .ok_or("WorldSetPreviewExpired")?;
    let Action::Export {
        scope,
        revisions,
        digest,
    } = preview.action
    else {
        return Err(safe(Error::InvalidInput));
    };
    let Some(path) = super::resident_files::native_dialog(&window, |owner| {
        choose_file(owner, Selection::SaveWorldSet)
    })
    .await?
    else {
        return Ok(false);
    };
    let capture = state
        .driver
        .capture_world_definitions(&scope, preview.id, &preview.context)
        .await
        .map_err(safe)?;
    if capture.revisions != revisions {
        return Err(safe(Error::Conflict));
    }
    let driver = state.driver.clone();
    tokio::task::spawn_blocking(move || -> Result<bool, String> {
        let bytes = world_set::encode(&capture.package).map_err(safe)?;
        if world_set::sha256(&bytes) != digest {
            return Err(safe(Error::Conflict));
        }
        world_set::decode(&bytes).map_err(safe)?;
        files::publish_checked(Some(&path), &bytes, || {
            if driver.world_set_now() >= preview.expires {
                return Err(Error::GateClosed);
            }
            driver.check_world_set_context(&preview.context)
        })
        .map_err(safe)
    })
    .await
    .map_err(|_| safe(Error::Storage))?
}

#[tauri::command]
pub(super) async fn preview_world_set_import<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<Preview>, String> {
    let target: Target = arguments(&request)?;
    available(&state)?;
    state
        .driver
        .check_world_set_context(&target.operation_context)
        .map_err(safe)?;
    let _guard = ExportGuard::acquire().map_err(safe)?;
    *state.world_set_previews.lock().await = None;
    let Some(path) = super::resident_files::native_dialog(&window, |owner| {
        choose_file(owner, Selection::OpenWorldSet)
    })
    .await?
    else {
        return Ok(None);
    };
    let package = tokio::task::spawn_blocking(move || {
        let bytes =
            files::read_selected_with_limit(&path, world_set::FILE_LIMIT).map_err(|error| {
                if error == Error::InvalidInput {
                    "WorldSetTooLarge".into()
                } else {
                    safe(error)
                }
            })?;
        world_set::decode(&bytes).map_err(|error| {
            world_set::format_hint(&bytes).map_or_else(|| safe(error), str::to_owned)
        })
    })
    .await
    .map_err(|_| safe(Error::Storage))??;
    let (same_name, existing) = state
        .driver
        .inspect_world_set(&package, target.scope.as_ref(), &target.operation_context)
        .await
        .map_err(safe)?;
    let id = Uuid::new_v4();
    let mut preview = Preview::new(id, &package.package);
    preview.same_name = same_name;
    preview.existing = existing;
    remember(
        &state,
        id,
        target.operation_context,
        Action::Import {
            scope: target.scope,
            package: Box::new(package),
            existing: preview.existing.is_some(),
        },
    )
    .await?;
    Ok(Some(preview))
}

#[tauri::command]
pub(super) async fn cancel_world_set_preview(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let PreviewId { preview_id } = arguments(&request)?;
    available(&state)?;
    clear(&state.world_set_previews, preview_id).await;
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
    let Some(preview) = pending(&state, args.preview_id).await? else {
        return state
            .driver
            .store()
            .world_set_operation_receipt(args.preview_id)
            .await
            .map_err(safe)?
            .ok_or_else(|| "WorldSetPreviewExpired".into());
    };
    let Action::Import {
        scope,
        package,
        existing,
    } = preview.action
    else {
        return Err(safe(Error::InvalidInput));
    };
    if args.additional_copy != existing {
        return Err(safe(Error::Conflict));
    }
    let acceptance = Acceptance {
        operation: preview.id,
        scope: scope.as_ref(),
        additional_copy: args.additional_copy,
        name: args.name.as_deref(),
    };
    state
        .driver
        .accept_world_definitions(&package, acceptance, &preview.context, preview.expires)
        .await
        .map_err(safe)
}
