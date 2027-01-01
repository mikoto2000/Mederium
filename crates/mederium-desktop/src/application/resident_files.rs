use super::{arguments, safe, ApplicationService, OperationContext};
use crate::{
    generation2::Generation2Store,
    resident_portability::{
        decode_resident_file,
        dialogs::{choose_file, Selection},
        encode_captured_remembered, encode_definition,
        files::{self, FileKind},
        preview::PreviewSlot,
        RejectedResidentFile, ResidentFile,
    },
    resident_transfer::{
        AcceptanceReceipt, DefinitionPackage, DestinationGuard, PackageCopy, RememberedPackage,
        ResidentDefinition, ResidentIntake, SourceGuard,
    },
};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::State;
use tokio::sync::Mutex;
use uuid::Uuid;

pub(super) type ImportPreviews = Arc<Mutex<PreviewSlot<PendingImport>>>;
const PREVIEW_TTL: Duration = Duration::from_secs(300);
/// Public error code for a legacy passphrase-protected file or an unsupported
/// resident format pair. The selected file is never decrypted or changed.
const UNSUPPORTED_RESIDENT_FILE: &str = "UnsupportedResidentFile";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FileTarget {
    world_id: String,
    world_revision: i64,
    place_id: String,
    place_revision: i64,
    operation_context: OperationContext,
}

