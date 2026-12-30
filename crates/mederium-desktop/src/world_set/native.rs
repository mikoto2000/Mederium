//! Native world-set workflow. File selection is supplied by the desktop adapter.
use super::{self as world_set, CheckedPackage, MemoryCapacity, Package, Stamina};
use crate::{
    generation2::world_set_storage::{Acceptance, Receipt, Scope},
    resident_portability::files,
    resource_driver::{OperationContext, ResourceDriver},
};
use mederium_domain::Error;
use mederium_engine::{Clock, RandomSource};
use serde::Serialize;
use std::{collections::HashSet, future::Future, path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Mutex;
use uuid::Uuid;

pub(crate) const PREVIEW_TTL_MS: u64 = 300_000;
type Previews = Arc<Mutex<Option<Pending>>>;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FileError {
    Domain(Error),
    Expired,
    TooLarge,
    Format(&'static str),
}

impl From<Error> for FileError {
    fn from(error: Error) -> Self {
        Self::Domain(error)
    }
}

pub(crate) struct WorldSetFiles<C, D> {
    driver: Arc<ResourceDriver<C, D>>,
    previews: Previews,
}

struct Pending {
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
        resident_keys: HashSet<String>,
    },
    Import {
        scope: Option<Scope>,
        package: Box<CheckedPackage>,
        existing: bool,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preview {
    pub(crate) id: Uuid,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    selection_key: Option<String>,
    stamina_assessed: bool,
    memory_assessed: bool,
}

impl Preview {
    fn new(id: Uuid, package: &Package, selecting_residents: bool) -> Self {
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
                            selection_key: selecting_residents
                                .then(|| resident.resident_key.clone()),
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

impl<C: Clock + Send + Sync + 'static, D: RandomSource + Send + 'static> WorldSetFiles<C, D> {
    pub(crate) fn new(driver: Arc<ResourceDriver<C, D>>) -> Self {
        Self {
            driver,
            previews: Previews::default(),
        }
    }

    async fn remember(
        &self,
        id: Uuid,
        context: OperationContext,
        action: Action,
    ) -> Result<(), FileError> {
        let mut slot = self.previews.lock().await;
        self.driver.check_world_set_context(&context)?;
        let expires = self
            .driver
            .world_set_now()
            .checked_add(PREVIEW_TTL_MS)
            .ok_or(Error::Overflow)?;
        *slot = Some(Pending {
            id,
            context,
            expires,
            action,
        });
        let previews = self.previews.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(PREVIEW_TTL_MS)).await;
            clear(&previews, id).await;
        });
        Ok(())
    }

    async fn pending(&self, id: Uuid) -> Result<Option<Pending>, FileError> {
        let mut slot = self.previews.lock().await;
        if slot.as_ref().is_none_or(|current| current.id != id) {
            return Ok(None);
        }
        let current = slot.take().ok_or(Error::InvariantViolation)?;
        if self.driver.world_set_now() >= current.expires {
            return Err(FileError::Expired);
        }
        self.driver.check_world_set_context(&current.context)?;
        Ok(Some(current))
    }

    pub(crate) async fn cancel(&self, id: Uuid) {
        clear(&self.previews, id).await;
    }

    pub(crate) async fn preview_export(
        &self,
        scope: Scope,
        context: OperationContext,
    ) -> Result<Preview, FileError> {
        let id = Uuid::new_v4();
        let capture = self
            .driver
            .capture_world_definitions(&scope, id, &context)
            .await?;
        let preview = Preview::new(id, &capture.package, true);
        let resident_keys = capture
            .package
            .metadata
            .residents
            .iter()
            .map(|resident| resident.resident_key.clone())
            .collect();
        let digest = tokio::task::spawn_blocking(move || {
            world_set::encode(&capture.package).map(|bytes| world_set::sha256(&bytes))
        })
        .await
        .map_err(|_| Error::Storage)??;
        self.remember(
            id,
            context,
            Action::Export {
                scope,
                revisions: capture.revisions,
                digest,
                resident_keys,
            },
        )
        .await?;
        Ok(preview)
    }

    pub(crate) async fn export(
        &self,
        id: Uuid,
        selected: Option<Vec<String>>,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<bool, FileError> {
        let preview = self.pending(id).await?.ok_or(FileError::Expired)?;
        let Action::Export {
            scope,
            revisions,
            digest,
            resident_keys,
        } = preview.action
        else {
            return Err(Error::InvalidInput.into());
        };
        let selected = if let Some(selected) = selected {
            let count = selected.len();
            if count > resident_keys.len() {
                return Err(Error::InvalidInput.into());
            }
            let selected: HashSet<_> = selected.into_iter().collect();
            if selected.len() != count || !selected.is_subset(&resident_keys) {
                return Err(Error::InvalidInput.into());
            }
            (count < resident_keys.len()).then_some(selected)
        } else {
            None
        };
        let Some(path) = select.await? else {
            return Ok(false);
        };
        let capture = self
            .driver
            .capture_world_definitions(&scope, preview.id, &preview.context)
            .await?;
        if capture.revisions != revisions {
            return Err(Error::Conflict.into());
        }
        let driver = self.driver.clone();
        tokio::task::spawn_blocking(move || -> Result<bool, FileError> {
            let mut package = capture.package;
            let bytes = world_set::encode(&package)?;
            if world_set::sha256(&bytes) != digest {
                return Err(Error::Conflict.into());
            }
            let bytes = if let Some(selected) = selected {
                drop(bytes);
                package.retain_residents(&selected);
                world_set::encode(&package)?
            } else {
                bytes
            };
            world_set::decode(&bytes)?;
            Ok(files::publish_checked(Some(&path), &bytes, || {
                if driver.world_set_now() >= preview.expires {
                    return Err(Error::GateClosed);
                }
                driver.check_world_set_context(&preview.context)
            })?)
        })
        .await
        .map_err(|_| Error::Storage)?
    }

    pub(crate) async fn preview_import(
        &self,
        scope: Option<Scope>,
        context: OperationContext,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<Option<Preview>, FileError> {
        self.clear_import_slot(&context).await?;
        let Some(path) = select.await? else {
            return Ok(None);
        };
        let package = tokio::task::spawn_blocking(move || {
            let bytes =
                files::read_selected_with_limit(&path, world_set::FILE_LIMIT).map_err(|error| {
                    if error == Error::InvalidInput {
                        FileError::TooLarge
                    } else {
                        error.into()
                    }
                })?;
            world_set::decode(&bytes).map_err(|error| {
                world_set::format_hint(&bytes).map_or(FileError::Domain(error), FileError::Format)
            })
        })
        .await
        .map_err(|_| Error::Storage)??;
        Ok(Some(
            self.preview_checked_import(scope, context, package).await?,
        ))
    }

    pub(crate) async fn preview_sample(
        &self,
        scope: Option<Scope>,
        context: OperationContext,
        sample_id: &str,
    ) -> Result<Preview, FileError> {
        self.clear_import_slot(&context).await?;
        let package = world_set::samples::package(sample_id)?;
        self.preview_checked_import(scope, context, package).await
    }

    async fn clear_import_slot(&self, context: &OperationContext) -> Result<(), FileError> {
        self.driver.check_world_set_context(context)?;
        *self.previews.lock().await = None;
        Ok(())
    }

    async fn preview_checked_import(
        &self,
        scope: Option<Scope>,
        context: OperationContext,
        package: CheckedPackage,
    ) -> Result<Preview, FileError> {
        let (same_name, existing) = self
            .driver
            .inspect_world_set(&package, scope.as_ref(), &context)
            .await?;
        let id = Uuid::new_v4();
        let mut preview = Preview::new(id, &package.package, false);
        preview.same_name = same_name;
        preview.existing = existing;
        self.remember(
            id,
            context,
            Action::Import {
                scope,
                package: Box::new(package),
                existing: preview.existing.is_some(),
            },
        )
        .await?;
        Ok(preview)
    }

    pub(crate) async fn accept(
        &self,
        id: Uuid,
        additional_copy: bool,
        name: Option<&str>,
    ) -> Result<Receipt, FileError> {
        let Some(preview) = self.pending(id).await? else {
            return self
                .driver
                .store()
                .world_set_operation_receipt(id)
                .await?
                .ok_or(FileError::Expired);
        };
        let Action::Import {
            scope,
            package,
            existing,
        } = preview.action
        else {
            return Err(Error::InvalidInput.into());
        };
        if additional_copy != existing {
            return Err(Error::Conflict.into());
        }
        let acceptance = Acceptance {
            operation: preview.id,
            scope: scope.as_ref(),
            additional_copy,
            name,
        };
        Ok(self
            .driver
            .accept_world_definitions(&package, acceptance, &preview.context, preview.expires)
            .await?)
    }
}

async fn clear(slot: &Previews, id: Uuid) {
    let mut slot = slot.lock().await;
    if slot.as_ref().is_some_and(|preview| preview.id == id) {
        *slot = None;
    }
}
