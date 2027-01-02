//! Two-step confirmation for local world-set files. Paths and private bodies stay in Native.
use super::{
    self as world_set,
    v3::{self, Checked, Item, Selection},
};
use crate::{
    generation2::world_set_v3::{Receipt, Source},
    resident_portability::files,
    resource_driver::{OperationContext, ResourceDriver},
};
use mederium_domain::Error;
use mederium_engine::{Clock, RandomSource};
use serde::Serialize;
use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::Mutex;
use uuid::Uuid;

pub(crate) const PREVIEW_TTL_MS: u64 = 300_000;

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preview {
    pub(crate) id: Uuid,
    version: u32,
    sample: bool,
    items: Vec<Item>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Review {
    pub(crate) id: Uuid,
    items: Vec<Item>,
    memory_keys: Vec<String>,
    existing: Option<Receipt>,
    additional_copy: bool,
}

type Slot = Arc<Mutex<Option<Session>>>;

pub(crate) struct WorldSetFiles<C, D> {
    driver: Arc<ResourceDriver<C, D>>,
    slot: Slot,
}

struct Session {
    id: Uuid,
    context: OperationContext,
    expires: u64,
    current: Arc<AtomicBool>,
    source: Input,
    confirmation: Option<Confirmation>,
    last_review: Option<(Uuid, Arc<AtomicBool>)>,
}

#[derive(Clone)]
enum Input {
    Export(Arc<Vec<Source>>),
    Import(Arc<Import>),
}

struct Import {
    checked: Checked,
    file: Option<(PathBuf, String)>,
}

#[derive(Clone)]
struct Guard {
    context: OperationContext,
    expires: u64,
    current: Arc<AtomicBool>,
}

struct Confirmation {
    id: Uuid,
    selection: Selection,
    additional_copy: bool,
    digest: Option<String>,
    current: Arc<AtomicBool>,
}

impl Session {
    fn guard(&self) -> Guard {
        Guard {
            context: self.context.clone(),
            expires: self.expires,
            current: self.current.clone(),
        }
    }
}

impl<C: Clock + Send + Sync + 'static, D: RandomSource + Send + 'static> WorldSetFiles<C, D> {
    pub(crate) fn new(driver: Arc<ResourceDriver<C, D>>) -> Self {
        Self {
            driver,
            slot: Arc::default(),
        }
    }

    fn check(&self, guard: &Guard) -> Result<(), FileError> {
        if self.driver.world_set_now() >= guard.expires {
            return Err(FileError::Expired);
        }
        if !guard.current.load(Ordering::Acquire) {
            return Err(Error::GateClosed.into());
        }
        self.driver.check_world_set_context(&guard.context)?;
        Ok(())
    }

    async fn begin(&self, context: OperationContext) -> Result<(Uuid, Guard), FileError> {
        self.driver.check_world_set_context(&context)?;
        let mut slot = self.slot.lock().await;
        invalidate(&mut slot);
        let id = Uuid::new_v4();
        let expires = self
            .driver
            .world_set_now()
            .checked_add(PREVIEW_TTL_MS)
            .ok_or(Error::Overflow)?;
        let current = Arc::new(AtomicBool::new(true));
        // Reserve this operation while Native is reading or opening the file picker.
        *slot = Some(Session {
            id,
            context: context.clone(),
            expires,
            current: current.clone(),
            source: Input::Export(Arc::default()),
            confirmation: None,
            last_review: None,
        });
        let slot = self.slot.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(PREVIEW_TTL_MS)).await;
            let mut slot = slot.lock().await;
            if slot.as_ref().is_some_and(|s| s.id == id) {
                invalidate(&mut slot);
            }
        });
        Ok((
            id,
            Guard {
                context,
                expires,
                current,
            },
        ))
    }

    async fn show(&self, id: Uuid, guard: &Guard, source: Input) -> Result<Preview, FileError> {
        let mut slot = self.slot.lock().await;
        self.check(guard)?;
        let session = slot
            .as_mut()
            .filter(|s| s.id == id)
            .ok_or(FileError::Expired)?;
        let (sample, items) = match &source {
            Input::Export(sources) => (false, sources.iter().map(|s| s.item.clone()).collect()),
            Input::Import(p) => (p.file.is_none(), p.checked.package.items()),
        };
        session.source = source;
        Ok(Preview {
            id,
            version: v3::CURRENT.version,
            sample,
            items,
        })
    }

    pub(crate) async fn cancel(&self, id: Uuid) {
        let mut slot = self.slot.lock().await;
        if slot.as_ref().is_some_and(|s| s.id == id) {
            invalidate(&mut slot);
        } else if let Some(session) = slot.as_mut().filter(|session| {
            session
                .last_review
                .as_ref()
                .is_some_and(|(last, _)| *last == id)
        }) {
            invalidate_review(session);
        }
    }

    pub(crate) async fn preview_export(
        &self,
        context: OperationContext,
    ) -> Result<Preview, FileError> {
        let (id, guard) = self.begin(context).await?;
        let items = self
            .driver
            .with_world_set(&guard.context, self.driver.store().world_set_sources())
            .await?;
        self.show(id, &guard, Input::Export(Arc::new(items))).await
    }

    pub(crate) async fn preview_import(
        &self,
        context: OperationContext,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<Option<Preview>, FileError> {
        let (id, guard) = self.begin(context).await?;
        self.driver
            .with_world_set(&guard.context, std::future::ready(Ok(())))
            .await?;
        let Some(path) = select.await? else {
            self.cancel(id).await;
            return Ok(None);
        };
        let package = tokio::task::spawn_blocking(move || {
            let bytes = read(&path)?;
            let checked = v3::decode(&bytes).map_err(|error| {
                world_set::format_hint(&bytes).map_or(FileError::Domain(error), FileError::Format)
            })?;
            Ok::<_, FileError>(Import {
                checked,
                file: Some((path, world_set::sha256(&bytes))),
            })
        })
        .await
        .map_err(|_| Error::Storage)??;
        self.show(id, &guard, Input::Import(Arc::new(package)))
            .await
            .map(Some)
    }

    pub(crate) async fn preview_sample(
        &self,
        context: OperationContext,
        sample: &str,
    ) -> Result<Preview, FileError> {
        let (id, guard) = self.begin(context).await?;
        self.driver
            .with_world_set(&guard.context, std::future::ready(Ok(())))
            .await?;
        let checked = world_set::samples::current(sample)?;
        self.show(
            id,
            &guard,
            Input::Import(Arc::new(Import {
                checked,
                file: None,
            })),
        )
        .await
    }

    pub(crate) async fn review(
        &self,
        id: Uuid,
        selection: Selection,
        additional_copy: bool,
        exporting: bool,
    ) -> Result<Review, FileError> {
        let mut slot = self.slot.lock().await;
        let session = slot
            .as_mut()
            .filter(|s| s.id == id)
            .ok_or(FileError::Expired)?;
        let guard = session.guard();
        self.check(&guard)?;
        invalidate_review(session);
        let (mut items, digest, existing) = match (&session.source, exporting) {
            (Input::Export(sources), true) if !additional_copy => {
                let package = self
                    .driver
                    .with_world_set(
                        &guard.context,
                        self.driver
                            .store()
                            .capture_world_set_v3(id, sources, &selection),
                    )
                    .await?;
                let items = package.items();
                let digest = tokio::task::spawn_blocking(move || digest_package(&package))
                    .await
                    .map_err(|_| Error::Storage)??;
                (items, Some(digest), None)
            }
            (Input::Import(package), false) => {
                let existing = self
                    .driver
                    .with_world_set(
                        &guard.context,
                        self.driver.store().inspect_world_set_v3(
                            &package.checked,
                            &selection,
                            package.file.is_none(),
                        ),
                    )
                    .await?;
                if additional_copy && existing.is_none() {
                    return Err(Error::Conflict.into());
                }
                (package.checked.package.items(), None, existing)
            }
            _ => return Err(Error::InvalidInput.into()),
        };
        self.check(&guard)?;
        items.retain(|item| selection.definitions.contains(&item.key));
        let memory_keys = selection.memory.iter().cloned().collect();
        let id = Uuid::new_v4();
        let current = Arc::new(AtomicBool::new(true));
        session.last_review = Some((id, current.clone()));
        session.confirmation = Some(Confirmation {
            id,
            selection,
            additional_copy,
            digest,
            current,
        });
        Ok(Review {
            id,
            items,
            memory_keys,
            existing,
            additional_copy,
        })
    }

    async fn take_confirmation(
        &self,
        id: Uuid,
    ) -> Result<Option<(Input, Guard, Confirmation)>, FileError> {
        let mut slot = self.slot.lock().await;
        let Some(session) = slot.as_mut() else {
            return Ok(None);
        };
        if session.confirmation.as_ref().is_none_or(|c| c.id != id) {
            return Ok(None);
        }
        let guard = session.guard();
        self.check(&guard)?;
        let selection = session
            .confirmation
            .take()
            .ok_or(Error::InvariantViolation)?;
        Ok(Some((session.source.clone(), guard, selection)))
    }

    pub(crate) async fn export(
        &self,
        id: Uuid,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<bool, FileError> {
        let (source, guard, confirmed) = self
            .take_confirmation(id)
            .await?
            .ok_or(FileError::Expired)?;
        let Input::Export(sources) = source else {
            return Err(Error::InvalidInput.into());
        };
        let Some(path) = select.await? else {
            return Ok(false);
        };
        self.check(&guard)?;
        // The operation's package ID comes from the preview, not the review token.
        let package_id = {
            let slot = self.slot.lock().await;
            self.check(&guard)?;
            slot.as_ref().ok_or(FileError::Expired)?.id
        };
        let package = self
            .driver
            .with_world_set(
                &guard.context,
                self.driver.store().capture_world_set_v3(
                    package_id,
                    &sources,
                    &confirmed.selection,
                ),
            )
            .await?;
        let driver = self.driver.clone();
        tokio::task::spawn_blocking(move || {
            let bytes = v3::encode(&package)?;
            if confirmed.digest.as_deref() != Some(&world_set::sha256(&bytes)) {
                return Err(Error::Conflict.into());
            }
            v3::decode(&bytes)?;
            Ok(files::publish_checked(Some(&path), &bytes, || {
                if driver.world_set_now() >= guard.expires
                    || !guard.current.load(Ordering::Acquire)
                    || !confirmed.current.load(Ordering::Acquire)
                {
                    return Err(Error::GateClosed);
                }
                driver.check_world_set_context(&guard.context)
            })?)
        })
        .await
        .map_err(|_| Error::Storage)?
    }

    pub(crate) async fn accept(&self, id: Uuid) -> Result<Receipt, FileError> {
        let Some((source, guard, confirmed)) = self.take_confirmation(id).await? else {
            return self
                .driver
                .store()
                .world_set_v3_operation(id)
                .await?
                .ok_or(FileError::Expired);
        };
        let Input::Import(package) = source else {
            return Err(Error::InvalidInput.into());
        };
        if let Some((path, expected)) = package.file.clone() {
            tokio::task::spawn_blocking(move || {
                if world_set::sha256(&read(&path)?) != expected {
                    return Err(Error::Conflict.into());
                }
                Ok::<_, FileError>(())
            })
            .await
            .map_err(|_| Error::Storage)??;
        }
        self.check(&guard)?;
        Ok(self
            .driver
            .accept_world_set_v3(
                &guard.context,
                id,
                &package.checked,
                confirmed.selection,
                (package.file.is_none(), confirmed.additional_copy),
                || {
                    guard.current.load(Ordering::Acquire)
                        && confirmed.current.load(Ordering::Acquire)
                        && self.driver.world_set_now() < guard.expires
                },
            )
            .await?)
    }
}

fn invalidate(slot: &mut Option<Session>) {
    if let Some(session) = slot.take() {
        session.current.store(false, Ordering::Release);
    }
}

fn invalidate_review(session: &mut Session) {
    if let Some((_, current)) = session.last_review.take() {
        current.store(false, Ordering::Release);
    }
    session.confirmation = None;
}

fn read(path: &Path) -> Result<Vec<u8>, FileError> {
    files::read_selected_with_limit(path, world_set::FILE_LIMIT).map_err(|error| {
        if error == Error::InvalidInput {
            FileError::TooLarge
        } else {
            error.into()
        }
    })
}

fn digest_package(package: &v3::Package) -> Result<String, Error> {
    Ok(world_set::sha256(&v3::encode(package)?))
}
