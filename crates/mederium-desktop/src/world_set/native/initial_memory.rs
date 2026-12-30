//! The private memory workflow is exercised through the Native file boundary.
//! The current IPC only exposes the definitions workflow.
use super::*;
use crate::{
    generation2::world_set_storage::Capture,
    world_set::initial_memory_archive::{self, Decoded},
};
use std::collections::{BTreeMap, HashSet};

pub(super) enum MemoryAction {
    Export {
        scope: Scope,
        roster: ExportRoster,
        definitions: Vec<String>,
        memory: Vec<String>,
        revisions: Vec<(String, i64)>,
        memory_revisions: BTreeMap<String, i64>,
        digest: String,
    },
    Import {
        scope: Option<Scope>,
        package: Box<Decoded>,
        existing: bool,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemoryReview {
    pub(crate) id: Uuid,
    world_name: String,
    plain_zip: bool,
    includes_private_memory: bool,
    residents: Vec<MemoryResident>,
    existing: Option<Receipt>,
    same_name: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MemoryResident {
    name: String,
    place: String,
    included: bool,
}

impl MemoryReview {
    fn new(
        id: Uuid,
        package: &Package,
        requested: impl Fn(&str) -> bool,
        included: impl Fn(&str) -> bool,
    ) -> Result<Self, Error> {
        let places: BTreeMap<_, _> = package
            .metadata
            .places
            .iter()
            .map(|place| (&place.place_key, &place.name))
            .collect();
        let residents = package
            .metadata
            .residents
            .iter()
            .filter(|resident| requested(&resident.resident_key))
            .map(|resident| {
                Ok(MemoryResident {
                    name: resident.name.clone(),
                    place: places
                        .get(&resident.place_key)
                        .ok_or(Error::Conflict)?
                        .to_string(),
                    included: included(&resident.resident_key),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        Ok(Self {
            id,
            world_name: package.metadata.name.clone(),
            plain_zip: true,
            includes_private_memory: residents.iter().any(|resident| resident.included),
            residents,
            existing: None,
            same_name: false,
        })
    }
}

fn encode(capture: &Capture) -> Result<Vec<u8>, Error> {
    if capture.memory.bodies.is_empty() {
        let bytes = world_set::encode(&capture.package)?;
        world_set::decode(&bytes)?;
        Ok(bytes)
    } else {
        let bytes = initial_memory_archive::encode(&capture.package, &capture.memory.bodies)?;
        initial_memory_archive::decode(&bytes)?;
        Ok(bytes)
    }
}

impl<C: Clock + Send + Sync + 'static, D: RandomSource + Send + 'static> WorldSetFiles<C, D> {
    pub(crate) async fn review_memory_export(
        &self,
        roster_id: Uuid,
        definitions: Vec<String>,
        memory: Vec<String>,
    ) -> Result<MemoryReview, FileError> {
        let roster_preview = self.pending(roster_id).await?.ok_or(FileError::Expired)?;
        let Action::Export { scope, roster } = roster_preview.action else {
            return Err(Error::InvalidInput.into());
        };
        let id = Uuid::new_v4();
        let capture = self
            .driver
            .capture_world_selection(
                &scope,
                id,
                &roster,
                &definitions,
                &memory,
                &roster_preview.context,
            )
            .await?;
        let selected: HashSet<_> = memory.iter().map(String::as_str).collect();
        let review = MemoryReview::new(
            id,
            &capture.package,
            |key| selected.contains(key),
            |key| capture.memory.bodies.contains_key(key),
        )?;
        let (digest, revisions, memory_revisions) = tokio::task::spawn_blocking(move || {
            let digest = world_set::sha256(&encode(&capture)?);
            Ok::<_, Error>((digest, capture.revisions, capture.memory.revisions))
        })
        .await
        .map_err(|_| Error::Storage)??;
        if self.driver.world_set_now() >= roster_preview.expires {
            return Err(FileError::Expired);
        }
        self.remember(
            id,
            roster_preview.context,
            Action::Memory(MemoryAction::Export {
                scope,
                roster,
                definitions,
                memory,
                revisions,
                memory_revisions,
                digest,
            }),
        )
        .await?;
        Ok(review)
    }

    pub(crate) async fn export_reviewed_memory(
        &self,
        id: Uuid,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<bool, FileError> {
        let preview = self.pending(id).await?.ok_or(FileError::Expired)?;
        let Action::Memory(MemoryAction::Export {
            scope,
            roster,
            definitions,
            memory,
            revisions,
            memory_revisions,
            digest,
        }) = preview.action
        else {
            return Err(Error::InvalidInput.into());
        };
        let Some(path) = select.await? else {
            return Ok(false);
        };
        let capture = self
            .driver
            .capture_world_selection(&scope, id, &roster, &definitions, &memory, &preview.context)
            .await?;
        if capture.revisions != revisions || capture.memory.revisions != memory_revisions {
            return Err(Error::Conflict.into());
        }
        let driver = self.driver.clone();
        tokio::task::spawn_blocking(move || -> Result<bool, FileError> {
            let bytes = encode(&capture)?;
            if world_set::sha256(&bytes) != digest {
                return Err(Error::Conflict.into());
            }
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

    pub(crate) async fn review_memory_import(
        &self,
        scope: Option<Scope>,
        context: OperationContext,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<Option<MemoryReview>, FileError> {
        self.clear_import_slot(&context).await?;
        let Some(path) = select.await? else {
            return Ok(None);
        };
        let package = tokio::task::spawn_blocking(move || {
            let bytes = files::read_selected_with_limit(&path, world_set::FILE_LIMIT)?;
            initial_memory_archive::decode(&bytes)
        })
        .await
        .map_err(|_| Error::Storage)??;
        let (same_name, existing) = self
            .driver
            .inspect_world_memory(&package, scope.as_ref(), &context)
            .await?;
        let id = Uuid::new_v4();
        let mut review = MemoryReview::new(
            id,
            package.package(),
            |key| package.body(key).is_some(),
            |key| package.body(key).is_some(),
        )?;
        review.same_name = same_name;
        review.existing = existing;
        self.remember(
            id,
            context,
            Action::Memory(MemoryAction::Import {
                scope,
                package: Box::new(package),
                existing: review.existing.is_some(),
            }),
        )
        .await?;
        Ok(Some(review))
    }

    pub(crate) async fn accept_reviewed_memory(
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
        let Action::Memory(MemoryAction::Import {
            scope,
            package,
            existing,
        }) = preview.action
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
            .accept_world_memory(&package, acceptance, &preview.context, preview.expires)
            .await?)
    }
}
