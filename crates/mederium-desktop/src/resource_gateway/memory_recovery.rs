//! Count only a native recovery job, against its durable finite approval.
use super::*;
struct RecoveryCount<'a>(&'a NativeResourceDraft);
impl NativeHttpSource for RecoveryCount<'_> {
    fn signal(&self) -> &crate::dispatch_permit::SignalPermit {
        self.0.signal()
    }
    fn route(&self) -> &crate::route_policy::RouteSnapshot {
        self.0.route()
    }
    fn identity(&self) -> &crate::resource_ledger::RequestIdentity {
        self.0.identity()
    }
    async fn validate_source(
        &self,
        store: &Generation2Store,
    ) -> Result<(), ResourceGatewayFailure> {
        self.0.validate_source(store).await.map_err(Into::into)
    }
}
impl NativeFixedCountSource for RecoveryCount<'_> {
    fn world_id(&self) -> Option<&str> {
        Some(self.0.world_id())
    }
    fn payload(&self) -> &crate::resource_payload::FrozenResourcePayload {
        self.0.payload()
    }
    fn generation_id(&self) -> &str {
        self.0.generation_id()
    }
    async fn validate_count_scope(
        &self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<(), Error> {
        self.0
            .recovery_binding()
            .ok_or(Error::GateClosed)?
            .validate_count(store, self.0, clock, now)
            .await
    }
    async fn link_count(
        &self,
        store: &Generation2Store,
        count: &crate::resource_ledger::ReservedMetadataCount,
        clock: &ResourceClockSession,
        now: ClockReading,
    ) -> Result<(), Error> {
        self.0
            .recovery_binding()
            .ok_or(Error::GateClosed)?
            .link_count(store, count, self.0, clock, now)
            .await
    }
}
impl<R: AddressResolver, N: NetworkSource, C: Fn() -> Result<ClockReading, Error>>
    ResourceGateway<'_, R, N, C>
{
    pub async fn count_memory_recovery<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<CountedResourceInput, ResourceGatewayFailure> {
        self.refresh(clock).await?;
        self.current(draft, flight, &cancel)?;
        let binding = draft.recovery_binding().ok_or(Error::GateClosed)?;
        binding
            .validate_count(
                self.store,
                draft,
                clock,
                clock.observed_reading().ok_or(Error::GateClosed)?,
            )
            .await?;
        if let Some(counted) = self
            .store
            .resources()
            .restore_completed_count(draft)
            .await?
        {
            return Ok(counted);
        }
        self.count_fixed(&RecoveryCount(draft), flight, clock, cancel)
            .await
    }
}
