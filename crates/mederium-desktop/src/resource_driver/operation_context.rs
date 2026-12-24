//! A stopped renderer intent belongs to its original native process/epoch.
//! This is cancellation provenance, never a source, budget or network permit.
use super::*;
use crate::resource_ledger::ResourceResidentView;
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OperationContext {
    session_id: String,
    epoch: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldWriteScope {
    pub(super) world_id: Option<String>,
    pub(super) operation_context: OperationContext,
}
impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    #[cfg(feature = "diagnostic-dev")]
    pub(crate) fn diagnostic_run_id(&self) -> uuid::Uuid {
        self.operation_session
    }
    pub fn operation_context(&self) -> OperationContext {
        OperationContext {
            session_id: self.operation_session.to_string(),
            epoch: self.epoch.load(Ordering::Acquire).to_string(),
        }
    }
    #[cfg(feature = "app-shell")]
    pub(crate) async fn snapshot_context(&self) -> OperationContext {
        let _state = self.state.lock().await;
        self.operation_context()
    }
    pub(super) fn check_context(
        &self,
        context: &OperationContext,
        lease: &Lease<'_>,
    ) -> Result<(), Error> {
        let epoch = context
            .epoch
            .parse::<u64>()
            .map_err(|_| Error::InvalidInput)?;
        if context.epoch != epoch.to_string() {
            return Err(Error::InvalidInput);
        }
        if context.session_id != self.operation_session.to_string()
            || epoch != lease.issued
            || !lease.is_current()
        {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
    /// Stop fences network preparation without cancelling registration in the same scene.
    pub(super) fn check_registration_scope(
        &self,
        context: &OperationContext,
        lease: &Lease<'_>,
        scope_epoch: u64,
    ) -> Result<(), Error> {
        let epoch = context
            .epoch
            .parse::<u64>()
            .map_err(|_| Error::InvalidInput)?;
        if context.epoch != epoch.to_string() {
            return Err(Error::InvalidInput);
        }
        if context.session_id != self.operation_session.to_string()
            || epoch < scope_epoch
            || epoch > lease.issued
            || !lease.is_current()
        {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
    pub(super) fn context_is_current(&self, context: &OperationContext) -> bool {
        let epoch = self.epoch.load(Ordering::Acquire);
        epoch != u64::MAX
            && !self.suspended.load(Ordering::Acquire)
            && !self.closing.load(Ordering::Acquire)
            && context.session_id == self.operation_session.to_string()
            && context.epoch == epoch.to_string()
    }
    /// The IPC Start must use the context of the actual displayed native
    /// snapshot. Stop/Pause remain available without a stale-context barrier.
    pub async fn control_scoped(
        &self,
        command: ResourceControl,
        enabled: bool,
        context: &OperationContext,
    ) -> Result<(), Error> {
        match command {
            ResourceControl::Start => {
                let lease = self.lease()?;
                self.check_context(context, &lease)?;
                if !enabled {
                    return Err(Error::GateClosed);
                }
                self.start_leased(ResourceNetworkSession::native()?, enabled, lease)
                    .await
            }
            _ => self.control(command, enabled).await,
        }
    }
    pub async fn assess_stamina_scoped(
        &self,
        agent: &str,
        enabled: bool,
        context: &OperationContext,
    ) -> Result<ResourceResidentView, crate::resource_gateway::ResourceGatewayFailure> {
        let lease = self.lease()?;
        self.check_context(context, &lease)?;
        self.assess_stamina_leased(agent, enabled, lease).await
    }
}
