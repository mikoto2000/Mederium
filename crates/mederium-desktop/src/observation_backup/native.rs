//! Native observation-backup workflow. Selected paths stay in Native.
use super::{self as backup, BackupManifest, MAX_BACKUP_BYTES};
use crate::{
    generation2::{
        observation_backup_accept::{preview_contents, Receipt},
        world_set_storage::Scope,
    },
    resident_portability::files,
    resource_driver::{OperationContext, ResourceDriver},
    world_set::native::FileError,
};
use mederium_domain::Error;
use mederium_engine::{Clock, RandomSource};
use serde::Serialize;
use std::{collections::BTreeMap, future::Future, path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Mutex;
use uuid::Uuid;

pub(crate) const PREVIEW_TTL_MS: u64 = 300_000;

#[derive(Default)]
struct PreviewsState {
    pending: Option<Pending>,
    running: Option<Uuid>,
}

type Previews = Arc<Mutex<PreviewsState>>;

/// 内容の範囲・時点・件数・名前だけを示すプレビュー。本文やパスを含めない。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preview {
    pub(crate) id: Uuid,
    version: u32,
    committed_at: String,
    world_name: String,
    place_names: Vec<String>,
    resident_names: Vec<String>,
    period_count: usize,
    same_name: bool,
    existing: Option<Receipt>,
}

pub(crate) struct ObservationBackupFiles<C, D> {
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
        committed_at: String,
        revisions: Vec<(String, i64)>,
        digest: String,
    },
    Import {
        scope: Option<Scope>,
        manifest: BackupManifest,
        payloads: BTreeMap<String, Vec<u8>>,
    },
}

impl<C: Clock + Send + Sync + 'static, D: RandomSource + Send + 'static>
    ObservationBackupFiles<C, D>
{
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
        if slot.running.is_some() {
            return Err(FileError::AlreadyStarted);
        }
        self.driver.check_world_set_context(&context)?;
        let expires = self
            .driver
            .world_set_now()
            .checked_add(PREVIEW_TTL_MS)
            .ok_or(Error::Overflow)?;
        slot.pending = Some(Pending {
            id,
            context,
            expires,
            action,
        });
        let previews = self.previews.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(PREVIEW_TTL_MS)).await;
            expire(&previews, id).await;
        });
        Ok(())
    }

    /// プレビューを取り出して操作を開始する。実行中の ID を記録し、取消を受け付けない。
    async fn begin(&self, id: Uuid) -> Result<Option<Pending>, FileError> {
        let mut slot = self.previews.lock().await;
        if slot.pending.as_ref().is_none_or(|current| current.id != id) {
            return Ok(None);
        }
        let current = slot.pending.take().ok_or(Error::InvariantViolation)?;
        if self.driver.world_set_now() >= current.expires {
            return Err(FileError::Expired);
        }
        self.driver.check_world_set_context(&current.context)?;
        slot.running = Some(id);
        Ok(Some(current))
    }

    async fn finish(&self, id: Uuid) {
        let mut slot = self.previews.lock().await;
        if slot.running == Some(id) {
            slot.running = None;
        }
    }

    /// 開始前のプレビューだけを取り消す。処理開始後は `AlreadyStarted` を返す。
    pub(crate) async fn cancel(&self, id: Uuid) -> Result<(), FileError> {
        let mut slot = self.previews.lock().await;
        if slot.running == Some(id) {
            return Err(FileError::AlreadyStarted);
        }
        if slot
            .pending
            .as_ref()
            .is_some_and(|preview| preview.id == id)
        {
            slot.pending = None;
        }
        Ok(())
    }
}

async fn expire(slot: &Previews, id: Uuid) {
    let mut slot = slot.lock().await;
    if slot
        .pending
        .as_ref()
        .is_some_and(|preview| preview.id == id)
    {
        slot.pending = None;
    }
}

#[cfg(test)]
#[path = "../observation_backup_native_tests.rs"]
mod native_tests;