impl FileTarget {
    fn destination(&self) -> DestinationGuard {
        DestinationGuard {
            world_id: self.world_id.clone(),
            world_revision: self.world_revision,
            place_id: self.place_id.clone(),
            place_revision: self.place_revision,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportArgs {
    target: FileTarget,
    resident_id: String,
    resident_revision: i64,
    kind: ExportKind,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ExportKind {
    Definition,
    Copy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewArgs {
    target: ImportTarget,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ImportTarget {
    Scoped(FileTarget),
    Independent(IndependentImport),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct IndependentImport {
    operation_context: OperationContext,
}

impl ImportTarget {
    fn context(&self) -> &OperationContext {
        match self {
            Self::Scoped(target) => &target.operation_context,
            Self::Independent(target) => &target.operation_context,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AcceptArgs {
    preview_id: String,
    additional_copy: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CancelArgs {
    preview_id: String,
}

pub(super) struct PendingImport {
    target: ImportTarget,
    package: ImportPackage,
    known_receipt: Option<Uuid>,
}

enum ImportPackage {
    Definition(DefinitionPackage),
    Remembered(Box<RememberedPackage>),
    RememberedWithProvenance(Box<crate::resident_transfer::initial_memory::Package>),
}

impl ImportPackage {
    fn intake(&self) -> ResidentIntake<'_> {
        match self {
            Self::Definition(package) => ResidentIntake::Definition(package),
            Self::Remembered(package) => ResidentIntake::Remembered(package),
            Self::RememberedWithProvenance(package) => ResidentIntake::WithInitial(package),
        }
    }
    fn definition(&self) -> &ResidentDefinition {
        match self {
            Self::Definition(package) => &package.definition,
            Self::Remembered(package) => &package.resident.definition,
            Self::RememberedWithProvenance(package) => &package.base().resident.definition,
        }
    }

    async fn first_registration(
        &self,
        store: &Generation2Store,
    ) -> Result<Option<AcceptanceReceipt>, Error> {
        match self {
            Self::Definition(package) => store.known_definition_file(package).await,
            Self::Remembered(package) => store.known_remembered_file(package).await,
            Self::RememberedWithProvenance(package) => {
                store.known_resident_with_initial(package).await
            }
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Definition(_) => "definition",
            Self::Remembered(_) | Self::RememberedWithProvenance(_) => "copy",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Preview {
    id: String,
    kind: &'static str,
    name: String,
    soul: String,
    icon_data_url: Option<String>,
    world_name: Option<String>,
    place_name: Option<String>,
    same_name: bool,
    existing: Option<Registration>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Registration {
    resident_id: String,
    world_id: Option<String>,
    place_id: Option<String>,
    world_name: Option<String>,
    place_name: Option<String>,
    deleted: bool,
}

impl From<AcceptanceReceipt> for Registration {
    fn from(receipt: AcceptanceReceipt) -> Self {
        Self {
            resident_id: receipt.resident_id,
            world_id: receipt.world_id,
            place_id: receipt.place_id,
            world_name: receipt.world_name,
            place_name: receipt.place_name,
            deleted: receipt.deleted,
        }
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
pub(super) async fn export_resident_file<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<bool, String> {
    let args: ExportArgs = arguments(&request)?;
    if !state.resident_files_enabled {
        return Err(safe(Error::GateClosed));
    }
    let _dialog = crate::usage_export::ExportGuard::acquire().map_err(safe)?;
    let Some(path) = native_dialog(&window, |owner| choose_file(owner, Selection::Save)).await?
    else {
        return Ok(false);
    };
    let task = match args.kind {
        ExportKind::Definition => {
            let (definition, origin) = state
                .driver
                .capture_definition_file(
                    &args.target.destination(),
                    &args.target.operation_context,
                    &args.resident_id,
                    args.resident_revision,
                )
                .await
                .map_err(safe)?;
            tokio::task::spawn_blocking(move || {
                let bytes = encode_definition(&Uuid::new_v4().to_string(), &definition, &origin)?;
                files::publish(Some(&path), &bytes)
            })
        }
        ExportKind::Copy => {
            let captured = state
                .driver
                .capture_resident_with_initial(
                    &SourceGuard {
                        scope: args.target.destination(),
                        resident_id: args.resident_id,
                        resident_revision: args.resident_revision,
                    },
                    &args.target.operation_context,
                )
                .await
                .map_err(safe)?;
            tokio::task::spawn_blocking(move || {
                let id = Uuid::new_v4();
                if captured.requires_v3()? {
                    let bytes = crate::resident_portability::initial_memory::encode(id, &captured)?;
                    files::publish(Some(&path), &bytes)
                } else {
                    let bytes = encode_captured_remembered(id, &captured.base)?;
                    files::publish(Some(&path), &bytes)
                }
            })
        }
    };
    task.await.map_err(|_| safe(Error::Storage))?.map_err(safe)
}

#[tauri::command]
pub(super) async fn preview_resident_file<R: tauri::Runtime>(
    state: State<'_, ApplicationService>,
    window: tauri::WebviewWindow<R>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<Preview>, String> {
    let args: PreviewArgs = arguments(&request)?;
    if !state.resident_files_enabled {
        return Err(safe(Error::GateClosed));
    }
    let _dialog = crate::usage_export::ExportGuard::acquire().map_err(safe)?;
    let Some(path) =
        native_dialog(&window, |owner| choose_file(owner, Selection::OpenPackage)).await?
    else {
        return Ok(None);
    };
    let bytes = tokio::task::spawn_blocking(move || files::read_selected(&path, FileKind::Memory))
        .await
        .map_err(|_| safe(Error::Storage))?
        .map_err(safe)?;
    // The manifest pair decides the scope. Legacy passphrase files and older
    // memory formats are reported as unsupported without decrypting or converting.
    let package = tokio::task::spawn_blocking(move || -> Result<ImportPackage, String> {
        match decode_resident_file(&bytes) {
            Ok(ResidentFile::Definition(package)) => package
                .into_shared()
                .map(ImportPackage::Definition)
                .map_err(safe),
            Ok(ResidentFile::Remembered(file)) => {
                Ok(ImportPackage::Remembered(Box::new(file.package)))
            }
            Ok(ResidentFile::RememberedWithProvenance(package)) => {
                Ok(ImportPackage::RememberedWithProvenance(package))
            }
            Err(RejectedResidentFile::Unsupported) => Err(UNSUPPORTED_RESIDENT_FILE.to_owned()),
            Err(RejectedResidentFile::Invalid) => Err(safe(Error::InvalidInput)),
        }
    })
    .await
    .map_err(|_| safe(Error::Storage))??;
    if let ImportTarget::Scoped(target) = &args.target {
        state
            .driver
            .definition_file_catalog(&target.destination(), &target.operation_context)
            .await
            .map_err(safe)?;
    }
    let same_name = state
        .driver
        .preview_unaffiliated_resident(&package.definition().name, args.target.context())
        .await
        .map_err(safe)?;
    let existing = package
        .first_registration(state.driver.store())
        .await
        .map_err(safe)?;
    let known_receipt = existing.as_ref().map(|receipt| receipt.acceptance_id);
    let id = Uuid::new_v4().to_string();
    let definition = package.definition();
    let preview = Preview {
        id: id.clone(),
        kind: package.kind(),
        name: definition.name.clone(),
        soul: definition.soul.clone(),
        icon_data_url: definition.icon_data_url.clone(),
        world_name: None,
        place_name: None,
        same_name,
        existing: existing.map(Registration::from),
    };
    let expiry = Instant::now() + PREVIEW_TTL;
    state
        .resident_import_previews
        .lock()
        .await
        .replace(
            id,
            expiry,
            PendingImport {
                target: args.target,
                package,
                known_receipt,
            },
        )
        .map_err(safe)?;
    let previews = Arc::downgrade(&state.resident_import_previews);
    tokio::spawn(async move {
        tokio::time::sleep_until(expiry.into()).await;
        if let Some(previews) = previews.upgrade() {
            previews.lock().await.expire(Instant::now());
        }
    });
    Ok(Some(preview))
}

#[tauri::command]
pub(super) async fn cancel_resident_file_preview(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let args: CancelArgs = arguments(&request)?;
    if !state.resident_files_enabled || !crate::resident_portability::valid_uuid(&args.preview_id) {
        return Err(safe(Error::InvalidInput));
    }
    state
        .resident_import_previews
        .lock()
        .await
        .cancel(&args.preview_id);
    Ok(())
}

#[tauri::command]
pub(super) async fn accept_resident_file(
    state: State<'_, ApplicationService>,
    request: tauri::ipc::Request<'_>,
) -> Result<Registration, String> {
    let args: AcceptArgs = arguments(&request)?;
    if !state.resident_files_enabled || !crate::resident_portability::valid_uuid(&args.preview_id) {
        return Err(safe(Error::InvalidInput));
    }
    let id = Uuid::parse_str(&args.preview_id).map_err(|_| safe(Error::InvalidInput))?;
    let pending = state
        .resident_import_previews
        .lock()
        .await
        .take(&args.preview_id, Instant::now());
    let receipt = match pending {
        Ok(pending) if pending.known_receipt.is_some() && !args.additional_copy => {
            if let ImportTarget::Scoped(target) = &pending.target {
                state
                    .driver
                    .definition_file_catalog(&target.destination(), &target.operation_context)
                    .await
                    .map_err(safe)?;
            }
            state
                .driver
                .preview_unaffiliated_resident(
                    &pending.package.definition().name,
                    pending.target.context(),
                )
                .await
                .map_err(safe)?;
            pending
                .package
                .first_registration(state.driver.store())
                .await
                .map_err(safe)?
                .ok_or_else(|| safe(Error::Conflict))?
        }
        Ok(pending) => {
            let copy = if args.additional_copy {
                PackageCopy::Additional(pending.known_receipt.ok_or_else(|| safe(Error::Conflict))?)
            } else {
                PackageCopy::Existing
            };
            if let ImportTarget::Scoped(target) = &pending.target {
                state
                    .driver
                    .definition_file_catalog(&target.destination(), &target.operation_context)
                    .await
                    .map_err(safe)?;
            }
            state
                .driver
                .accept_unaffiliated_resident(
                    id,
                    pending.package.intake(),
                    copy,
                    pending.target.context(),
                )
                .await
                .map_err(safe)?
        }
        Err(_) => state
            .driver
            .store()
            .known_file_operation(id, args.additional_copy)
            .await
            .map_err(safe)?
            .ok_or_else(|| safe(Error::Conflict))?,
    };
    Ok(receipt.into())
}

#[cfg(all(test, feature = "custom-protocol"))]
mod tests {
    use super::*;
    use crate::{
        application::{with_commands, NativeDriver},
        catalog::{sample_draft, PlaceDto, WorldDto},
        resident_portability::{decode_definition, Definition, DefinitionOrigin},
        resource_driver::ResourceControl,
        runtime::{SystemClock, SystemRandom},
    };
    use serde_json::{json, Value};
    use std::sync::atomic::AtomicBool;
    use tauri::{async_runtime::block_on, test};

    async fn open(path: &std::path::Path) -> Arc<NativeDriver> {
        let store = Arc::new(Generation2Store::open(path).await.unwrap());
        let driver = NativeDriver::new(store, SystemClock::default(), SystemRandom)
            .await
            .unwrap();
        driver.control(ResourceControl::Stop, false).await.unwrap();
        driver
    }

    #[test]
    fn native_repeat_confirmation_after_restart_checks_scope_without_mutating() {
        let scratch = tempfile::tempdir().unwrap();
        let selected_file = scratch.path().join("fixture.mederium-resident.zip");
        let payload = encode_definition(
            &Uuid::new_v4().to_string(),
            &Definition {
                name: "確認試験の住人".into(),
                soul: "庭の合成設定".into(),
                icon_png: None,
            },
            &DefinitionOrigin {
                source_store_id: Uuid::new_v4().to_string(),
                source_world_id: Uuid::new_v4().to_string(),
                source_resident_id: Uuid::new_v4().to_string(),
                source_place_id: None,
            },
        )
        .unwrap();
        assert!(files::publish(Some(&selected_file), &payload).unwrap());
        let reopen_file = || {
            let payload = files::read_selected(&selected_file, FileKind::Definition).unwrap();
            decode_definition(&payload).unwrap().into_shared().unwrap()
        };
        let lost_operation = Uuid::new_v4();
        let original: DestinationGuard = block_on(async {
            let driver = open(scratch.path()).await;
            driver.register_samples(sample_draft()).await.unwrap();
            let catalog = driver.store().catalog().await.unwrap();
            let world = catalog.world.unwrap();
            let place = catalog.place.unwrap();
            let first = DestinationGuard {
                world_id: world.id,
                world_revision: world.revision,
                place_id: place.id,
                place_revision: place.revision,
            };
            driver
                .accept_definition_package(
                    lost_operation,
                    &reopen_file(),
                    &first,
                    PackageCopy::Existing,
                    &driver.operation_context(),
                )
                .await
                .unwrap();
            let database = driver.store().clone();
            drop(driver);
            Arc::try_unwrap(database).ok().unwrap().close().await;
            first
        });

        let driver = block_on(open(scratch.path()));
        let previews = ImportPreviews::default();
        let app = with_commands(test::mock_builder())
            .manage(ApplicationService {
                driver: driver.clone(),
                world_sets: crate::world_set::native::WorldSetFiles::new(driver.clone()),
                native_inference_ready: false,
                credential_storage_ready: true,
                resident_files_enabled: true,
                resident_import_previews: previews.clone(),
                browser_storage_disabled: Arc::new(AtomicBool::new(true)),
                #[cfg(not(feature = "diagnostic-dev"))]
                observation_open: Default::default(),
            })
            .build(tauri::generate_context!())
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            test::get_ipc_response(
                &window,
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
        let prepare = |target: &DestinationGuard| {
            block_on(async {
                let package = ImportPackage::Definition(reopen_file());
                let receipt = package
                    .first_registration(driver.store())
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(receipt.acceptance_id, lost_operation);
                let preview_id = Uuid::new_v4().to_string();
                let pending = PendingImport {
                    target: ImportTarget::Scoped(FileTarget {
                        world_id: target.world_id.clone(),
                        world_revision: target.world_revision,
                        place_id: target.place_id.clone(),
                        place_revision: target.place_revision,
                        operation_context: driver.operation_context(),
                    }),
                    package,
                    known_receipt: Some(receipt.acceptance_id),
                };
                previews
                    .lock()
                    .await
                    .replace(preview_id.clone(), Instant::now() + PREVIEW_TTL, pending)
                    .unwrap();
                (preview_id, receipt)
            })
        };
        let (stale, first) = prepare(&original);
        let destination = block_on(async {
            let world_id = Uuid::new_v4().to_string();
            let place_id = Uuid::new_v4().to_string();
            driver
                .create_observation_world(
                    WorldDto {
                        id: world_id.clone(),
                        name: "現在の世界 B".into(),
                        markdown: "合成世界".into(),
                        revision: 0,
                        interval_seconds: 180,
                    },
                    PlaceDto {
                        id: place_id.clone(),
                        world_id: world_id.clone(),
                        name: "現在の場 B".into(),
                        markdown: "合成の場".into(),
                        revision: 0,
                    },
                    &driver.operation_context(),
                )
                .await
                .unwrap();
            let target = DestinationGuard {
                world_id,
                world_revision: 1,
                place_id,
                place_revision: 1,
            };
            driver
                .select_observation_scope(&target, &driver.operation_context())
                .await
                .unwrap();
            target
        });
        let accept = |id, additional| {
            invoke(
                "accept_resident_file",
                json!({"previewId": id, "additionalCopy": additional}),
            )
        };
        assert_eq!(accept(stale, false).unwrap_err(), json!("GateClosed"));
        let (current, _) = prepare(&destination);
        let result = accept(current, false).unwrap();
        assert_eq!(
            result,
            json!({
                "residentId": first.resident_id, "worldId": first.world_id, "placeId": first.place_id,
                "worldName": first.world_name, "placeName": first.place_name, "deleted": false
            })
        );
        let count = || {
            block_on(async {
                sqlx::query_as::<_, (i64, i64)>(
                "SELECT (SELECT count(*) FROM resident_transfer_acceptances), (SELECT count(*) FROM resource_commands)",
            )
            .fetch_one(&driver.store().resources().pool).await.unwrap()
            })
        };
        assert_eq!(count(), (1, 1));
        let (new_copy, _) = prepare(&destination);
        let copied = accept(new_copy, true).unwrap();
        assert_ne!(copied["residentId"], result["residentId"]);
        assert!(copied["worldId"].is_null());
        assert!(copied["placeId"].is_null());
        assert_eq!(count(), (2, 2));
    }
}
