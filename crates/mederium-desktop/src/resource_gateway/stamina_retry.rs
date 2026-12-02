//! Fixed-count approval followed by one new Stamina reservation and dispatch.
use super::*;
use crate::{resource_probe::ApprovedResourceProbe, resource_stamina_retry::ApprovedStaminaRetry};
impl NativeHttpSource for ApprovedStaminaRetry {
    fn signal(&self) -> &crate::dispatch_permit::SignalPermit {
        self.draft().signal()
    }
    fn route(&self) -> &crate::route_policy::RouteSnapshot {
        self.draft().route()
    }
    fn identity(&self) -> &crate::resource_ledger::RequestIdentity {
        self.draft().identity()
    }
    async fn validate_source(&self, store: &Generation2Store) -> Result<(), Error> {
        Self::validate_source(self, store).await
    }
}
impl NativeFixedCountSource for ApprovedStaminaRetry {
    fn world_id(&self) -> &str {
        self.draft().world_id()
    }
    fn payload(&self) -> &crate::resource_payload::FrozenResourcePayload {
        self.draft().payload()
    }
    fn generation_id(&self) -> &str {
        self.draft().generation_id()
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
            .link_stamina_retry_metadata(
                self.scope(),
                reserved,
                self.draft().identity(),
                clock,
                reading,
            )
            .await
    }
}
impl NativeFixedCountSource for ApprovedResourceProbe {
    fn world_id(&self) -> &str {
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
        let count = self
            .count_fixed(&retry, flight, clock, cancel.clone())
            .await?;
        let now = clock.observed_reading().ok_or(Error::GateClosed)?;
        self.store
            .resources()
            .stamina_retry_bound(
                retry.scope(),
                &count,
                retry.draft().payload(),
                retry.draft().token_contract(),
                retry.draft().identity(),
                clock,
                now,
            )
            .await?;
        let request = retry.draft().stamina_retry_request(count)?;
        let review = self
            .store
            .resources()
            .review_world_retry(&retry.receipt().old_execution_id, request, clock, now)
            .await?;
        let approved = self
            .store
            .resources()
            .approve_world_retry(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                retry.draft().identity(),
                clock,
                now,
            )
            .await?;
        let reserved = approved.request.ok_or(Error::AlreadySent)?;
        let id = reserved.execution_id().to_owned();
        let reserved = match retry
            .draft()
            .attach_stamina_retry(self.store, reserved, clock, now.utc_ms)
            .await
        {
            Ok(reserved) => reserved,
            Err(error) => {
                self.store.resources().cancel_unclaimed(&id).await?;
                return Err(error.into());
            }
        };
        self.execute_stamina(retry.draft, &reserved, flight, clock, cancel)
            .await
    }
}
