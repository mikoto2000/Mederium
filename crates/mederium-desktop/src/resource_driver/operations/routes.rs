//! Current native observations only. No route snapshot is accepted from IPC.
use super::*;
use crate::{
    catalog::ConnectionDto,
    network_observation::{
        observe_route, AddressResolver, NativeNetworkSource, NetworkSource, ObservationFailure,
        OsAddressResolver,
    },
    route_consents::{RouteConsentReceipt, RouteReviewDto},
    route_policy::PlaintextConsent,
};
use std::time::Duration;
pub(super) fn route_observation_error(error: ObservationFailure) -> Error {
    match error {
        ObservationFailure::InvalidInput => Error::InvalidInput,
        ObservationFailure::Resolution => Error::ConnectionAddressUnresolved,
        ObservationFailure::Timeout => Error::ConnectionTimedOut,
        ObservationFailure::NetworkUnavailable => Error::ConnectionNetworkUnavailable,
        ObservationFailure::NetworkChanged | ObservationFailure::InterfaceMismatch => {
            Error::ConnectionRouteChanged
        }
        ObservationFailure::PolicyDenied => Error::ConnectionRouteBlocked,
    }
}

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    async fn route_context(&self, id: &str, revision: i64) -> Result<(ConnectionDto, u64), Error> {
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        let epoch = self.epoch.load(Ordering::Acquire);
        if self.suspended.load(Ordering::Acquire)
            || self.closing.load(Ordering::Acquire)
            || epoch == u64::MAX
        {
            return Err(Error::GateClosed);
        }
        let connection = self
            .store
            .catalog()
            .await?
            .connections
            .into_iter()
            .find(|c| c.id == id && c.revision == revision)
            .ok_or(Error::Conflict)?;
        Ok((connection, epoch))
    }
    pub async fn review_connection_route(
        &self,
        id: &str,
        revision: i64,
        interface: Option<u32>,
        native_enabled: bool,
    ) -> Result<RouteReviewDto, Error> {
        self.review_connection_route_with(
            id,
            revision,
            interface,
            native_enabled,
            &OsAddressResolver,
            &NativeNetworkSource,
        )
        .await
    }
    pub async fn approve_connection_route(
        &self,
        command: &str,
        review: &str,
        consent: PlaintextConsent,
        native_enabled: bool,
    ) -> Result<RouteConsentReceipt, Error> {
        self.approve_connection_route_with(
            command,
            review,
            consent,
            native_enabled,
            &OsAddressResolver,
            &NativeNetworkSource,
        )
        .await
    }
    pub(crate) async fn review_connection_route_with<R: AddressResolver, N: NetworkSource>(
        &self,
        id: &str,
        revision: i64,
        interface: Option<u32>,
        native_enabled: bool,
        resolver: &R,
        network: &N,
    ) -> Result<RouteReviewDto, Error> {
        let lease = self.lease()?;
        if !native_enabled {
            return Err(Error::GateClosed);
        }
        let (connection, epoch) = self.route_context(id, revision).await?;
        {
            let mut state = self.state.lock().await;
            state.clear_stopped_handles();
        }
        self.route_consents.clear_pending().await;
        self.admission.activate();
        let permit = lease.permit(self.admission.permit());
        // The lease stays owned but no app mutex/transaction spans observation.
        let route = crate::dispatch_permit::guard(
            &permit,
            observe_route(
                resolver,
                network,
                &connection.url,
                interface,
                Duration::from_secs(10),
            ),
        )
        .await
        .map_err(|_| Error::GateClosed)?
        .map_err(route_observation_error)?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if !permit.is_current() || self.epoch.load(Ordering::Acquire) != epoch {
            return Err(Error::GateClosed);
        }
        let review = self
            .route_consents
            .review(
                self.store.native_catalog(),
                id,
                revision,
                &route,
                self.time.monotonic_millis(),
            )
            .await?;
        state.route_review = Some((review.review_id.clone(), epoch));
        Ok(review)
    }
    pub(crate) async fn approve_connection_route_with<R: AddressResolver, N: NetworkSource>(
        &self,
        command: &str,
        review: &str,
        consent: PlaintextConsent,
        native_enabled: bool,
        resolver: &R,
        network: &N,
    ) -> Result<RouteConsentReceipt, Error> {
        let lease = self.lease()?;
        if !native_enabled {
            return Err(Error::GateClosed);
        }
        {
            let mut state = self.state.lock().await;
            self.observe_epoch(&mut state);
            require_stopped(&state)?;
            if self.suspended.load(Ordering::Acquire) || self.closing.load(Ordering::Acquire) {
                return Err(Error::GateClosed);
            }
        }
        if let Some(receipt) = self
            .store
            .native_catalog()
            .route_consent_replay(command, review, consent)
            .await?
        {
            return Ok(receipt);
        }
        let epoch = self.epoch.load(Ordering::Acquire);
        {
            let state = self.state.lock().await;
            if !state
                .route_review
                .as_ref()
                .is_some_and(|(id, e)| id == review && *e == epoch)
            {
                return Err(Error::GateClosed);
            }
        }
        let (id, revision, frozen) = self.route_consents.pending_context(review).await?;
        let (connection, current_epoch) = self.route_context(&id, revision).await?;
        if epoch != current_epoch {
            return Err(Error::GateClosed);
        }
        let permit = lease.permit(self.admission.permit());
        let route = crate::dispatch_permit::guard(
            &permit,
            observe_route(
                resolver,
                network,
                &connection.url,
                frozen.interface(),
                Duration::from_secs(10),
            ),
        )
        .await
        .map_err(|_| Error::GateClosed)?
        .map_err(route_observation_error)?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        require_stopped(&state)?;
        if !permit.is_current()
            || self.epoch.load(Ordering::Acquire) != epoch
            || !state
                .route_review
                .as_ref()
                .is_some_and(|(id, e)| id == review && *e == epoch)
        {
            return Err(Error::GateClosed);
        }
        let receipt = self
            .route_consents
            .approve_generation2(
                &self.store,
                command,
                review,
                consent,
                &route,
                self.time.monotonic_millis(),
            )
            .await?;
        state.route_review = None;
        Ok(receipt)
    }
}