impl<C: Clock + Send + Sync + 'static, D: RandomSource + Send + 'static>
    ObservationBackupFiles<C, D>
{
    pub(crate) async fn preview_export(
        &self,
        scope: Scope,
        context: OperationContext,
    ) -> Result<Preview, FileError> {
        let id = Uuid::new_v4();
        let committed_at = self.driver.observation_backup_now_utc()?;
        let capture = self
            .driver
            .capture_observation_backup(&scope, id, &committed_at, &context)
            .await?;
        let preview = Preview {
            id,
            version: backup::FORMAT_VERSION,
            committed_at: capture.preview.committed_at.clone(),
            world_name: capture.preview.world_name.clone(),
            place_names: capture.preview.place_names.clone(),
            resident_names: capture.preview.resident_names.clone(),
            period_count: capture.preview.period_count,
            same_name: false,
            existing: None,
        };
        let digest = capture.digest;
        let revisions = capture.revisions;
        self.remember(
            id,
            context,
            Action::Export {
                scope,
                committed_at,
                revisions,
                digest,
            },
        )
        .await?;
        Ok(preview)
    }

    pub(crate) async fn export(
        &self,
        id: Uuid,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<bool, FileError> {
        let Some(preview) = self.begin(id).await? else {
            return Err(FileError::Expired);
        };
        let result = self.export_started(preview, select).await;
        self.finish(id).await;
        result
    }

    async fn export_started(
        &self,
        preview: Pending,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<bool, FileError> {
        let Action::Export {
            scope,
            committed_at,
            revisions,
            digest,
        } = preview.action
        else {
            return Err(Error::InvalidInput.into());
        };
        let Some(path) = select.await? else {
            return Ok(false);
        };
        let capture = self
            .driver
            .capture_observation_backup(&scope, preview.id, &committed_at, &preview.context)
            .await?;
        if capture.revisions != revisions || capture.digest != digest {
            return Err(Error::Conflict.into());
        }
        let driver = self.driver.clone();
        let context = preview.context;
        let expires = preview.expires;
        tokio::task::spawn_blocking(move || -> Result<bool, FileError> {
            backup::read_backup(&capture.bytes)?;
            Ok(files::publish_checked(Some(&path), &capture.bytes, || {
                if driver.world_set_now() >= expires {
                    return Err(Error::GateClosed);
                }
                driver.check_world_set_context(&context)
            })?)
        })
        .await
        .map_err(|_| Error::Storage)?
    }
}

impl<C: Clock + Send + Sync + 'static, D: RandomSource + Send + 'static>
    ObservationBackupFiles<C, D>
{
    pub(crate) async fn preview_import(
        &self,
        scope: Option<Scope>,
        context: OperationContext,
        select: impl Future<Output = Result<Option<PathBuf>, Error>>,
    ) -> Result<Option<Preview>, FileError> {
        self.driver.check_world_set_context(&context)?;
        {
            let mut slot = self.previews.lock().await;
            if slot.running.is_some() {
                return Err(FileError::AlreadyStarted);
            }
            slot.pending = None;
        }
        let Some(path) = select.await? else {
            return Ok(None);
        };
        let (manifest, payloads) = tokio::task::spawn_blocking(move || {
            let bytes =
                files::read_selected_with_limit(&path, MAX_BACKUP_BYTES).map_err(|error| {
                    if error == Error::InvalidInput {
                        FileError::TooLarge
                    } else {
                        error.into()
                    }
                })?;
            backup::read_backup(&bytes).map_err(|error| {
                backup::format_hint(&bytes).map_or(FileError::Domain(error), FileError::Format)
            })
        })
        .await
        .map_err(|_| Error::Storage)??;
        let contents = preview_contents(&payloads)?;
        let id = Uuid::new_v4();
        let (same_name, existing) = self
            .driver
            .inspect_observation_backup(
                id,
                &manifest,
                &contents.world_name,
                scope.as_ref(),
                &context,
            )
            .await?;
        let preview = Preview {
            id,
            version: backup::FORMAT_VERSION,
            committed_at: manifest.committed_at.clone(),
            world_name: contents.world_name,
            place_names: contents.place_names,
            resident_names: contents.resident_names,
            period_count: contents.period_count,
            same_name,
            existing,
        };
        self.remember(
            id,
            context,
            Action::Import {
                scope,
                manifest,
                payloads,
            },
        )
        .await?;
        Ok(Some(preview))
    }

    pub(crate) async fn accept(&self, id: Uuid, name: Option<&str>) -> Result<Receipt, FileError> {
        let Some(preview) = self.begin(id).await? else {
            return self
                .driver
                .store()
                .observation_backup_operation_receipt(id)
                .await?
                .ok_or(FileError::Expired);
        };
        let result = self.accept_started(preview, name).await;
        self.finish(id).await;
        result
    }

    async fn accept_started(
        &self,
        preview: Pending,
        name: Option<&str>,
    ) -> Result<Receipt, FileError> {
        let Action::Import {
            scope,
            manifest,
            payloads,
        } = preview.action
        else {
            return Err(Error::InvalidInput.into());
        };
        Ok(self
            .driver
            .accept_observation_backup(
                &manifest,
                &payloads,
                preview.id,
                scope.as_ref(),
                name,
                &preview.context,
                preview.expires,
            )
            .await?)
    }
}
