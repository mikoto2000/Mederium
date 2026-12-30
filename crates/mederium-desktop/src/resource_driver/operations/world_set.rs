use super::*;
use crate::{
    generation2::world_set_storage::{Acceptance, Capture, ExportRoster, Receipt, Scope},
    world_set::CheckedPackage,
};
use uuid::Uuid;

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub(crate) fn world_set_now(&self) -> u64 {
        self.time.monotonic_millis()
    }

    pub(crate) fn check_world_set_context(&self, context: &OperationContext) -> Result<(), Error> {
        if self.context_is_current(context) {
            Ok(())
        } else {
            Err(Error::GateClosed)
        }
    }

    pub(crate) async fn world_set_export_roster(
        &self,
        scope: &Scope,
        context: &OperationContext,
    ) -> Result<ExportRoster, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if state.run.state() != RunState::Stopped {
            return Err(Error::GateClosed);
        }
        self.check_context(context, &lease)?;
        let roster = self.store.preview_world_set_roster(scope).await?;
        self.check_context(context, &lease)?;
        Ok(roster)
    }

    pub(crate) async fn capture_world_definitions(
        &self,
        scope: &Scope,
        id: Uuid,
        previewed: &ExportRoster,
        selected: &[String],
        context: &OperationContext,
    ) -> Result<Capture, Error> {
        self.capture_world_selection(scope, id, previewed, selected, &[], context)
            .await
    }

    pub(crate) async fn capture_world_selection(
        &self,
        scope: &Scope,
        id: Uuid,
        previewed: &ExportRoster,
        selected: &[String],
        memory_keys: &[String],
        context: &OperationContext,
    ) -> Result<Capture, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if state.run.state() != RunState::Stopped {
            return Err(Error::GateClosed);
        }
        self.check_context(context, &lease)?;
        let capture = self
            .store
            .capture_world_set_selection(scope, id, previewed, selected, memory_keys)
            .await?;
        self.check_context(context, &lease)?;
        Ok(capture)
    }

    pub(crate) async fn inspect_world_memory(
        &self,
        package: &crate::world_set::initial_memory_archive::Decoded,
        scope: Option<&Scope>,
        context: &OperationContext,
    ) -> Result<(bool, Option<Receipt>), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        let inspected = self.store.inspect_initial_world_set(package, scope).await?;
        self.check_context(context, &lease)?;
        Ok(inspected)
    }

    pub(crate) async fn accept_world_memory(
        &self,
        package: &crate::world_set::initial_memory_archive::Decoded,
        acceptance: Acceptance<'_>,
        context: &OperationContext,
        expires: u64,
        current: impl Fn() -> bool + Send + Sync,
    ) -> Result<Receipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.store
            .accept_initial_world_set(package, acceptance, Uuid::new_v4, || {
                if self.world_set_now() >= expires || !current() {
                    return Err(Error::GateClosed);
                }
                self.check_context(context, &lease)
            })
            .await
    }

    pub(crate) async fn inspect_world_set(
        &self,
        package: &CheckedPackage,
        scope: Option<&Scope>,
        context: &OperationContext,
    ) -> Result<(bool, Option<Receipt>), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.check_context(context, &lease)?;
        let inspected = self.store.preview_world_set(package, scope).await?;
        self.check_context(context, &lease)?;
        Ok(inspected)
    }

    pub(crate) async fn accept_world_definitions(
        &self,
        package: &CheckedPackage,
        acceptance: Acceptance<'_>,
        context: &OperationContext,
        expires: u64,
        current: impl Fn() -> bool + Send + Sync,
    ) -> Result<Receipt, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        self.store
            .accept_world_set(package, acceptance, Uuid::new_v4, || {
                if self.world_set_now() >= expires || !current() {
                    return Err(Error::GateClosed);
                }
                self.check_context(context, &lease)
            })
            .await
    }
}
