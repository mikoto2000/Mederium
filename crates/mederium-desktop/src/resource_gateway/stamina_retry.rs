//! Explicit retries dispatch one postpaid Stamina execution.
use super::*;
use crate::{resource_probe::ApprovedResourceProbe, resource_stamina_retry::ApprovedStaminaRetry};
impl NativeFixedCountSource for ApprovedResourceProbe {
    fn world_id(&self) -> Option<&str> {
        ApprovedResourceProbe::world_id(self)
    }
    fn payload(&self) -> &crate::resource_payload::FrozenResourcePayload {
        self.payload()
    }
    fn generation_id(&self) -> &str {
        self.generation_id()
    }
    async fn validate_count_scope(
        &self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        self.validate_scope(store, clock, reading).await
    }
    async fn link_count(
        &self,
        store: &Generation2Store,
        reserved: &crate::resource_ledger::ReservedMetadataCount,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        store
            .resources()
            .link_probe_metadata(
                self.count_scope(),
                reserved,
                self.identity(),
                clock,
                reading,
            )
            .await
    }
}
impl<R: AddressResolver, N: NetworkSource, C: Fn() -> Result<ClockReading, Error>>
    ResourceGateway<'_, R, N, C>
{
    pub async fn execute_stamina_retry<F: DispatchPermit>(
        &self,
        retry: ApprovedStaminaRetry,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        self.refresh(clock).await?;
        let now = clock.observed_reading().ok_or(Error::GateClosed)?;
        retry.validate_source(self.store).await?;
        let world = self
            .store
            .resources()
            .world(retry.draft().world_id())
            .await?
            .ok_or(Error::GateClosed)?;
        let preparation = retry.draft().postpaid_stamina_preparation(world.revision)?;
        let reserved = self
            .store
            .resources()
            .begin_postpaid_stamina_retry(preparation, retry.scope(), clock, now)
            .await?;
        self.execute_stamina(retry.draft, &reserved, flight, clock, cancel)
            .await
    }
}
