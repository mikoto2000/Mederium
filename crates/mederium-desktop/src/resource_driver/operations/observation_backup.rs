//! Issue #258 第2段階: 観察状態バックアップの明示操作。
//!
//! 保存と受入は同じ排他リースと停止境界の下で行い、選択中世界を勝手に
//! 切り替えない。ファイル選択は呼び出し側（Native 入口）が行う。
use super::*;
use crate::{
    generation2::{
        observation_backup_accept::{PriorAcceptance, Receipt},
        observation_backup_capture::{Capture, Scope},
        world_set_storage,
    },
    observation_backup::BackupManifest,
};
use std::collections::BTreeMap;
use uuid::Uuid;

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    /// 保存時点に記録する UTC 時刻。観察の確定済み状態を表す表示用の値で、
    /// 会計や予算の判定には使わない。
    pub(crate) fn observation_backup_now_utc(&self) -> Result<String, Error> {
        jiff::Timestamp::from_second(self.time.accounting_utc_seconds()?)
            .map(|timestamp| timestamp.to_string())
            .map_err(|_| Error::Storage)
    }

    pub(crate) async fn capture_observation_backup(
        &self,
        scope: &world_set_storage::Scope,
        package_id: Uuid,
        committed_at: &str,
        context: &OperationContext,
    ) -> Result<Capture, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        let observation = ObservationScope::parse(&scope.world_id, &scope.place_id)?;
        let (run_generation, _) =
            observation_runtime::read(&self.store, Some(&observation)).await?;
        let capture_scope = Scope {
            world_id: scope.world_id.clone(),
            world_revision: scope.world_revision,
            place_id: scope.place_id.clone(),
            place_revision: scope.place_revision,
            run_generation,
        };
        let capture = self
            .store
            .capture_observation_backup(&capture_scope, package_id, committed_at)
            .await?;
        self.check_context(context, &lease)?;
        Ok(capture)
    }

    pub(crate) async fn inspect_observation_backup(
        &self,
        operation: Uuid,
        manifest: &BackupManifest,
        world_name: &str,
        scope: Option<&world_set_storage::Scope>,
        context: &OperationContext,
    ) -> Result<(bool, Option<Receipt>), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        self.store
            .observation_backup_acceptance_boundary(scope)
            .await?;
        let prior = self
            .store
            .observation_backup_prior_acceptance(operation, manifest)
            .await?;
        let existing = match prior {
            PriorAcceptance::Existing(receipt) => Some(receipt),
            PriorAcceptance::New => None,
        };
        let same_name = self
            .store
            .observation_backup_same_world_name(world_name)
            .await?;
        self.check_context(context, &lease)?;
        Ok((same_name, existing))
    }

    pub(crate) async fn accept_observation_backup(
        &self,
        manifest: &BackupManifest,
        payloads: &BTreeMap<String, Vec<u8>>,
        operation: Uuid,
        scope: Option<&world_set_storage::Scope>,
        name: Option<&str>,
        context: &OperationContext,
        expires: u64,
    ) -> Result<Receipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        if self.world_set_now() >= expires {
            return Err(Error::GateClosed);
        }
        let receipt = self
            .store
            .accept_observation_backup(
                manifest,
                payloads,
                operation,
                scope,
                name,
                Uuid::new_v4,
                || {
                    if self.world_set_now() >= expires {
                        return Err(Error::GateClosed);
                    }
                    self.check_context(context, &lease)
                },
            )
            .await?;
        Ok(receipt)
    }
}
