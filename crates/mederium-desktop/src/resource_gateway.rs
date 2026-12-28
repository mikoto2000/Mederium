//! Single-attempt token-resource HTTP composition. No fee/Requests accounts.
// ALPHA_TASK 8.8 readiness evidence remains unchanged by retiring the old
// financial gateway: phase-3 COUNTED_PROVIDER_RESULT.json, fixed Responses wire.
pub(crate) const COUNTED_PROVIDER_READY: bool = true;
use crate::{
    credential_commands::DispatchCredentialRef,
    dispatch_permit::{self, DispatchPermit, StartedFlight},
    generation2::Generation2Store,
    network_observation::{observe_route, AddressResolver, NetworkSource},
    resource_binding::NativeResourceDraft,
    resource_ledger::{
        CommunicationFact, CountedResourceInput, MetadataCountClaim, NativeOutcome,
        ReservedResourceRequest, ResidentAssessmentState, ResourceClockSession,
        ResourceConnectionIssue, ResourceDispatchClaim, ResourceLedger, ResourceUsage, ResultFact,
        TokenPurpose,
    },
    response_contract::ResultFailure,
    route_policy::AuthMode,
    transport::{
        HeaderObservationFailure, HeaderObserver, ModelEndpoint, PinnedTransport, RequestEvidence,
        TransportError, TransportFailure, TransportLimits, TransportResponse,
    },
};
use mederium_domain::{
    budget::{ClockReading, ClockStatus},
    Error,
};
use std::{future::Future, pin::Pin, time::Duration};
use tokio::sync::watch;
// Release the admission lock after initiating transport, even if the first
// poll has to wait. Holding it until headers would serialize in-flight work.
async fn ordered_transport_start<T>(
    order: tokio::sync::MutexGuard<'_, ()>,
    wire: impl Future<Output = T>,
) -> T {
    tokio::pin!(wire);
    let mut order = Some(order);
    std::future::poll_fn(|cx| {
        let next = wire.as_mut().poll(cx);
        drop(order.take());
        next
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceGatewayFailure {
    Admission(Error),
    Transport(TransportFailure),
    Result(ResultFailure),
    Invalidated,
}
impl ResourceGatewayFailure {
    pub(crate) fn public_error(self) -> Error {
        match self {
            Self::Admission(error) => error,
            Self::Result(ResultFailure::ContextLengthExceeded) => Error::ProviderContextExceeded,
            _ => Error::GateClosed,
        }
    }
}
impl From<Error> for ResourceGatewayFailure {
    fn from(value: Error) -> Self {
        Self::Admission(value)
    }
}
mod companion;
mod probe;
/// Only native-owned source types implement this internal boundary.
/// It reuses route/key/transport checks without granting resource authority.
pub(crate) trait NativeHttpSource: Sync {
    fn signal(&self) -> &crate::dispatch_permit::SignalPermit;
    fn route(&self) -> &crate::route_policy::RouteSnapshot;
    fn identity(&self) -> &crate::resource_ledger::RequestIdentity;
    fn validate_source(
        &self,
        store: &Generation2Store,
    ) -> impl Future<Output = Result<(), Error>> + Send;
    fn revalidate_route(
        &self,
        store: &Generation2Store,
        observed: &crate::route_policy::RouteSnapshot,
    ) -> impl Future<Output = Result<crate::route_policy::RouteApproval, Error>> + Send {
        async move {
            self.validate_source(store).await?;
            let facts = self.identity().facts();
            store
                .native_catalog()
                .connection_route_approval(
                    &facts.connection_id,
                    facts.connection_revision,
                    facts.route_revision,
                    observed,
                )
                .await
        }
    }
}
impl NativeHttpSource for NativeResourceDraft {
    fn signal(&self) -> &crate::dispatch_permit::SignalPermit {
        NativeResourceDraft::signal(self)
    }
    fn route(&self) -> &crate::route_policy::RouteSnapshot {
        NativeResourceDraft::route(self)
    }
    fn identity(&self) -> &crate::resource_ledger::RequestIdentity {
        NativeResourceDraft::identity(self)
    }
    async fn validate_source(&self, store: &Generation2Store) -> Result<(), Error> {
        NativeResourceDraft::validate_source(self, store).await
    }
}
impl NativeHttpSource for crate::resource_probe::ApprovedResourceProbe {
    fn signal(&self) -> &crate::dispatch_permit::SignalPermit {
        Self::signal(self)
    }
    fn route(&self) -> &crate::route_policy::RouteSnapshot {
        Self::route(self)
    }
    fn identity(&self) -> &crate::resource_ledger::RequestIdentity {
        Self::identity(self)
    }
    async fn validate_source(&self, store: &Generation2Store) -> Result<(), Error> {
        Self::validate_source(self, store).await
    }
}
mod memory_recovery;
mod stamina_retry;
pub(super) trait NativeFixedCountSource: NativeHttpSource {
    fn world_id(&self) -> &str;
    fn payload(&self) -> &crate::resource_payload::FrozenResourcePayload;
    fn generation_id(&self) -> &str;
    fn validate_count_scope(
        &self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> impl Future<Output = Result<(), Error>> + Send;
    fn link_count(
        &self,
        store: &Generation2Store,
        reserved: &crate::resource_ledger::ReservedMetadataCount,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> impl Future<Output = Result<(), Error>> + Send;
}
struct CountHeaders<'a> {
    ledger: &'a ResourceLedger,
    claim: &'a MetadataCountClaim,
}
impl HeaderObserver for CountHeaders<'_> {
    async fn received(&self, status: u16) -> Result<(), HeaderObservationFailure> {
        self.ledger
            .record_metadata_headers(self.claim, status)
            .await
            .map_err(|_| HeaderObservationFailure)
    }
}
struct GenerationHeaders<'a> {
    ledger: &'a ResourceLedger,
    claim: &'a ResourceDispatchClaim,
}
impl HeaderObserver for GenerationHeaders<'_> {
    async fn received(&self, status: u16) -> Result<(), HeaderObservationFailure> {
        self.ledger
            .record_headers(self.claim, status)
            .await
            .map_err(|_| HeaderObservationFailure)
    }
}
enum ResourceResult {
    Decision(mederium_engine::resource_turn::Decision),
    Utterance(String),
    Summary(String),
    MemoryTraits(crate::memory_trait_contract::Assessment),
}
pub struct ResourceGateway<'a, R, N, C> {
    store: &'a Generation2Store,
    resolver: &'a R,
    network: &'a N,
    now: &'a C,
    limits: TransportLimits,
    default_generation_timeout: std::time::Duration,
    #[cfg(all(
        windows,
        any(feature = "app-shell", feature = "local-evaluation-cli", test)
    ))]
    pub(crate) selected_budget: Option<&'a crate::local_evaluation::selected::RequestBudget>,
    #[cfg(feature = "experiment-dev")]
    pub(crate) experiment_budget: Option<crate::experiment::admission::DispatchBudget>,
    #[cfg(test)]
    pub(crate) test_root: Option<reqwest::Certificate>,
    #[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
    pub(crate) test_wire: Option<std::sync::Arc<dyn crate::transport::RawWire>>,
}
impl<'a, R: AddressResolver, N: NetworkSource, C: Fn() -> Result<ClockReading, Error>>
    ResourceGateway<'a, R, N, C>
{
    pub fn new(
        store: &'a Generation2Store,
        resolver: &'a R,
        network: &'a N,
        now: &'a C,
        limits: TransportLimits,
    ) -> Self {
        Self {
            store,
            resolver,
            network,
            now,
            limits,
            default_generation_timeout: limits.total,
            #[cfg(all(
                windows,
                any(feature = "app-shell", feature = "local-evaluation-cli", test)
            ))]
            selected_budget: None,
            #[cfg(feature = "experiment-dev")]
            experiment_budget: None,
            #[cfg(test)]
            test_root: None,
            #[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
            test_wire: None,
        }
    }
    pub(crate) fn new_product(
        store: &'a Generation2Store,
        resolver: &'a R,
        network: &'a N,
        now: &'a C,
        limits: TransportLimits,
    ) -> Self {
        let mut gateway = Self::new(store, resolver, network, now, limits);
        gateway.default_generation_timeout = std::time::Duration::from_secs(
            crate::resource_ledger::DEFAULT_GENERATION_TIMEOUT_SECONDS.into(),
        );
        gateway
    }

    #[cfg(feature = "experiment-dev")]
    fn guard_experiment<S: NativeHttpSource>(
        &self,
        transport: PinnedTransport,
        draft: &S,
        payload: &crate::resource_payload::FrozenResourcePayload,
        id: &str,
        endpoint: ModelEndpoint,
    ) -> Result<PinnedTransport, ResourceGatewayFailure> {
        match &self.experiment_budget {
            Some(budget) => {
                let reservation = budget
                    .actual_request(id, draft.identity(), draft.route(), payload, endpoint)
                    .map_err(Error::from)?;
                Ok(transport.with_experiment_reservation(reservation))
            }
            None => Ok(transport),
        }
    }

    #[cfg(feature = "experiment-dev")]
    async fn settle_experiment(
        &self,
        id: &str,
        counting: bool,
    ) -> Result<(), ResourceGatewayFailure> {
        if let Some(budget) = &self.experiment_budget {
            Box::pin(budget.settle_g2(id, self.store, counting)).await?;
        }
        Ok(())
    }

    pub(crate) async fn refresh(
        &self,
        clock: &mut ResourceClockSession,
    ) -> Result<i64, ResourceGatewayFailure> {
        let reading = (self.now)()?;
        let status = self.store.resources().observe_clock(clock, reading).await?;
        if status != ClockStatus::Trusted {
            return Err(Error::GateClosed.into());
        }
        Ok(reading.utc_ms)
    }
    fn current<S: NativeHttpSource, F: DispatchPermit>(
        &self,
        draft: &S,
        flight: &F,
        cancel: &watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        if !draft.signal().is_current()
            || !flight.is_current()
            || *cancel.borrow()
            || cancel.has_changed().is_err()
        {
            Err(ResourceGatewayFailure::Invalidated)
        } else {
            Ok(())
        }
    }
    async fn transport<S: NativeHttpSource, F: DispatchPermit>(
        &self,
        draft: &S,
        flight: &F,
        endpoint: ModelEndpoint,
        limits: TransportLimits,
    ) -> Result<PinnedTransport, ResourceGatewayFailure> {
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("gateway");
        #[cfg(all(test, feature = "experiment-dev", windows))]
        if crate::experiment::ir06::worker() {
            return Err(ResourceGatewayFailure::Admission(Error::SendingDisabled));
        }
        #[cfg(feature = "experiment-dev")]
        if self.test_wire.is_none()
            && self
                .experiment_budget
                .as_ref()
                .is_none_or(|budget| !budget.permits_sockets())
        {
            return Err(ResourceGatewayFailure::Admission(Error::SendingDisabled));
        }
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        if self.selected_budget.is_some() {
            if !matches!(
                endpoint,
                ModelEndpoint::ChatCompletions | ModelEndpoint::Responses
            ) {
                return Err(ResourceGatewayFailure::Admission(Error::SendingDisabled));
            }
        }
        #[cfg(feature = "local-evaluation-fixture")]
        if self.test_wire.is_none() || draft.identity().facts().credential_revision.is_some() {
            return Err(ResourceGatewayFailure::Admission(Error::SendingDisabled));
        }
        draft.validate_source(self.store).await?;
        let fresh = dispatch_permit::guard(
            flight,
            observe_route(
                self.resolver,
                self.network,
                draft.route().base_url(),
                draft.route().interface(),
                Duration::from_secs(10),
            ),
        )
        .await
        .map_err(|_| ResourceGatewayFailure::Invalidated)?
        .map_err(|_| ResourceGatewayFailure::Admission(Error::GateClosed))?;
        let approval = draft.revalidate_route(self.store, &fresh).await?;
        let facts = draft.identity().facts();
        let result = if let Some(credential_revision) = facts.credential_revision {
            PinnedTransport::authenticated_generation2_at_endpoint(
                self.store,
                &approval,
                &fresh,
                &DispatchCredentialRef {
                    connection_id: facts.connection_id.clone(),
                    connection_revision: facts.connection_revision,
                    credential_revision,
                    consent_revision: facts.route_revision,
                },
                limits,
                endpoint,
            )
            .await
        } else {
            PinnedTransport::new_at_endpoint(
                &approval,
                &fresh,
                AuthMode::None,
                facts.route_revision,
                limits,
                endpoint,
            )
        };
        let transport = result.map_err(ResourceGatewayFailure::Transport)?;
        #[cfg(feature = "experiment-dev")]
        let transport = if let Some(ca) = self
            .experiment_budget
            .as_ref()
            .and_then(|b| b.tls_root.as_ref())
        {
            transport
                .with_experiment_ca(ca.clone())
                .map_err(ResourceGatewayFailure::Transport)?
        } else {
            transport
        };
        #[cfg(test)]
        let transport = if let Some(root) = &self.test_root {
            transport
                .with_test_root(root.clone())
                .map_err(ResourceGatewayFailure::Transport)?
        } else {
            transport
        };
        #[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
        let transport = if let Some(wire) = &self.test_wire {
            transport.with_test_wire(wire.clone())
        } else {
            transport
        };
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        let transport = if let Some(window) = self
            .selected_budget
            .and_then(|budget| budget.dispatch_window())
        {
            transport.with_dispatch_window(window)
        } else {
            transport
        };
        Ok(transport)
    }
    /// Observe the injected clock during long HTTP waits without holding any DB
    /// transaction or application mutex over the network future.
    async fn wait_http<T: Future<Output = Result<TransportResponse, TransportError>>>(
        &self,
        future: T,
        clock: &mut ResourceClockSession,
    ) -> Result<TransportResponse, TransportError> {
        tokio::pin!(future);
        let mut timer = tokio::time::interval(Duration::from_secs(15));
        timer.tick().await;
        loop {
            tokio::select! {
                result=&mut future=>return result,
                _=timer.tick()=>if self.refresh(clock).await.is_err(){return Err(TransportError{kind:TransportFailure::DispatchInvalidated,evidence:RequestEvidence::Unknown});}
            }
        }
    }
    pub async fn count<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<CountedResourceInput, ResourceGatewayFailure> {
        crate::profile::measure(
            crate::profile::Operation::TokenCount,
            crate::profile::Ids::execution(draft.generation_id()),
            self.count_profiled(draft, flight, clock, cancel),
        )
        .await
    }

    async fn count_profiled<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        flight: &F,
        clock: &mut ResourceClockSession,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<CountedResourceInput, ResourceGatewayFailure> {
        if draft.recovery_binding().is_some() {
            return Err(Error::GateClosed.into());
        }
        let is_stamina_retry: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_stamina_retry_reviews WHERE execution_id=?)",
        )
        .bind(draft.generation_id())
        .fetch_one(&self.store.resources().pool)
        .await
        .map_err(|_| Error::Storage)?;
        if is_stamina_retry {
            return Err(Error::GateClosed.into());
        }
        self.current(draft, flight, &cancel)?;
        draft.validate_source(self.store).await?;
        let utc = self.refresh(clock).await?;
        if let Some(counted) = self
            .store
            .resources()
            .restore_completed_count(draft)
            .await?
        {
            self.current(draft, flight, &cancel)?;
            draft.validate_source(self.store).await?;
            return Ok(counted);
        }
        self.store
            .resources()
            .preflight_resource_count(draft.world_id(), clock, utc)
            .await?;
        if draft.payload().endpoint() != ModelEndpoint::Responses {
            return Err(Error::GateClosed.into());
        }
        let count = uuid::Uuid::new_v4().to_string();
        let reserved = self
            .store
            .resources()
            .prepare_bound_metadata_count(
                draft.world_id(),
                &count,
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                clock,
                utc,
            )
            .await?;
        let transport = match self
            .transport(
                draft,
                flight,
                ModelEndpoint::ResponseInputTokens,
                self.limits,
            )
            .await
        {
            Ok(transport) => transport,
            Err(error) => {
                if let ResourceGatewayFailure::Transport(kind) = error {
                    if let Some(issue) = ResourceConnectionIssue::for_transport(kind) {
                        self.store
                            .resources()
                            .quarantine_metadata(&reserved, issue)
                            .await?;
                    }
                }
                return Err(error);
            }
        };
        let utc = self.refresh(clock).await?;
        self.current(draft, flight, &cancel)?;
        draft.validate_source(self.store).await?;
        #[cfg(feature = "experiment-dev")]
        let transport = self.guard_experiment(
            transport,
            draft,
            draft.payload(),
            reserved.count_id(),
            ModelEndpoint::ResponseInputTokens,
        )?;
        let claim = self
            .store
            .resources()
            .claim_metadata_count(&reserved, draft.identity(), clock, utc)
            .await?;
        let observer = CountHeaders {
            ledger: self.store.resources(),
            claim: &claim,
        };
        let permit = StartedFlight::new(draft.signal(), flight);
        let response = match self
            .wait_http(
                transport.post_chat_observed(
                    draft.payload().count_body(),
                    &mut cancel,
                    &permit,
                    &observer,
                ),
                clock,
            )
            .await
        {
            Ok(response) => response,
            Err(error) => {
                let recorded = self
                    .store
                    .resources()
                    .record_metadata_transport_failure(&claim, &error)
                    .await;
                let quarantine =
                    if let Some(issue) = ResourceConnectionIssue::for_transport(error.kind) {
                        self.store
                            .resources()
                            .quarantine_metadata(&reserved, issue)
                            .await
                    } else {
                        Ok(())
                    };
                recorded?;
                quarantine?;
                return Err(ResourceGatewayFailure::Transport(error.kind));
            }
        };
        let evidence = match response.into_input_count() {
            Ok(evidence) => evidence,
            Err(failure) => {
                let issue = if failure == ResultFailure::CredentialEcho {
                    ResourceConnectionIssue::SecurityRejected
                } else {
                    ResourceConnectionIssue::ProviderRejected
                };
                let recorded = self.store.resources().fail_metadata_count(&claim).await;
                let quarantine = self
                    .store
                    .resources()
                    .quarantine_metadata(&reserved, issue)
                    .await;
                recorded?;
                quarantine?;
                return Err(ResourceGatewayFailure::Result(failure));
            }
        };
        let counted = self
            .store
            .resources()
            .complete_metadata_count(&claim, &evidence)
            .await?;
        #[cfg(feature = "experiment-dev")]
        self.settle_experiment(claim.count_id(), true).await?;
        self.current(draft, flight, &cancel)?;
        draft.validate_source(self.store).await?;
        Ok(counted)
    }
    async fn finish_resource_attempt(
        &self,
        draft: &NativeResourceDraft,
        id: &str,
    ) -> Result<(), Error> {
        if draft.payload().purpose() == TokenPurpose::Stamina {
            self.store.resources().finish_stamina(id).await?;
        }
        Ok(())
    }
    // The fixed greeting probe has its own approval and transport limits.
    async fn generation_limits(
        &self,
        purpose: TokenPurpose,
        connection_id: &str,
    ) -> Result<(TransportLimits, Option<std::time::Duration>), Error> {
        let mut limits = self.limits;
        match purpose {
            TokenPurpose::Decision
            | TokenPurpose::Utterance
            | TokenPurpose::Summary
            | TokenPurpose::Stamina
            | TokenPurpose::MemoryTraits => {
                limits.total = self
                    .store
                    .resources()
                    .generation_timeout(connection_id, self.default_generation_timeout)
                    .await?;
                #[cfg(all(
                    windows,
                    any(feature = "app-shell", feature = "local-evaluation-cli", test)
                ))]
                if let Some(budget) = self.selected_budget {
                    limits.total = limits.total.min(budget.remaining()?);
                }
                Ok((limits, Some(limits.total)))
            }
            TokenPurpose::ConnectionTest => Ok((limits, None)),
        }
    }

    async fn attempt<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<(ResourceDispatchClaim, TransportResponse), ResourceGatewayFailure> {
        crate::profile::measure(
            crate::profile::Operation::LlmRequest,
            crate::profile::Ids::execution(draft.generation_id()),
            Box::pin(self.attempt_profiled(draft, reserved, flight, clock, cancel)),
        )
        .await
    }

    // The preflight/claim state drops before the transport future is polled.
    async fn prepare_dispatch<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: &watch::Receiver<bool>,
    ) -> Result<
        (
            PinnedTransport,
            ResourceDispatchClaim,
            tokio::sync::MutexGuard<'_, ()>,
            Option<std::time::Duration>,
        ),
        ResourceGatewayFailure,
    > {
        self.current(draft, flight, cancel)?;
        Box::pin(draft.validate_dispatch_source(self.store)).await?;
        let utc = self.refresh(clock).await?;
        if !reserved.postpaid {
            self.store
                .resources()
                .validate_reserved_count(
                    reserved,
                    draft.payload(),
                    draft.token_contract(),
                    clock,
                    utc,
                )
                .await?;
        }
        let (limits, timeout) = self
            .generation_limits(
                draft.payload().purpose(),
                &draft.identity().facts().connection_id,
            )
            .await?;
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        if let Some(budget) = self.selected_budget {
            Box::pin(budget.authorize(
                self.store,
                reserved.execution_id(),
                draft.payload().purpose(),
                utc,
            ))
            .await?;
        }
        let transport =
            Box::pin(self.transport(draft, flight, draft.payload().endpoint(), limits)).await?;
        let order = self.store.resources().dispatch_order.lock().await;
        let utc = self.refresh(clock).await?;
        self.current(draft, flight, cancel)?;
        Box::pin(draft.validate_dispatch_source(self.store)).await?;
        #[cfg(feature = "experiment-dev")]
        let transport = self.guard_experiment(
            transport,
            draft,
            draft.payload(),
            reserved.execution_id(),
            draft.payload().endpoint(),
        )?;
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        if let Some(budget) = self.selected_budget {
            budget.remaining()?;
        }
        self.store
            .resources()
            .record_send_intent(reserved, clock, utc)
            .await?;
        let ledger = self.store.resources();
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        if self.selected_budget.is_some() {
            let claim = ledger
                .claim_evaluation_dispatch(reserved, clock, utc, self.store, draft)
                .await?;
            return Ok((transport, claim, order, timeout));
        }
        let claim = if draft.turn_retry_id().is_some() {
            ledger
                .claim_dispatch_checked(
                    reserved,
                    draft.identity(),
                    clock,
                    utc,
                    Some((self.store, draft)),
                )
                .await?
        } else {
            ledger
                .claim_dispatch(reserved, draft.identity(), clock, utc)
                .await?
        };
        Ok::<_, ResourceGatewayFailure>((transport, claim, order, timeout))
    }

    async fn attempt_profiled<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<(ResourceDispatchClaim, TransportResponse), ResourceGatewayFailure> {
        if draft.generation_id() != reserved.execution_id() {
            return Err(Error::InvalidInput.into());
        }
        #[cfg(feature = "diagnostic-dev")]
        self.store
            .resources()
            .trace_execution(
                reserved.execution_id(),
                crate::diagnostic::observations::ExecutionStage::Reserved,
            )
            .await;
        let before_claim =
            Box::pin(self.prepare_dispatch(draft, reserved, flight, clock, &cancel)).await;
        let (transport, claim, order, timeout) = match before_claim {
            Ok(ready) => ready,
            Err(error) => {
                if let ResourceGatewayFailure::Transport(kind) = error {
                    if let Some(issue) = ResourceConnectionIssue::for_transport(kind) {
                        self.store
                            .resources()
                            .quarantine_generation(reserved, issue)
                            .await?;
                    }
                }
                let cancel = self
                    .store
                    .resources()
                    .cancel_unclaimed(reserved.execution_id())
                    .await;
                let fixed = self
                    .finish_resource_attempt(draft, reserved.execution_id())
                    .await;
                cancel?;
                fixed?;
                return Err(error);
            }
        };
        #[cfg(all(test, windows))]
        if self.selected_budget.is_some() && draft.payload().purpose() == TokenPurpose::Stamina {
            crate::resource_driver::selected::test_port::pause_for_process_exit(
                "claimed",
                reserved.execution_id(),
            )
            .await;
        }
        let observer = GenerationHeaders {
            ledger: self.store.resources(),
            claim: &claim,
        };
        let permit = StartedFlight::new(draft.signal(), flight);
        let transport = if let Some(timeout) = timeout {
            let _ = self
                .store
                .resources()
                .record_generation_timeout(&claim, timeout)
                .await;
            transport.with_generation_profile(reserved.execution_id())
        } else {
            transport
        };
        let started = std::time::Instant::now();
        let cancel_at_wire = cancel.clone();
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        let selected = self.selected_budget;
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        let checked_start = selected.is_some() || draft.turn_retry_id().is_some();
        #[cfg(not(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        )))]
        let checked_start = draft.turn_retry_id().is_some();
        let authorize_start = || {
            // For a normal observation retry, Stop and the initial wire poll
            // are ordered by the driver's same short synchronous fence.
            let order = if draft.is_observation_retry() {
                let order = flight
                    .observation_start_order()
                    .ok_or(TransportFailure::DispatchInvalidated)?;
                Some(
                    order
                        .lock()
                        .map_err(|_| TransportFailure::DispatchInvalidated)?,
                )
            } else {
                None
            };
            if checked_start
                && (!draft.signal().is_current()
                    || !flight.is_current()
                    || *cancel_at_wire.borrow()
                    || cancel_at_wire.has_changed().is_err())
            {
                return Err(TransportFailure::DispatchInvalidated);
            }
            Ok(order)
        };
        let acquire_start_guard = async {
            #[cfg(all(
                windows,
                any(feature = "app-shell", feature = "local-evaluation-cli", test)
            ))]
            if let Some(budget) = selected {
                return budget.origin_dispatch_guard().await.map(Some).map_err(
                    |error| match error {
                        Error::BudgetInsufficient => TransportFailure::TotalTimeout,
                        Error::TurnInterrupted => TransportFailure::Cancelled,
                        _ => TransportFailure::DispatchInvalidated,
                    },
                );
            }
            Ok(None::<sqlx::Transaction<'static, sqlx::Sqlite>>)
        };
        // Check Send here instead of making the comparison task's future
        // carry the full HTTP implementation type through its callers.
        let wire: Pin<Box<dyn Future<Output = Result<TransportResponse, TransportError>> + Send>> =
            Box::pin(ordered_transport_start(
                order,
                transport.post_chat_with_start_check(
                    draft.payload().generation_body(),
                    &mut cancel,
                    &permit,
                    &observer,
                    &authorize_start,
                    acquire_start_guard,
                ),
            ));
        let response = Box::pin(self.wait_http(wire, clock)).await;
        if timeout.is_some() {
            let _ = self
                .store
                .resources()
                .record_generation_elapsed(&claim, started.elapsed())
                .await;
        }
        let response = match response {
            Ok(response) => response,
            Err(error) => {
                let facts = self
                    .store
                    .resources()
                    .record_transport_failure(&claim, &error)
                    .await;
                let fixed = self
                    .finish_resource_attempt(draft, reserved.execution_id())
                    .await;
                // A selected claim with durable no-send proof is fenced by
                // the evaluation ledger to its own continuation. Every other
                // transport failure still uses the product quarantine.
                #[cfg(all(
                    windows,
                    any(feature = "app-shell", feature = "local-evaluation-cli", test)
                ))]
                let evaluation_unsent = facts.is_ok()
                    && self.selected_budget.is_some()
                    && crate::local_evaluation::selected::accounting::can_retry_unsent(&error);
                #[cfg(not(all(
                    windows,
                    any(feature = "app-shell", feature = "local-evaluation-cli", test)
                )))]
                let evaluation_unsent = false;
                let issue = (!evaluation_unsent)
                    .then(|| ResourceConnectionIssue::for_transport(error.kind))
                    .flatten();
                let quarantine = if let Some(issue) = issue {
                    self.store
                        .resources()
                        .quarantine_generation(reserved, issue)
                        .await
                } else {
                    Ok(())
                };
                facts?;
                fixed?;
                quarantine?;
                return Err(ResourceGatewayFailure::Transport(error.kind));
            }
        };
        Ok((claim, response))
    }
    pub async fn execute_decision<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<mederium_engine::resource_turn::Decision, ResourceGatewayFailure> {
        crate::profile::measure(
            crate::profile::Operation::Decision,
            crate::profile::Ids::execution(draft.generation_id()),
            self.execute_decision_profiled(draft, reserved, flight, clock, cancel),
        )
        .await
    }
    async fn execute_decision_profiled<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<mederium_engine::resource_turn::Decision, ResourceGatewayFailure> {
        if draft.payload().purpose() != TokenPurpose::Decision {
            return Err(Error::InvalidInput.into());
        }
        match self
            .execute_accounted(draft, reserved, flight, clock, cancel)
            .await?
        {
            ResourceResult::Decision(d) => Ok(d),
            _ => Err(Error::InvalidInput.into()),
        }
    }
    pub async fn execute_utterance<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<String, ResourceGatewayFailure> {
        crate::profile::measure(
            crate::profile::Operation::Utterance,
            crate::profile::Ids::execution(draft.generation_id()),
            self.execute_utterance_profiled(draft, reserved, flight, clock, cancel),
        )
        .await
    }
    async fn execute_utterance_profiled<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<String, ResourceGatewayFailure> {
        if draft.payload().purpose() != TokenPurpose::Utterance {
            return Err(Error::InvalidInput.into());
        }
        match self
            .execute_accounted(draft, reserved, flight, clock, cancel)
            .await?
        {
            ResourceResult::Utterance(text) => Ok(text),
            _ => Err(Error::InvalidInput.into()),
        }
    }
    pub async fn execute_summary<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<String, ResourceGatewayFailure> {
        crate::profile::measure(
            crate::profile::Operation::MemoryCompression,
            crate::profile::Ids::execution(draft.generation_id()),
            self.execute_summary_profiled(draft, reserved, flight, clock, cancel),
        )
        .await
    }
    async fn execute_summary_profiled<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<String, ResourceGatewayFailure> {
        if draft.payload().purpose() != TokenPurpose::Summary {
            return Err(Error::InvalidInput.into());
        }
        match self
            .execute_accounted(draft, reserved, flight, clock, cancel)
            .await?
        {
            ResourceResult::Summary(text) => Ok(text),
            _ => Err(Error::InvalidInput.into()),
        }
    }
    pub async fn execute_memory_traits<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        if draft.payload().purpose() != TokenPurpose::MemoryTraits {
            return Err(Error::InvalidInput.into());
        }
        let ResourceResult::MemoryTraits(assessment) = self
            .execute_accounted(draft, reserved, flight, clock, cancel)
            .await?
        else {
            return Err(Error::InvariantViolation.into());
        };
        draft.apply_memory_traits(self.store, assessment).await?;
        Ok(())
    }

    async fn execute_accounted<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<ResourceResult, ResourceGatewayFailure> {
        let (claim, response) = self
            .attempt(draft, reserved, flight, clock, cancel.clone())
            .await?;
        #[cfg(test)]
        crate::memory::resource_runner::tests::phase3_live::record_response(draft, &response);
        let status = response.status;
        let (parsed, reported) = if reserved.postpaid {
            response.resource_contract_and_reported_usage(
                draft.payload().generation_body().len(),
                (draft.payload().purpose() == TokenPurpose::Decision).then(|| {
                    (
                        draft.payload().max_output_tokens(),
                        draft.confirmed_responses_output_contract(),
                    )
                }),
            )
        } else {
            let parsed = response.into_resource_contract();
            let reported = parsed.usage;
            (parsed, reported)
        };
        let validated = parsed.result.and_then(|text| {
            crate::resource_response::validate_reported_reasoning(
                draft.payload().non_reasoning(),
                parsed.usage,
            )?;
            match draft.payload().purpose() {
                TokenPurpose::MemoryTraits => crate::memory_trait_contract::parse(&text)
                    .map(ResourceResult::MemoryTraits)
                    .map_err(ResultFailure::MemoryTraitContract),
                TokenPurpose::Decision => draft.parse_decision(&text).map(ResourceResult::Decision),
                TokenPurpose::Utterance => draft
                    .validate_utterance(&text)
                    .map(|()| ResourceResult::Utterance(text)),
                TokenPurpose::Summary
                    if !text.trim().is_empty()
                        && text.len() <= 1024 * 1024
                        && draft
                            .memory_source()
                            .is_ok_and(|source| source.ratings_valid(&text)) =>
                {
                    Ok(ResourceResult::Summary(text))
                }
                _ => Err(ResultFailure::PurposeContract),
            }
        });
        // An observation retry chain keeps provider evidence even if the
        // full wire was received and local estimation would yield a number.
        let usage = if draft.use_reported_turn_usage(validated.is_ok()) {
            reported
        } else {
            parsed.usage
        };
        let known = matches!(usage,ResourceUsage::Normalized(u) if u.total()?.is_some());
        let issue = if matches!(validated, Err(ResultFailure::CredentialEcho)) {
            Some(ResourceConnectionIssue::SecurityRejected)
        } else if !(200..300).contains(&status) {
            Some(ResourceConnectionIssue::ProviderRejected)
        } else {
            None
        };
        self.store
            .resources()
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: if validated.is_ok() {
                        ResultFact::Valid
                    } else {
                        ResultFact::Invalid
                    },
                    usage,
                },
            )
            .await?;
        let diagnosed = match &validated {
            Err(failure) => {
                self.store
                    .resources()
                    .record_result_failure(&claim, *failure)
                    .await
            }
            Ok(_) => Ok(()),
        };
        #[cfg(feature = "diagnostic-dev")]
        if diagnosed.is_ok()
            && matches!(
                validated,
                Err(ResultFailure::DecisionContract(_) | ResultFailure::OutputTokenLimitReached(_))
            )
        {
            self.store
                .resources()
                .trace_execution(
                    claim.execution_id(),
                    crate::diagnostic::observations::ExecutionStage::DecisionRejected,
                )
                .await;
        }
        let candidate = if let Ok(ResourceResult::Summary(text)) = &validated {
            draft.record_summary_candidate(self.store, text).await
        } else {
            Ok(())
        };
        // The facts remain durable independently of accounting. An unknown
        // postpaid observation can be corrected later without another send.
        let settlements = if known || !reserved.postpaid {
            let world = self
                .store
                .resources()
                .settle_world(reserved.execution_id())
                .await;
            let energy = self
                .store
                .resources()
                .settle_energy(reserved.execution_id())
                .await;
            Some((world, energy))
        } else {
            None
        };
        let quarantine = if let Some(issue) = issue {
            self.store
                .resources()
                .quarantine_generation(reserved, issue)
                .await
        } else {
            Ok(())
        };
        quarantine?;
        candidate?;
        if !known && !reserved.postpaid {
            return Err(Error::AccountingReviewRequired.into());
        }
        if let Some((world, energy)) = settlements {
            world?;
            energy?;
        }
        #[cfg(feature = "experiment-dev")]
        self.settle_experiment(claim.execution_id(), false).await?;
        if !flight.is_current() || *cancel.borrow() || cancel.has_changed().is_err() {
            return Err(ResourceGatewayFailure::Invalidated);
        }
        diagnosed?;
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        if self.selected_budget.is_some() {
            crate::local_evaluation::selected::accounting::require_receipt(
                self.store,
                claim.execution_id(),
            )
            .await?;
        }
        validated.map_err(ResourceGatewayFailure::Result)
    }
    pub async fn execute_stamina<F: DispatchPermit>(
        &self,
        draft: NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        clock: &mut ResourceClockSession,
        cancel: watch::Receiver<bool>,
    ) -> Result<(), ResourceGatewayFailure> {
        if draft.payload().purpose() != TokenPurpose::Stamina {
            return Err(Error::InvalidInput.into());
        }
        let (claim, response) =
            Box::pin(self.attempt(&draft, reserved, flight, clock, cancel.clone())).await?;
        Box::pin(self.complete_stamina(&draft, reserved, flight, &cancel, claim, response)).await
    }

    async fn complete_stamina<F: DispatchPermit>(
        &self,
        draft: &NativeResourceDraft,
        reserved: &ReservedResourceRequest,
        flight: &F,
        cancel: &watch::Receiver<bool>,
        claim: ResourceDispatchClaim,
        response: TransportResponse,
    ) -> Result<(), ResourceGatewayFailure> {
        let status = response.status;
        let parsed = if reserved.postpaid {
            response.into_resource_contract_for_request(draft.payload().generation_body().len())
        } else {
            response.into_resource_contract()
        };
        let known =
            matches!(parsed.usage,ResourceUsage::Normalized(usage) if usage.total()?.is_some());
        let issue = if parsed.result == Err(ResultFailure::CredentialEcho) {
            Some(ResourceConnectionIssue::SecurityRejected)
        } else if !(200..300).contains(&status) {
            Some(ResourceConnectionIssue::ProviderRejected)
        } else {
            None
        };
        self.store
            .resources()
            .record_stamina_observation(
                &claim,
                CommunicationFact::Response,
                parsed.usage,
                parsed.result.as_deref().ok(),
                &[],
            )
            .await?;
        let settled = if known {
            self.store
                .resources()
                .settle_world(reserved.execution_id())
                .await
                .map(Some)
        } else {
            Ok(None)
        };
        let fixed = self
            .store
            .resources()
            .finish_stamina(reserved.execution_id())
            .await;
        #[cfg(feature = "diagnostic-dev")]
        self.store.resources().trace(|| {
            crate::diagnostic::stamina_observation(
                draft.agent_id(),
                reserved.execution_id(),
                fixed.as_ref().ok()?,
                parsed.result.as_deref().ok(),
            )
        });
        let category = parsed.result.as_ref().err().copied().or_else(|| {
            fixed
                .as_ref()
                .ok()
                .filter(|view| view.state != ResidentAssessmentState::Assessed)
                .map(|_| ResultFailure::PurposeContract)
        });
        let diagnosed = match category {
            Some(failure) => {
                self.store
                    .resources()
                    .record_result_failure(&claim, failure)
                    .await
            }
            None => Ok(()),
        };
        let quarantine = if let Some(issue) = issue {
            self.store
                .resources()
                .quarantine_generation(reserved, issue)
                .await
        } else {
            Ok(())
        };
        quarantine?;
        settled?;
        let view = fixed?;
        #[cfg(feature = "experiment-dev")]
        self.settle_experiment(claim.execution_id(), false).await?;
        if !flight.is_current() || *cancel.borrow() || cancel.has_changed().is_err() {
            return Err(ResourceGatewayFailure::Invalidated);
        }
        diagnosed?;
        #[cfg(all(
            windows,
            any(feature = "app-shell", feature = "local-evaluation-cli", test)
        ))]
        if self.selected_budget.is_some() {
            crate::local_evaluation::selected::accounting::require_receipt(
                self.store,
                claim.execution_id(),
            )
            .await?;
        }
        parsed.result.map_err(ResourceGatewayFailure::Result)?;
        if view.state != ResidentAssessmentState::Assessed {
            return Err(ResourceGatewayFailure::Result(
                ResultFailure::PurposeContract,
            ));
        }
        if !known {
            return Err(Error::AccountingReviewRequired.into());
        }
        Ok(())
    }
}
#[cfg(all(test, windows))]
#[path = "../tests/support/resource_tls.rs"]
pub(crate) mod tls_fixture;
#[cfg(test)]
pub(crate) mod tests {
    use crate::{
        generation2::Generation2Store,
        network_observation::{
            AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork,
        },
        resource_binding::NativeResourceDraft,
        resource_ledger::{
            PreparedResourceRequest, StaminaPreparation, TokenPurpose, WorldConfiguration,
        },
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
        transport::TransportLimits,
    };
    use mederium_domain::{
        budget::ClockReading,
        resources::{
            usage::{BoundEvidence, ReservationBound},
            world::{Cycle, Policy},
        },
    };
    use std::{net::SocketAddr, time::Duration};
    struct NoNetwork;
    impl AddressResolver for NoNetwork {
        async fn resolve(&self, _: &str, _: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
            panic!("preflight must stop before DNS")
        }
    }
    impl NetworkSource for NoNetwork {
        async fn epoch(&self) -> Result<String, ObservationFailure> {
            panic!("preflight must stop before network")
        }
        async fn observe(
            &self,
            _: &[SocketAddr],
            _: Option<u32>,
        ) -> Result<ObservedNetwork, ObservationFailure> {
            panic!("preflight must stop before network")
        }
    }
    fn limits() -> TransportLimits {
        TransportLimits {
            connect: Duration::from_secs(1),
            body_idle: Duration::from_secs(1),
            total: Duration::from_secs(2),
            max_body: 16384,
        }
    }
    #[tokio::test]
    async fn all_product_generations_resolve_the_connection_timeout_before_transport() {
        let (store, _) = fixture().await;
        let mut connection = store.catalog().await.unwrap().connections.remove(0);
        let first = connection.id.clone();
        connection.id = uuid::Uuid::new_v4().to_string();
        connection.revision = 0;
        store.save_connection(connection.clone()).await.unwrap();
        sqlx::query("INSERT INTO resource_generation_timeouts VALUES(?, 120)")
            .bind(&first)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let now = || unreachable!("timeout resolution does not dispatch");
        let defaults = TransportLimits {
            total: Duration::from_secs(120),
            ..limits()
        };
        let gateway =
            super::ResourceGateway::new_product(&store, &NoNetwork, &NoNetwork, &now, defaults);
        for expected in [500, 180] {
            if expected == 180 {
                store
                    .resources()
                    .set_generation_timeout(&connection.id, 1, 500, 180)
                    .await
                    .unwrap();
            }
            for purpose in [
                TokenPurpose::Decision,
                TokenPurpose::Utterance,
                TokenPurpose::Summary,
                TokenPurpose::Stamina,
                TokenPurpose::MemoryTraits,
            ] {
                for (id, seconds) in [(&first, 120), (&connection.id, expected)] {
                    let (actual, recorded) = gateway.generation_limits(purpose, id).await.unwrap();
                    assert_eq!(actual.total, Duration::from_secs(seconds));
                    assert_eq!(recorded, Some(actual.total));
                    assert_eq!(actual.connect, defaults.connect);
                    assert_eq!(actual.body_idle, defaults.body_idle);
                }
            }
        }
        let (probe, diagnostic) = gateway
            .generation_limits(TokenPurpose::ConnectionTest, &first)
            .await
            .unwrap();
        assert_eq!(probe.total, defaults.total);
        assert_eq!(diagnostic, None);
    }

    pub(crate) async fn fixture() -> (Generation2Store, NativeResourceDraft) {
        let (store, signal) = crate::resource_binding::tests::fixture().await;
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let connection = store.catalog().await.unwrap().connections.remove(0);
        let route = RouteSnapshot::new(
            &connection.url,
            &["8.8.8.8:443".parse().unwrap()],
            "offline-network",
            None,
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), &connection.id, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac",
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        let agent = store.catalog().await.unwrap().agents.remove(0);
        let draft = store
            .prepare_stamina_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        (store, draft)
    }
    #[tokio::test]
    async fn closed_flight_or_cancelled_count_never_observes_network_or_creates_a_claim() {
        for cancelled in [false, true] {
            let (store, draft) = fixture().await;
            let mut clock = store.resources().clock_session().await.unwrap();
            let now = || {
                Ok(ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                })
            };
            let gateway =
                super::ResourceGateway::new(&store, &NoNetwork, &NoNetwork, &now, limits());
            let signal = std::sync::Arc::new(crate::dispatch_permit::PermitSignal::new());
            signal.activate();
            let flight = signal.permit();
            if !cancelled {
                signal.invalidate();
            }
            let (_keep, receive) = tokio::sync::watch::channel(cancelled);
            assert!(matches!(
                gateway.count(&draft, &flight, &mut clock, receive).await,
                Err(super::ResourceGatewayFailure::Invalidated)
            ));
            for query in [
                "SELECT count(*) FROM resource_metadata_counts",
                "SELECT count(*) FROM resource_metadata_claims",
                "SELECT count(*) FROM resource_executions",
            ] {
                let n: i64 = sqlx::query_scalar(query)
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
                assert_eq!(n, 0);
            }
            store.close().await;
        }
    }
    #[tokio::test]
    async fn unconfirmed_world_cannot_send_even_metadata_count() {
        let (store, draft) = fixture().await;
        let mut clock = store.resources().clock_session().await.unwrap();
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let gateway = super::ResourceGateway::new(&store, &NoNetwork, &NoNetwork, &now, limits());
        let (_cancel, receive) = tokio::sync::watch::channel(false);
        assert!(gateway
            .count(&draft, draft.signal(), &mut clock, receive)
            .await
            .is_err());
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_counts")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        store.close().await;
    }
    #[tokio::test]
    async fn a_completed_count_waits_without_another_http_or_generation_permission() {
        let (store, draft) = fixture().await;
        let world = store.catalog().await.unwrap().world.unwrap();
        store
            .resources()
            .configure(
                "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbd",
                &world.id,
                0,
                WorldConfiguration {
                    policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        let mut clock = store.resources().clock_session().await.unwrap();
        store
            .resources()
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                },
            )
            .await
            .unwrap();
        let count = store
            .resources()
            .prepare_metadata_count(
                "cccccccc-cccc-4ccc-8ccc-ccccccccccce",
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_metadata_count(&count, draft.identity(), &clock, 1000)
            .await
            .unwrap();
        store
            .resources()
            .record_metadata_headers(&claim, 200)
            .await
            .unwrap();
        store
            .resources()
            .complete_metadata_count(
                &claim,
                &crate::input_token_count::parse_input_count(
                    br#"{"object":"response.input_tokens","input_tokens":37}"#,
                )
                .unwrap(),
            )
            .await
            .unwrap();
        for elapsed in [50_000, 100_000, 150_000] {
            store
                .resources()
                .observe_clock(
                    &mut clock,
                    ClockReading {
                        utc_ms: 1000 + elapsed,
                        monotonic_ms: elapsed as u64,
                    },
                )
                .await
                .unwrap();
        }
        let now = || {
            Ok(ClockReading {
                utc_ms: 151_000,
                monotonic_ms: 150_000,
            })
        };
        let gateway = super::ResourceGateway::new(&store, &NoNetwork, &NoNetwork, &now, limits());
        let (_cancel, receive) = tokio::sync::watch::channel(false);
        let counted = gateway
            .count(&draft, draft.signal(), &mut clock, receive)
            .await
            .unwrap();
        assert_eq!(
            counted
                .reservation(draft.payload(), draft.token_contract())
                .unwrap()
                .total(),
            549
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (0, 0));
        // Completed counts do not revive an old admission generation.
        sqlx::query("UPDATE inference_mode SET revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let (_cancel, receive) = tokio::sync::watch::channel(false);
        assert!(gateway
            .count(&draft, draft.signal(), &mut clock, receive)
            .await
            .is_err());
        store.close().await;
    }
    #[tokio::test]
    async fn a_reservation_without_count_proof_cannot_dispatch_and_returns_pending_without_fake_usage(
    ) {
        let (store, draft) = fixture().await;
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap();
        let agent = &catalog.agents[0];
        store
            .resources()
            .configure(
                "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                &world.id,
                0,
                WorldConfiguration {
                    policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        let mut clock = store.resources().clock_session().await.unwrap();
        store
            .resources()
            .observe_clock(
                &mut clock,
                ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                },
            )
            .await
            .unwrap();
        let request = PreparedResourceRequest::from_native_snapshot(
            draft.generation_id(),
            Some(&agent.id),
            None,
            TokenPurpose::Stamina,
            ReservationBound::new(0, 40, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
            draft.identity().clone(),
        )
        .unwrap();
        let reserved = store
            .resources()
            .begin_stamina(
                StaminaPreparation::from_native_snapshot(&world.id, 1, 1, &agent.markdown, request)
                    .unwrap(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let gateway = super::ResourceGateway::new(&store, &NoNetwork, &NoNetwork, &now, limits());
        let (_cancel, receive) = tokio::sync::watch::channel(false);
        // A separate flight token stays valid while the owned draft is consumed.
        let flight_signal = std::sync::Arc::new(crate::dispatch_permit::PermitSignal::new());
        flight_signal.activate();
        let id = draft.generation_id().to_owned();
        assert!(matches!(
            gateway
                .execute_decision(
                    &draft,
                    &reserved,
                    &flight_signal.permit(),
                    &mut clock,
                    receive.clone()
                )
                .await,
            Err(super::ResourceGatewayFailure::Admission(
                mederium_domain::Error::InvalidInput
            ))
        ));
        assert_eq!(
            store
                .resources()
                .world(&world.id)
                .await
                .unwrap()
                .unwrap()
                .held,
            0
        );
        assert!(gateway
            .execute_stamina(
                draft,
                &reserved,
                &flight_signal.permit(),
                &mut clock,
                receive
            )
            .await
            .is_err());
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (0, 0));
        assert!(
            !store
                .resources()
                .execution(&id)
                .await
                .unwrap()
                .unwrap()
                .has_dispatch_claim
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM resource_usage_versions WHERE execution_id=?"
            )
            .bind(&id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            0
        );
        assert_eq!(
            store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .state,
            crate::resource_ledger::ResidentAssessmentState::Pending
        );
        store.close().await;
    }
    #[tokio::test]
    async fn dispatch_order_covers_first_transport_poll_but_not_waiting_for_headers() {
        let order = tokio::sync::Mutex::new(());
        let guard = order.lock().await;
        let mut polls = 0;
        let wire = std::future::poll_fn(|cx| {
            polls += 1;
            if polls == 1 {
                assert!(order.try_lock().is_err());
                cx.waker().wake_by_ref();
                std::task::Poll::Pending
            } else {
                assert!(order.try_lock().is_ok());
                std::task::Poll::Ready(())
            }
        });
        super::ordered_transport_start(guard, wire).await;
        assert_eq!(polls, 2);
    }

    #[cfg(windows)]
    pub(crate) static LOCAL_TLS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    #[cfg(windows)]
    pub(crate) mod loopback {
        use super::*;

        pub(crate) struct Loopback;
        impl AddressResolver for Loopback {
            async fn resolve(
                &self,
                host: &str,
                port: u16,
            ) -> Result<Vec<SocketAddr>, ObservationFailure> {
                assert_eq!((host, port), ("api.openai.com", 443));
                Ok(vec!["127.0.0.1:443".parse().unwrap()])
            }
        }
        impl NetworkSource for Loopback {
            async fn epoch(&self) -> Result<String, ObservationFailure> {
                Ok("fixture".into())
            }
            async fn observe(
                &self,
                _: &[SocketAddr],
                _: Option<u32>,
            ) -> Result<ObservedNetwork, ObservationFailure> {
                Ok(ObservedNetwork {
                    identity: "fixture".into(),
                    epoch: "fixture".into(),
                    interface: Some(1),
                    prefixes: vec![],
                })
            }
        }
    }
    #[cfg(all(windows, not(feature = "experiment-dev")))]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM"]
    async fn local_resource_tls_memory_traits_records_rejection_and_applied_timeout() {
        use super::ResourceGatewayFailure;
        use crate::{
            dispatch_permit::PermitSignal,
            memory_trait_contract::{AssessmentFailure, AxisName, FailureCode},
            resource_binding::MemoryTraitConsent,
            response_contract::ResultFailure,
            transport::tls_contract::Certificates,
        };
        use loopback::Loopback;
        use std::sync::Arc;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        let mut server =
            super::tls_fixture::FixedServer::memory_traits_invalid(&certificates.directory);
        let (store, signal) = crate::resource_binding::tests::fixture().await;
        let catalog = store.catalog().await.unwrap();
        let connection = &catalog.connections[0];
        let world = catalog.world.unwrap();
        let agent = &catalog.agents[0];
        let ledger = store.resources();
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&ledger.pool)
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            &connection.url,
            &["127.0.0.1:443".parse().unwrap()],
            "fixture",
            Some(1),
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), &connection.id, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        ledger
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world.id,
                0,
                WorldConfiguration {
                    policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        crate::resource_binding::tests::set_test_short_capacity(&store, &agent.id, 10_000).await;
        sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,status) VALUES('prior-job',?,0,1,1,'{}','fixture','Committed')")
            .bind(&agent.id).execute(&ledger.pool).await.unwrap();
        sqlx::query("INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash) VALUES('prior-summary','prior-job',0,'PreviousSummary',1,'preserved fixture summary','fixture')")
            .execute(&ledger.pool).await.unwrap();
        sqlx::query("INSERT INTO memory_heads VALUES(?,1,'prior-summary',1)")
            .bind(&agent.id)
            .execute(&ledger.pool)
            .await
            .unwrap();
        let before = store.player_snapshot().await.unwrap().residents.remove(0);
        let consent = MemoryTraitConsent {
            assessment_revision: before.memory_assessment_revision.unwrap(),
            prior_unknown_execution_id: None,
        };
        let draft = store
            .prepare_memory_trait_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        let flight = Arc::new(PermitSignal::new());
        flight.activate();
        let (_cancel, receive) = tokio::sync::watch::channel(false);
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let mut gateway =
            super::ResourceGateway::new_product(&store, &Loopback, &Loopback, &now, limits());
        gateway.test_root = Some(certificates.root());
        let mut clock = ledger.clock_session().await.unwrap();
        let utc = gateway.refresh(&mut clock).await.unwrap();
        let reserved = draft
            .reserve_memory_traits(&store, &clock, utc, &consent)
            .await
            .unwrap();
        assert!(matches!(
            gateway
                .execute_memory_traits(&draft, &reserved, &flight.permit(), &mut clock, receive)
                .await,
            Err(ResourceGatewayFailure::Result(
                ResultFailure::MemoryTraitContract(AssessmentFailure {
                    code: FailureCode::InvalidBasis,
                    axis: Some(AxisName::LongTerm)
                })
            ))
        ));
        let id = reserved.execution_id();
        let diagnostic: (String, String, Option<String>, i64, Option<i64>) = sqlx::query_as(
            "SELECT f.failure,d.code,d.axis,t.timeout_ms,t.elapsed_ms
             FROM resource_memory_trait_failures d JOIN resource_result_failures f USING(execution_id)
             JOIN resource_generation_timings t USING(execution_id) WHERE d.execution_id=?"
        ).bind(id).fetch_one(&ledger.pool).await.unwrap();
        assert_eq!(
            (
                &*diagnostic.0,
                &*diagnostic.1,
                diagnostic.2.as_deref(),
                diagnostic.3
            ),
            ("PurposeContract", "InvalidBasis", Some("LongTerm"), 500_000)
        );
        assert!(diagnostic.4.is_some());
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM pragma_table_info('resource_memory_trait_failures') ORDER BY cid",
        )
        .fetch_all(&ledger.pool)
        .await
        .unwrap();
        assert_eq!(columns, ["execution_id", "code", "axis"]);
        let usage = ledger.usage_history(id).await.unwrap();
        assert_eq!(usage[0].total, Some(40));
        assert_eq!(ledger.settle_world(id).await.unwrap().target, 40);
        let account_versions: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM resource_account_versions WHERE execution_id=? AND account='World'"
        ).bind(id).fetch_one(&ledger.pool).await.unwrap();
        assert_eq!(account_versions, 1);
        let after = store
            .player_snapshot()
            .await
            .unwrap()
            .residents
            .remove(0)
            .memory_traits
            .unwrap();
        assert_eq!((after.short_capacity, after.long_capacity), (10_000, 6000));
        assert!(
            sqlx::query("UPDATE resource_memory_trait_failures SET code='InvalidLevel'")
                .execute(&ledger.pool)
                .await
                .is_err()
        );
        let memory: (i64, i64, String) = sqlx::query_as(
            "SELECT h.revision,h.compacted_through,s.text FROM memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id WHERE h.agent_id=?"
        ).bind(&agent.id).fetch_one(&ledger.pool).await.unwrap();
        assert_eq!(memory, (1, 1, "preserved fixture summary".into()));
        server.finish();
    }

    #[cfg(all(windows, not(feature = "experiment-dev")))]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_count_reserve_stamina_preserves_known_and_unknown_costs() {
        stamina_tls_contract(false).await;
    }
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Fixed localhost TLS and an owned dummy-only G2 OS credential; no external API"]
    async fn local_resource_tls_generation2_bearer_reads_os_vault_and_cleans_owned_key() {
        stamina_tls_contract(true).await;
    }
    #[cfg(windows)]
    async fn stamina_tls_contract(bearer: bool) {
        struct OwnedKey(Option<String>);
        impl Drop for OwnedKey {
            fn drop(&mut self) {
                if let Some(id) = &self.0 {
                    let _ = crate::credentials::Generation2CredentialVault.delete(id, 1);
                }
            }
        }

        use crate::{
            dispatch_permit::PermitSignal, resource_model::TokenModelSetting,
            transport::tls_contract::Certificates,
        };
        use loopback::Loopback;
        use std::sync::Arc;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        let guarded = cfg!(feature = "experiment-dev") && bearer;
        for fail_quarantine in [false, true].into_iter().filter(|value| !guarded || !value) {
            #[cfg(feature = "experiment-dev")]
            let mut server =
                super::tls_fixture::FixedServer::experiment_bearer(&certificates.directory);
            #[cfg(not(feature = "experiment-dev"))]
            let mut server = if bearer && !fail_quarantine {
                super::tls_fixture::FixedServer::bearer(&certificates.directory)
            } else {
                super::tls_fixture::FixedServer::start(&certificates.directory)
            };
            for case in 0..if guarded { 1 } else { 3 } {
                let unknown = case == 1;
                let overrun = case == 2;
                let (store, signal) = crate::resource_binding::tests::fixture().await;
                let mut catalog = store.catalog().await.unwrap();
                let mut profile = catalog.profiles.remove(0);
                let mut owned = OwnedKey(None);
                if bearer && !fail_quarantine && case == 0 {
                    let id = uuid::Uuid::new_v4().to_string();
                    let mut connection = catalog.connections[0].clone();
                    connection.id = id.clone();
                    connection.auth_mode = "bearer".into();
                    connection.revision = 0;
                    store.save_connection(connection.clone()).await.unwrap();
                    connection.revision = 1;
                    catalog.connections[0] = connection;
                    profile.connection_id = id.clone();
                    profile.id = uuid::Uuid::new_v4().to_string();
                    profile.revision = 0;
                    catalog.agents[0].model_profile_id = Some(profile.id.clone());
                    owned.0 = Some(id.clone());
                    store
                        .store_credential(
                            &crate::credential_commands::CredentialMutation {
                                command_id: uuid::Uuid::new_v4().to_string(),
                                connection_id: id,
                                connection_revision: 1,
                                credential_revision: 0,
                            },
                            zeroize::Zeroizing::new("DUMMY-G2-BEARER-FIXTURE".into()),
                        )
                        .await
                        .unwrap();
                }
                profile.max_output = 16;
                store.save_profile(profile.clone()).await.unwrap();
                if owned.0.is_some() {
                    store.save_agent(catalog.agents[0].clone()).await.unwrap();
                }

                store
                    .save_token_model(
                        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaad",
                        TokenModelSetting {
                            profile_id: profile.id.clone(),
                            profile_revision: if owned.0.is_some() { 1 } else { 2 },
                            connection_revision: 1,
                            revision: if owned.0.is_some() { 0 } else { 1 },
                            model_name: "Frozen model".into(),
                            adapter: "OpenAIResponses".into(),
                            input_method: "OpenAIExactInputTokens".into(),
                            total_output_confirmed: true,
                            evidence_source: "fixed localhost TLS fixture".into(),
                            reasoning: Default::default(),
                        },
                    )
                    .await
                    .unwrap();
                let world = catalog.world.unwrap();
                let agent = catalog.agents.remove(0);
                let connection = catalog.connections.remove(0);
                store
                    .resources()
                    .configure(
                        "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                        &world.id,
                        0,
                        WorldConfiguration {
                            policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                            cycle: Cycle::Manual,
                            timezone: "UTC".into(),
                            alert_enabled: true,
                            alert_threshold: 20,
                        },
                        1000,
                    )
                    .await
                    .unwrap();
                sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
                    .execute(&store.resources().pool)
                    .await
                    .unwrap();
                let route = RouteSnapshot::new(
                    &connection.url,
                    &["127.0.0.1:443".parse().unwrap()],
                    "fixture",
                    Some(1),
                )
                .unwrap();
                let service = RouteConsentService::new();
                let review = service
                    .review(store.native_catalog(), &connection.id, 1, &route, 0)
                    .await
                    .unwrap();
                service
                    .approve_generation2(
                        &store,
                        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac",
                        &review.review_id,
                        PlaintextConsent::Denied,
                        &route,
                        1,
                    )
                    .await
                    .unwrap();
                let draft = store
                    .prepare_stamina_draft(&agent.id, signal.permit())
                    .await
                    .unwrap();
                let id = draft.generation_id().to_owned();
                let now = || {
                    Ok(ClockReading {
                        utc_ms: 1000,
                        monotonic_ms: 0,
                    })
                };
                let mut gateway =
                    super::ResourceGateway::new(&store, &Loopback, &Loopback, &now, limits());
                gateway.test_root = Some(certificates.root());
                #[cfg(feature = "experiment-dev")]
                let experiment_ledger = {
                    use crate::experiment::{
                        admission::{
                            Allocation, Amount, DispatchBudget, Lease, Ledger, Pricing,
                            ResourceCondition, TransportClass,
                        },
                        admission_contract::fixture as approval_fixture,
                    };
                    use uuid::Uuid;
                    let (mut grant, _) = approval_fixture();
                    let identity = draft.identity().facts();
                    let lease = Uuid::new_v4();
                    grant.transport = TransportClass::Https;
                    grant.resource = ResourceCondition::Unrestricted { lease: Some(lease) };
                    grant.route = route.base_url().to_owned();
                    grant.model = identity.model_id.clone();
                    grant.connection_id = Uuid::parse_str(&identity.connection_id).unwrap();
                    grant.profile_id = Uuid::parse_str(&identity.profile_id).unwrap();
                    grant.connection_revision = identity.connection_revision;
                    grant.profile_revision = identity.profile_revision;
                    grant.route_revision = identity.route_revision;
                    grant.contract_revision = identity.contract_revision;
                    grant.credential_revision = identity.credential_revision;
                    grant.purposes = vec!["Count:Stamina".into(), "Stamina".into()];
                    grant.data = vec!["system".into(), "soul".into()];
                    grant.expires_ms = 4_102_444_800_000;
                    grant.max_wire_bytes = 16_384;
                    grant.max_output_tokens = 16;
                    grant.ceiling = Amount {
                        cost: 140,
                        tokens: 116,
                        requests: 1,
                    };
                    grant.experiment_limit = Amount {
                        cost: 300,
                        tokens: 300,
                        requests: 2,
                    };
                    grant.trial_limit = grant.experiment_limit;
                    grant.pricing = Some(Pricing {
                        id: Uuid::new_v4(),
                        version: 1,
                        currency: "USD".into(),
                        minor_unit_exponent: 6,
                        input_per_million: 1_000_000,
                        output_per_million: 2_000_000,
                        count_fee: 4,
                        generation_fee: 2,
                        max_input_tokens: 100,
                        max_request_cost: 140,
                        includes_reasoning_in_output: true,
                        evidence_sha256: "a".repeat(64),
                        exact_settlement: true,
                    });
                    let path = certificates
                        .directory
                        .join("experiment-stamina-budget.sqlite");
                    let evidence = crate::experiment::admission::evidence::synthetic(&mut grant);
                    let ledger = Ledger::create(&path, &grant).await.unwrap();
                    ledger.register_pricing_evidence(&evidence).await.unwrap();
                    ledger
                        .fixture_allocation(
                            &grant,
                            &Lease {
                                id: lease,
                                experiment: grant.experiment,
                                trial: grant.trial,
                                keys: vec!["loopback:443".into()],
                                allocation: Allocation::UnrestrictedAuthorized,
                                allocation_proof_sha256: "b".repeat(64),
                                valid_until_ms: grant.expires_ms,
                                observation: None,
                            },
                        )
                        .await
                        .unwrap();
                    gateway.experiment_budget =
                        Some(DispatchBudget::new(ledger.clone(), grant.clone()));
                    (ledger, grant.trial, path)
                };
                let flight = Arc::new(PermitSignal::new());
                flight.activate();
                let mut clock = store.resources().clock_session().await.unwrap();
                let (_cancel, receive) = tokio::sync::watch::channel(false);
                let counted = gateway
                    .count(&draft, &flight.permit(), &mut clock, receive.clone())
                    .await
                    .unwrap();
                let reserved = store
                    .resources()
                    .begin_stamina(draft.stamina_preparation(counted, 1).unwrap(), &clock, 1000)
                    .await
                    .unwrap();
                assert_eq!(
                    store
                        .resources()
                        .world(&world.id)
                        .await
                        .unwrap()
                        .unwrap()
                        .held,
                    0
                );
                if fail_quarantine && unknown {
                    sqlx::raw_sql("CREATE TRIGGER reject_quarantine BEFORE INSERT ON resource_connection_issues BEGIN SELECT RAISE(ABORT,'InjectedQuarantineFailure'); END;") .execute(&store.resources().pool).await.unwrap();
                }
                let result = gateway
                    .execute_stamina(draft, &reserved, &flight.permit(), &mut clock, receive)
                    .await;
                if unknown {
                    assert_eq!(
                        result,
                        Err(super::ResourceGatewayFailure::Admission(
                            mederium_domain::Error::AccountingReviewRequired
                        ))
                    );
                } else {
                    result.unwrap();
                }
                #[cfg(feature = "experiment-dev")]
                {
                    let (ledger, trial, path) = experiment_ledger;
                    let totals = ledger.totals(&trial).await.unwrap();
                    assert_eq!(
                        (
                            totals.spent.requests,
                            totals.spent.tokens,
                            totals.confirmed_cost,
                            totals.conservative_cost,
                            totals.held.cost
                        ),
                        (2, 77, 49, 0, 0)
                    );
                    ledger.close().await;
                    std::fs::remove_file(path).unwrap();
                }
                let balance = store.resources().world(&world.id).await.unwrap().unwrap();
                assert_eq!(
                    (balance.consumed, balance.held),
                    if unknown {
                        (0, 0)
                    } else if overrun {
                        (1200, 0)
                    } else {
                        (40, 0)
                    }
                );
                let resident = store
                    .resources()
                    .resource_resident(&agent.id)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    resident.state,
                    crate::resource_ledger::ResidentAssessmentState::Assessed
                );
                assert_eq!(resident.energy.unwrap().raw(), 100000);
                assert_eq!(
                    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                        .fetch_one(&store.resources().pool)
                        .await
                        .unwrap(),
                    1
                );
                assert_eq!(
                    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
                        .fetch_one(&store.resources().pool)
                        .await
                        .unwrap(),
                    1
                );
                let totals: Vec<Option<i64>> = sqlx::query_scalar(
                    "SELECT total FROM resource_usage_versions WHERE execution_id=?",
                )
                .bind(&id)
                .fetch_all(&store.resources().pool)
                .await
                .unwrap();
                assert_eq!(
                    totals,
                    vec![if unknown {
                        None
                    } else if overrun {
                        Some(1200)
                    } else {
                        Some(40)
                    }]
                );
                if fail_quarantine && unknown {
                    let mut tx = store.resources().pool.begin().await.unwrap();
                    assert!(crate::resource_ledger::ResourceLedger::connection_ready_in(
                        &mut tx,
                        &connection.id
                    )
                    .await
                    .is_ok());
                    tx.commit().await.unwrap();
                    sqlx::raw_sql("DROP TRIGGER reject_quarantine")
                        .execute(&store.resources().pool)
                        .await
                        .unwrap();
                    store
                        .prepare_resource_probe(
                            &profile.id,
                            1000,
                            signal.permit(),
                            &clock,
                            now().unwrap(),
                        )
                        .await
                        .unwrap();
                }
                let hold = store
                    .resources()
                    .resource_connection_hold(&connection.id)
                    .await
                    .unwrap();
                assert!(!hold.is_some_and(|hold| hold.active));
                if let Some(id) = &owned.0 {
                    store
                        .remove_credential(&crate::credential_commands::CredentialMutation {
                            command_id: uuid::Uuid::new_v4().to_string(),
                            connection_id: id.clone(),
                            connection_revision: 1,
                            credential_revision: 1,
                        })
                        .await
                        .unwrap();
                    assert!(crate::credentials::Generation2CredentialVault
                        .read_for_dispatch(id, 1)
                        .is_err());
                    let encoded =
                        serde_json::to_string(&store.player_snapshot().await.unwrap()).unwrap();
                    assert!(!encoded.contains("DUMMY-G2-BEARER-FIXTURE"));
                }

                store.close().await;
            }
            server.finish();
        }
    }
    #[cfg(all(windows, not(feature = "experiment-dev")))]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_normal_and_memory_results_preserve_costs_and_publication_boundaries(
    ) {
        use crate::{
            catalog::PlaceDto, dispatch_permit::PermitSignal, resource_model::TokenModelSetting,
            transport::tls_contract::Certificates,
        };
        use loopback::Loopback;
        use std::sync::Arc;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        for (invalid, memory, unknown, pressure) in [
            (false, false, false, false),
            (true, false, false, false),
            (false, true, false, false),
            (false, true, true, false),
            (false, false, false, true),
        ] {
            let mut server = if memory {
                super::tls_fixture::FixedServer::memory(&certificates.directory, unknown)
            } else if pressure {
                super::tls_fixture::FixedServer::normal_oversized(&certificates.directory)
            } else {
                super::tls_fixture::FixedServer::normal(&certificates.directory, invalid)
            };
            let history = certificates.directory.join("decision-history");
            let (store, signal) = if invalid {
                crate::resource_binding::tests::fixture_on(
                    Generation2Store::open(&history).await.unwrap(),
                )
                .await
            } else {
                crate::resource_binding::tests::fixture().await
            };
            #[cfg(feature = "diagnostic-dev")]
            let diagnostic = invalid.then(|| {
                let run =
                    crate::diagnostic::DiagnosticRun::start(&history, uuid::Uuid::new_v4(), true)
                        .unwrap();
                store.resources().attach_diagnostics(run.link());
                run
            });
            let mut catalog = store.catalog().await.unwrap();
            let mut profile = catalog.profiles.remove(0);
            profile.max_output = 16;
            store.save_profile(profile.clone()).await.unwrap();
            store
                .save_token_model(
                    "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaad",
                    TokenModelSetting {
                        profile_id: profile.id.clone(),
                        profile_revision: 2,
                        connection_revision: 1,
                        revision: 1,
                        model_name: "Frozen model".into(),
                        adapter: "OpenAIResponses".into(),
                        input_method: "OpenAIExactInputTokens".into(),
                        total_output_confirmed: true,
                        evidence_source: "fixed localhost TLS fixture".into(),
                        reasoning: Default::default(),
                    },
                )
                .await
                .unwrap();
            let world = catalog.world.unwrap();
            let agent = catalog.agents.remove(0);
            let connection = catalog.connections.remove(0);
            store
                .resources()
                .set_generation_timeout(&connection.id, connection.revision, 500, 180)
                .await
                .unwrap();
            store
                .resources()
                .configure(
                    "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                    &world.id,
                    0,
                    WorldConfiguration {
                        policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                        cycle: Cycle::Manual,
                        timezone: "UTC".into(),
                        alert_enabled: true,
                        alert_threshold: 20,
                    },
                    1000,
                )
                .await
                .unwrap();
            sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let route = RouteSnapshot::new(
                &connection.url,
                &["127.0.0.1:443".parse().unwrap()],
                "fixture",
                Some(1),
            )
            .unwrap();
            let service = RouteConsentService::new();
            let review = service
                .review(store.native_catalog(), &connection.id, 1, &route, 0)
                .await
                .unwrap();
            service
                .approve_generation2(
                    &store,
                    "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac",
                    &review.review_id,
                    PlaintextConsent::Denied,
                    &route,
                    1,
                )
                .await
                .unwrap();

            store
                .save_place(PlaceDto {
                    id: "22222222-2222-4222-8222-222222222222".into(),
                    world_id: world.id.clone(),
                    name: "place".into(),
                    markdown: if pressure {
                        "庭".repeat(6500)
                    } else {
                        "public place".into()
                    },
                    revision: 0,
                })
                .await
                .unwrap();
            let now = || {
                Ok(ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                })
            };
            let mut gateway =
                super::ResourceGateway::new(&store, &Loopback, &Loopback, &now, limits());
            gateway.test_root = Some(certificates.root());
            let flight = Arc::new(PermitSignal::new());
            flight.activate();
            let mut clock = store.resources().clock_session().await.unwrap();
            let (_cancel, receive) = tokio::sync::watch::channel(false);

            let draft = store
                .prepare_stamina_draft(&agent.id, signal.permit())
                .await
                .unwrap();
            let counted = gateway
                .count(&draft, &flight.permit(), &mut clock, receive.clone())
                .await
                .unwrap();
            let reserved = store
                .resources()
                .begin_stamina(draft.stamina_preparation(counted, 1).unwrap(), &clock, 1000)
                .await
                .unwrap();
            gateway
                .execute_stamina(
                    draft,
                    &reserved,
                    &flight.permit(),
                    &mut clock,
                    receive.clone(),
                )
                .await
                .unwrap();
            // The normal/Memory scenario explicitly starts with this assessed
            // resident present. Registration itself leaves invitation separate.
            sqlx::query("UPDATE memberships SET present=1 WHERE agent_id=?")
                .bind(&agent.id)
                .execute(&store.resources().pool)
                .await
                .unwrap();
            // This fixture enrolled the resident through stamina only.
            crate::resource_binding::tests::set_test_short_capacity(
                &store,
                &agent.id,
                if memory { 1 } else { 12_000 },
            )
            .await;
            if memory {
                let current_world = store.catalog().await.unwrap().world.unwrap();
                store.save_world(current_world).await.unwrap();
                sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
                    .execute(&store.resources().pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('past',1,'{}','[]','silent')").execute(&store.resources().pool).await.unwrap();
                sqlx::query("INSERT INTO experienced_turns VALUES(?,'past')")
                    .bind(&agent.id)
                    .execute(&store.resources().pool)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES('past-event','past',?,'Self','SpeakingIntentDeclared',?)").bind(&agent.id).bind(serde_json::json!({"wantsToSpeak":false,"reason":"私は庭で静かに過ごした"}).to_string()).execute(&store.resources().pool).await.unwrap();
                sqlx::query("INSERT INTO agent_experiences VALUES(?,'past-event')")
                    .bind(&agent.id)
                    .execute(&store.resources().pool)
                    .await
                    .unwrap();
                let job = store
                    .begin_legacy_memory_job_fixture(
                        &uuid::Uuid::new_v4().to_string(),
                        &agent.id,
                        false,
                    )
                    .await
                    .unwrap()
                    .unwrap();
                let frontier = store
                    .native_catalog()
                    .memory_frontier(&job.id)
                    .await
                    .unwrap();
                let step = store
                    .native_catalog()
                    .plan_frontier_step(
                        &uuid::Uuid::new_v4().to_string(),
                        &job.id,
                        job.generation,
                        frontier.revision,
                        0,
                        frontier.nodes.len(),
                        16,
                    )
                    .await
                    .unwrap();
                let execution = uuid::Uuid::new_v4().to_string();
                store
                    .native_catalog()
                    .start_memory_attempt(
                        &uuid::Uuid::new_v4().to_string(),
                        &step.id,
                        0,
                        &execution,
                        None,
                    )
                    .await
                    .unwrap();
                let draft = store
                    .prepare_resource_summary_draft(&job.id, &execution, signal.permit())
                    .await
                    .unwrap();
                let counted = gateway
                    .count(&draft, &flight.permit(), &mut clock, receive.clone())
                    .await
                    .unwrap();
                let wave = store
                    .reserve_resource_memory_wave(vec![(draft, counted)], &clock, 1000)
                    .await
                    .unwrap();
                let attempt = &wave.attempts[0];
                let result = gateway
                    .execute_summary(
                        &attempt.draft,
                        &attempt.reservation,
                        &flight.permit(),
                        &mut clock,
                        receive.clone(),
                    )
                    .await;
                if unknown {
                    assert_eq!(
                        result,
                        Err(super::ResourceGatewayFailure::Admission(
                            mederium_domain::Error::AccountingReviewRequired
                        ))
                    );
                } else {
                    assert_eq!(result.unwrap(), "私は庭で静かに過ごした。");
                }
                let candidate = store
                    .native_catalog()
                    .resume_memory_candidate(&step.id)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(candidate.text, "私は庭で静かに過ごした。");
                let before = crate::memory::resource::fixture_measurement(&job, &step.input, 100);
                let after = crate::memory::resource::fixture_measurement(&job, &candidate.text, 3);
                let accepted = store
                    .native_catalog()
                    .accept_memory_result(&candidate.attempt, &candidate.text, before, after)
                    .await;
                if unknown {
                    assert!(accepted.is_err());
                } else {
                    accepted.unwrap();
                    store
                        .native_catalog()
                        .commit_memory_head(&job.id, job.generation, &step.id)
                        .await
                        .unwrap();
                }
                assert_eq!(
                    store
                        .native_catalog()
                        .memory_head(&agent.id)
                        .await
                        .unwrap()
                        .revision,
                    if unknown { 0 } else { 1 }
                );
                let balance = store.resources().world(&world.id).await.unwrap().unwrap();
                assert_eq!(
                    (balance.consumed, balance.held),
                    if unknown { (40, 0) } else { (80, 0) }
                );
                let energy = store
                    .resources()
                    .resource_resident(&agent.id)
                    .await
                    .unwrap()
                    .unwrap()
                    .energy
                    .unwrap();
                assert_eq!((energy.raw(), energy.held()), (100000, 0));
                for query in [
                    "SELECT count(*) FROM resource_metadata_claims",
                    "SELECT count(*) FROM resource_dispatch_claims",
                ] {
                    assert_eq!(
                        sqlx::query_scalar::<_, i64>(query)
                            .fetch_one(&store.resources().pool)
                            .await
                            .unwrap(),
                        2
                    );
                }
                assert!(!store
                    .resources()
                    .resource_connection_hold(&connection.id)
                    .await
                    .unwrap()
                    .is_some_and(|h| h.active));
                server.finish();
                store.close().await;
                continue;
            }
            drop(gateway);
            let store = Arc::new(store);
            struct FixedTime;
            impl mederium_engine::Clock for FixedTime {
                fn monotonic_millis(&self) -> u64 {
                    0
                }
                fn accounting_utc_seconds(&self) -> Result<i64, mederium_domain::Error> {
                    Ok(1)
                }
            }
            struct Draws(Arc<std::sync::atomic::AtomicUsize>);
            impl mederium_engine::RandomSource for Draws {
                fn next_u64(&mut self) -> Result<u64, mederium_domain::Error> {
                    self.0.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
                    Ok(u64::MAX)
                }
            }
            type TimeFn = fn() -> Result<ClockReading, mederium_domain::Error>;
            struct FixedCycle<'a> {
                store: &'a Arc<Generation2Store>,
                gateway: &'a super::ResourceGateway<'a, Loopback, Loopback, TimeFn>,
            }
            impl crate::resource_driver::ResourceCycleBackend for FixedCycle<'_> {
                async fn execute(
                    &self,
                    clock: &mut crate::resource_ledger::ResourceClockSession,
                    random: &mut (dyn mederium_engine::RandomSource + Send),
                    admission: crate::dispatch_permit::SignalPermit,
                    flight: crate::resource_driver::ResourceFlight,
                    cancel: tokio::sync::watch::Receiver<bool>,
                ) -> Result<crate::resource_turn_runner::ResourceTurnOutcome, mederium_domain::Error>
                {
                    crate::resource_driver::run_cycle_with_gateway(
                        self.store,
                        self.gateway,
                        admission,
                        &flight,
                        clock,
                        random,
                        cancel,
                        crate::resource_turn_runner::TurnRetryPolicy::LimitedDecisionCorrections,
                    )
                    .await
                }
            }
            let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let driver = crate::resource_driver::ResourceDriver::new(
                store.clone(),
                FixedTime,
                Draws(calls.clone()),
            )
            .await
            .unwrap();
            driver.start_fixture(flight.permit()).await.unwrap();
            let time: TimeFn = || {
                Ok(ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                })
            };
            let mut gateway =
                super::ResourceGateway::new(&store, &Loopback, &Loopback, &time, limits());
            gateway.test_root = Some(certificates.root());
            let backend = FixedCycle {
                store: &store,
                gateway: &gateway,
            };
            let outcome = driver.tick(&backend).await;
            if pressure {
                assert!(
                    matches!(
                        outcome,
                        Err(mederium_domain::Error::MemoryBackgroundExceedsContext)
                    ),
                    "{outcome:?}"
                );
                assert_eq!(driver.status().await.lifecycle, "Paused");
                assert_eq!(calls.load(std::sync::atomic::Ordering::Acquire), 0);
                assert_eq!(
                    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM simulation_turns")
                        .fetch_one(&store.resources().pool)
                        .await
                        .unwrap(),
                    0
                );
                let balance = store.resources().world(&world.id).await.unwrap().unwrap();
                assert_eq!((balance.consumed, balance.held), (40, 0));
                assert_eq!(
                    store
                        .resources()
                        .resource_resident(&agent.id)
                        .await
                        .unwrap()
                        .unwrap()
                        .energy
                        .unwrap()
                        .raw(),
                    100000
                );
                assert_eq!(
                    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
                        .fetch_one(&store.resources().pool)
                        .await
                        .unwrap(),
                    1
                );
                assert_eq!(
                    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                        .fetch_one(&store.resources().pool)
                        .await
                        .unwrap(),
                    1
                );
                server.finish();
                drop(driver);
                drop(gateway);
                Arc::try_unwrap(store).ok().unwrap().close().await;
                continue;
            }
            let crate::resource_turn_runner::ResourceTurnOutcome::Completed { receipt, failure } =
                outcome.unwrap().unwrap()
            else {
                panic!("expected completed turn")
            };
            assert_eq!(failure.is_some(), invalid, "{failure:?}");
            let timings: Vec<(String, i64, Option<i64>)> = sqlx::query_as(
                "SELECT e.purpose,t.timeout_ms,t.elapsed_ms FROM resource_generation_timings t JOIN resource_executions e ON e.id=t.execution_id ORDER BY e.rowid",
            ).fetch_all(&store.resources().pool).await.unwrap();
            assert_eq!(timings.len(), if invalid { 2 } else { 3 });
            assert_eq!(timings[0].0, "Stamina");
            assert!(timings.iter().all(|(purpose, timeout, elapsed)| matches!(
                purpose.as_str(),
                "Stamina" | "Decision" | "Utterance"
            ) && *timeout == 180_000
                && elapsed.is_some()));
            if invalid {
                let category: String = sqlx::query_scalar("SELECT f.failure FROM resource_result_failures f JOIN resource_executions e ON e.id=f.execution_id WHERE e.purpose='Decision'")
                    .fetch_one(&store.resources().pool).await.unwrap();
                assert_eq!(category, "PurposeContract");
                let detail: (String, Option<String>) =
                    sqlx::query_as("SELECT code,field FROM resource_decision_failures")
                        .fetch_one(&store.resources().pool)
                        .await
                        .unwrap();
                assert_eq!(
                    detail,
                    ("MissingRequiredField".into(), Some("activityKind".into()))
                );
                let query = crate::resource_ledger::usage_report::UsageQuery {
                    world_id: world.id.clone(),
                    from_ms: "0".into(),
                    to_ms: "10000000".into(),
                    connection_id: None,
                    model_id: None,
                    page: 0,
                    page_size: 20,
                };
                let report = store.resources().usage_report(&query).await.unwrap();
                let row = report
                    .rows
                    .iter()
                    .find(|row| row.decision_failure.is_some())
                    .unwrap();
                assert_eq!(
                    row.decision_turn_id.as_deref(),
                    Some(receipt.turn_id.as_str())
                );
                let dto = serde_json::to_value(row).unwrap();
                assert_eq!(
                    dto["decisionFailure"],
                    serde_json::json!({
                        "code":"MissingRequiredField","field":"activityKind"
                    })
                );
                assert!(!dto.to_string().contains("ひと休み"));
                let csv = store.resources().usage_csv(&query).await.unwrap();
                assert!(!String::from_utf8(csv).unwrap().contains("ひと休み"));
            }
            assert_eq!(
                calls.load(std::sync::atomic::Ordering::Acquire),
                usize::from(!invalid)
            );
            assert_eq!(
                driver.status().await.lifecycle,
                if invalid { "Paused" } else { "Running" }
            );
            drop(driver);
            drop(gateway);
            assert_eq!(receipt.outcome, if invalid { "failed" } else { "spoken" });
            let balance = store.resources().world(&world.id).await.unwrap().unwrap();
            assert_eq!(
                (balance.consumed, balance.held),
                (if invalid { 80 } else { 120 }, 0)
            );
            let energy = store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap();
            let cost = if invalid {
                0
            } else {
                mederium_domain::resources::energy::estimated_speech_tokens("架空の庭です。")
                    * i64::from(
                        mederium_domain::resources::energy::DEFAULT_BALANCE.units_per_speech_token,
                    )
            };
            assert_eq!(energy.raw(), 100000 - cost);
            let recoveries: i64 = sqlx::query_scalar("SELECT count(*) FROM turn_recovery_receipts")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
            assert_eq!(recoveries, if invalid { 0 } else { 1 });
            let activity:Option<(String,String)>=sqlx::query_as("SELECT c.text,k.kind FROM current_activities c JOIN current_activity_kinds k USING(agent_id)").fetch_optional(&store.resources().pool).await.unwrap();
            assert_eq!(
                activity,
                if invalid {
                    None
                } else {
                    Some(("椅子で休む".into(), "REST".into()))
                }
            );
            let experienced: i64 = sqlx::query_scalar("SELECT count(*) FROM experienced_turns")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
            assert_eq!(experienced, if invalid { 0 } else { 1 });
            if !invalid {
                assert_eq!(
                    sqlx::query_scalar::<_, String>("SELECT json_extract(payload,'$.text') FROM simulation_events WHERE kind='UtterancePublished'")
                        .fetch_one(&store.resources().pool).await.unwrap(),
                    "架空の庭です。"
                );
            }
            server.finish();
            Arc::try_unwrap(store).ok().unwrap().close().await;
            if invalid {
                let reopened = Generation2Store::open(&history).await.unwrap();
                let details: (String, String) = sqlx::query_as(
                    "SELECT d.code,e.turn_id FROM resource_decision_failures d JOIN resource_executions e ON e.id=d.execution_id",
                ).fetch_one(&reopened.resources().pool).await.unwrap();
                assert_eq!(
                    details,
                    ("MissingRequiredField".into(), receipt.turn_id.clone())
                );
                let balance = reopened
                    .resources()
                    .world(&world.id)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!((balance.consumed, balance.held), (80, 0));
                reopened.close().await;
            }
            #[cfg(feature = "diagnostic-dev")]
            if let Some(run) = diagnostic {
                run.finish();
                let trace = std::fs::read_to_string(history.join("diagnostic-0.jsonl")).unwrap();
                let rejected = trace
                    .lines()
                    .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
                    .find(|event| event["stage"] == "decisionRejected")
                    .expect("saved decision failure stage");
                assert_eq!(
                    rejected["decisionFailure"],
                    serde_json::json!({
                        "code":"MissingRequiredField","field":"activityKind"
                    })
                );
                assert_eq!(rejected["turnId"], receipt.turn_id);
                assert!(!trace.contains("ひと休み"));
            }
        }
    }
    #[cfg(all(windows, not(feature = "experiment-dev")))]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_finite_probe_keeps_world_unconfirmed_and_retains_unknown_or_overrun(
    ) {
        use crate::transport::tls_contract::Certificates;
        use loopback::Loopback;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        for mode in ["probe-known", "probe-unknown", "probe-overrun", "probe-cap"] {
            let mut server = super::tls_fixture::FixedServer::probe(&certificates.directory, mode);
            let (store, signal) = crate::resource_binding::tests::fixture().await;
            let catalog = store.catalog().await.unwrap();
            let profile = &catalog.profiles[0];
            let connection = &catalog.connections[0];
            let world = catalog.world.as_ref().unwrap();
            sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let route = RouteSnapshot::new(
                &connection.url,
                &["127.0.0.1:443".parse().unwrap()],
                "fixture",
                Some(1),
            )
            .unwrap();
            let service = RouteConsentService::new();
            let review = service
                .review(store.native_catalog(), &connection.id, 1, &route, 0)
                .await
                .unwrap();
            service
                .approve_generation2(
                    &store,
                    "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac",
                    &review.review_id,
                    PlaintextConsent::Denied,
                    &route,
                    1,
                )
                .await
                .unwrap();
            sqlx::query("INSERT INTO resource_connection_issues(source_id,source_kind,connection_id,reason) VALUES('old-unknown','Generation',?,'RecoveredUnknown')").bind(&connection.id).execute(&store.resources().pool).await.unwrap();
            let mut clock = store.resources().clock_session().await.unwrap();
            let now = || {
                Ok(ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                })
            };
            store
                .resources()
                .observe_clock(&mut clock, now().unwrap())
                .await
                .unwrap();
            let prepared = store
                .prepare_resource_probe(
                    &profile.id,
                    if mode == "probe-cap" { 40 } else { 1000 },
                    signal.permit(),
                    &clock,
                    now().unwrap(),
                )
                .await
                .unwrap();
            let (receipt, probe) = prepared
                .approve(
                    &store,
                    "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                    &clock,
                    now().unwrap(),
                )
                .await
                .unwrap();
            let mut gateway =
                super::ResourceGateway::new(&store, &Loopback, &Loopback, &now, limits());
            gateway.test_root = Some(certificates.root());
            let (_cancel, receive) = tokio::sync::watch::channel(false);
            let result = gateway
                .execute_probe(probe.unwrap(), &signal.permit(), &mut clock, receive)
                .await;
            assert_eq!(result.is_ok(), mode == "probe-known", "{mode}: {result:?}");
            store.resources().recover_connection_issues().await.unwrap();
            let new_issues: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM resource_connection_issues WHERE source_id=?",
            )
            .bind(&receipt.execution_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
            assert_eq!(new_issues, 0, "{mode}");
            assert!(store.resources().world(&world.id).await.unwrap().is_none());
            let accounts: Option<(i64, i64)> = sqlx::query_as(
                "SELECT accounted,held FROM resource_probe_holds WHERE execution_id=?",
            )
            .bind(&receipt.execution_id)
            .fetch_optional(&store.resources().pool)
            .await
            .unwrap();
            assert_eq!(
                accounts,
                match mode {
                    "probe-known" => Some((40, 0)),
                    "probe-unknown" => Some((0, 53)),
                    "probe-overrun" => Some((1200, 0)),
                    _ => None,
                }
            );
            assert_eq!(
                store
                    .resources()
                    .resource_connection_hold(&connection.id)
                    .await
                    .unwrap()
                    .unwrap()
                    .active,
                mode != "probe-known"
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap(),
                1
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap(),
                i64::from(mode != "probe-cap")
            );
            assert!(store
                .resources()
                .resource_resident(&catalog.agents[0].id)
                .await
                .unwrap()
                .unwrap()
                .energy
                .is_none());
            server.finish();
            store.close().await;
        }
    }
    #[cfg(all(windows, not(feature = "experiment-dev")))]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_stamina_retry_uses_new_id_and_keeps_original_unknown_after_probe() {
        use crate::{
            resource_ledger::ResidentAssessmentState, resource_model::TokenModelSetting,
            transport::tls_contract::Certificates,
        };
        use loopback::Loopback;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        let mut server = super::tls_fixture::FixedServer::stamina_retry(&certificates.directory);
        let (store, signal) = crate::resource_binding::tests::fixture().await;
        let mut catalog = store.catalog().await.unwrap();
        let mut profile = catalog.profiles.remove(0);
        profile.max_output = 16;
        store.save_profile(profile.clone()).await.unwrap();
        store
            .save_token_model(
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaad",
                TokenModelSetting {
                    profile_id: profile.id.clone(),
                    profile_revision: 2,
                    connection_revision: 1,
                    revision: 1,
                    model_name: "Frozen model".into(),
                    adapter: "OpenAIResponses".into(),
                    input_method: "OpenAIExactInputTokens".into(),
                    total_output_confirmed: true,
                    evidence_source: "fixed localhost TLS fixture".into(),
                    reasoning: Default::default(),
                },
            )
            .await
            .unwrap();
        let world = catalog.world.unwrap();
        let agent = &catalog.agents[0];
        let connection = &catalog.connections[0];
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world.id,
                0,
                WorldConfiguration {
                    policy: Policy::capped(10000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            &connection.url,
            &["127.0.0.1:443".parse().unwrap()],
            "fixture",
            Some(1),
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), &connection.id, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac",
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        let mut clock = store.resources().clock_session().await.unwrap();
        let mut gateway = super::ResourceGateway::new(&store, &Loopback, &Loopback, &now, limits());
        gateway.test_root = Some(certificates.root());
        let (_cancel, receive) = tokio::sync::watch::channel(false);
        let original = store
            .prepare_stamina_draft(&agent.id, signal.permit())
            .await
            .unwrap();
        let old = original.generation_id().to_owned();
        let count = gateway
            .count(&original, &signal.permit(), &mut clock, receive.clone())
            .await
            .unwrap();
        let reserved = store
            .resources()
            .begin_stamina(
                original.stamina_preparation(count, 1).unwrap(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        assert!(gateway
            .execute_stamina(
                original,
                &reserved,
                &signal.permit(),
                &mut clock,
                receive.clone()
            )
            .await
            .is_err());
        assert_eq!(
            store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .state,
            ResidentAssessmentState::Pending
        );
        let preview = store
            .prepare_resource_probe(&profile.id, 1000, signal.permit(), &clock, now().unwrap())
            .await
            .unwrap();
        let (_, probe) = preview
            .approve(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &clock,
                now().unwrap(),
            )
            .await
            .unwrap();
        gateway
            .execute_probe(
                probe.unwrap(),
                &signal.permit(),
                &mut clock,
                receive.clone(),
            )
            .await
            .unwrap();
        let preview = store
            .prepare_stamina_retry(&agent.id, &old, signal.permit(), &clock, now().unwrap())
            .await
            .unwrap();
        let (receipt, retry) = preview
            .approve(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &clock,
                now().unwrap(),
            )
            .await
            .unwrap();
        let retry = retry.unwrap();
        assert!(matches!(
            gateway
                .count(retry.draft(), &signal.permit(), &mut clock, receive.clone())
                .await,
            Err(super::ResourceGatewayFailure::Admission(
                mederium_domain::Error::GateClosed
            ))
        ));
        gateway
            .execute_stamina_retry(retry, &signal.permit(), &mut clock, receive)
            .await
            .unwrap();
        assert_ne!(receipt.execution_id, old);
        let balance = store.resources().world(&world.id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (40, 0));
        let assessed = store
            .resources()
            .resource_resident(&agent.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(assessed.state, ResidentAssessmentState::Assessed);
        assert_eq!(assessed.energy.unwrap().raw(), 100000);
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT held FROM resource_world_account_state WHERE execution_id=?"
            )
            .bind(&old)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            2
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            3
        );
        server.finish();
        store.close().await;
    }
    #[cfg(all(windows, not(feature = "experiment-dev")))]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_finite_memory_count_keeps_old_holds_and_reuses_only_the_same_wire()
    {
        use crate::{
            memory::{MemoryCountPreparation, MemoryRecoveryChoice},
            transport::tls_contract::Certificates,
        };
        use loopback::Loopback;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        let certificates = Certificates::create_for_host("api.openai.com");
        let (store, signal, mut clock, jobs, agents, world) =
            crate::memory::resource_runner::tests::fixture_mode(20, true).await;
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let connection = store.catalog().await.unwrap().connections.remove(0);
        let route = RouteSnapshot::new(
            &connection.url,
            &["127.0.0.1:443".parse().unwrap()],
            "fixture",
            Some(1),
        )
        .unwrap();
        let service = RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), &connection.id, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        let old = crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
            &store, &agents[0], &world, &clock,
        )
        .await;
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            })
        };
        crate::resource_stamina_retry::tests::confirm_connection_fixture(
            &store,
            signal.permit(),
            &clock,
            now().unwrap(),
        )
        .await;
        let prepared = store
            .prepare_resource_memory_recovery(
                &jobs[0],
                MemoryRecoveryChoice::Continue { max_steps: 2 },
                signal.permit(),
                &clock,
                now().unwrap(),
            )
            .await
            .unwrap();
        let active = store
            .approve_resource_memory_recovery(
                &uuid::Uuid::new_v4().to_string(),
                &prepared,
                &clock,
                now().unwrap(),
            )
            .await
            .unwrap()
            .grant
            .unwrap()
            .activate(&store, &clock, now().unwrap())
            .await
            .unwrap();
        let MemoryCountPreparation::Ready(draft) = active
            .prepare_meter(&store, &jobs[0], "私の庭での記憶")
            .await
            .unwrap()
        else {
            panic!()
        };
        let balance = store.resources().world(&world).await.unwrap().unwrap();
        let mut server =
            super::tls_fixture::FixedServer::probe(&certificates.directory, "probe-cap");
        let mut gateway = super::ResourceGateway::new(&store, &Loopback, &Loopback, &now, limits());
        gateway.test_root = Some(certificates.root());
        let (_cancel, receive) = tokio::sync::watch::channel(false);
        assert!(matches!(
            gateway
                .count(&draft, &signal.permit(), &mut clock, receive.clone())
                .await,
            Err(super::ResourceGatewayFailure::Admission(
                mederium_domain::Error::GateClosed
            ))
        ));
        let counted = gateway
            .count_memory_recovery(&draft, &signal.permit(), &mut clock, receive.clone())
            .await
            .unwrap();
        assert_eq!(
            counted
                .measured_input(draft.payload(), draft.token_contract())
                .unwrap(),
            37
        );
        let reused = gateway
            .count_memory_recovery(&draft, &signal.permit(), &mut clock, receive.clone())
            .await
            .unwrap();
        assert_eq!(
            reused
                .measured_input(draft.payload(), draft.token_contract())
                .unwrap(),
            37
        );
        let measured = store
            .complete_resource_memory_count(draft, counted)
            .await
            .unwrap();
        assert_eq!(measured.tokens(), 37);
        let after = store.resources().world(&world).await.unwrap().unwrap();
        assert_eq!(
            (balance.consumed, balance.held),
            (after.consumed, after.held)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT held FROM resource_energy_account_state WHERE execution_id=?"
            )
            .bind(&old)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            1
        );
        let mut tx = store.resources().pool.begin().await.unwrap();
        assert_eq!(
            crate::resource_ledger::ResourceLedger::normal_commit_guard_in(&mut tx, &world).await,
            Ok(())
        );
        tx.commit().await.unwrap();
        active.finish(&store).await.unwrap();
        server.finish();
        drop(gateway);
        std::sync::Arc::try_unwrap(store)
            .ok()
            .unwrap()
            .close()
            .await;
    }
    #[cfg(all(windows, not(feature = "experiment-dev")))]
    #[tokio::test]
    #[ignore = "Explicit fixed localhost:443 TLS fixture; no external LLM or OS trust/key changes"]
    async fn local_resource_tls_memory_recovery_uses_a_new_id_and_keeps_partial_usage_unknown() {
        use crate::{memory::MemoryRecoveryChoice, transport::tls_contract::Certificates};
        use loopback::Loopback;
        let _local_tls = LOCAL_TLS_LOCK.lock().await;
        for unknown in [false, true] {
            let certificates = Certificates::create_for_host("api.openai.com");
            let (store, signal, mut clock, jobs, agents, world) =
                crate::memory::resource_runner::tests::fixture_mode(20, true).await;
            sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let connection = store.catalog().await.unwrap().connections.remove(0);
            let route = RouteSnapshot::new(
                &connection.url,
                &["127.0.0.1:443".parse().unwrap()],
                "fixture",
                Some(1),
            )
            .unwrap();
            let service = RouteConsentService::new();
            let review = service
                .review(store.native_catalog(), &connection.id, 1, &route, 0)
                .await
                .unwrap();
            service
                .approve_generation2(
                    &store,
                    &uuid::Uuid::new_v4().to_string(),
                    &review.review_id,
                    PlaintextConsent::Denied,
                    &route,
                    1,
                )
                .await
                .unwrap();
            let old = crate::memory::resource_recovery::tests::hold_unknown_summary_fixture(
                &store, &agents[0], &world, &clock,
            )
            .await;
            let now = || {
                Ok(ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                })
            };
            crate::resource_stamina_retry::tests::confirm_connection_fixture(
                &store,
                signal.permit(),
                &clock,
                now().unwrap(),
            )
            .await;
            let prepared = store
                .prepare_resource_memory_recovery(
                    &jobs[0],
                    MemoryRecoveryChoice::Continue { max_steps: 1 },
                    signal.permit(),
                    &clock,
                    now().unwrap(),
                )
                .await
                .unwrap();
            let active = store
                .approve_resource_memory_recovery(
                    &uuid::Uuid::new_v4().to_string(),
                    &prepared,
                    &clock,
                    now().unwrap(),
                )
                .await
                .unwrap()
                .grant
                .unwrap()
                .activate(&store, &clock, now().unwrap())
                .await
                .unwrap();
            let job = store.native_catalog().memory_job(&jobs[0]).await.unwrap();
            let frontier = store
                .native_catalog()
                .memory_frontier(&jobs[0])
                .await
                .unwrap();
            let step = store
                .native_catalog()
                .plan_frontier_step(
                    &uuid::Uuid::new_v4().to_string(),
                    &jobs[0],
                    job.generation,
                    frontier.revision,
                    0,
                    frontier.nodes.len(),
                    512,
                )
                .await
                .unwrap();
            let execution = uuid::Uuid::new_v4().to_string();
            active
                .start_attempt(&store, &step.id, &execution, &clock, now().unwrap())
                .await
                .unwrap();
            let draft = active
                .prepare_summary_draft(&store, &jobs[0], &execution)
                .await
                .unwrap();
            let balance = store.resources().world(&world).await.unwrap().unwrap();
            let mut server =
                super::tls_fixture::FixedServer::memory_recovery(&certificates.directory, unknown);
            let mut gateway =
                super::ResourceGateway::new(&store, &Loopback, &Loopback, &now, limits());
            gateway.test_root = Some(certificates.root());
            let (_cancel, receive) = tokio::sync::watch::channel(false);
            let attempt = active
                .reserve_summary(&store, draft, &clock, now().unwrap())
                .await
                .unwrap();
            let result = gateway
                .execute_summary(
                    &attempt.draft,
                    &attempt.reservation,
                    &signal.permit(),
                    &mut clock,
                    receive,
                )
                .await;
            result.unwrap();
            let validation = active.validate(&store, &clock, now().unwrap()).await;
            let usage = if unknown {
                assert!(matches!(
                    validation,
                    Err(mederium_domain::Error::AccountingReviewRequired)
                ));
                let unresolved: bool = sqlx::query_scalar("SELECT status='Unknown' AND total IS NULL FROM resource_usage_facts WHERE execution_id=?")
                    .bind(&execution).fetch_one(&store.resources().pool).await.unwrap();
                assert!(unresolved);
                0 // Consumed remains unchanged. The new execution has no known total.
            } else {
                validation.unwrap();
                40
            };
            let after = store.resources().world(&world).await.unwrap().unwrap();
            assert_eq!(after.consumed, balance.consumed + usage);
            assert_eq!(after.held, 0);
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT held FROM resource_energy_account_state WHERE execution_id=?"
                )
                .bind(&old)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
                0
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT count(*) FROM memory_candidates WHERE execution_id=?"
                )
                .bind(&execution)
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
                1
            );
            assert_eq!(
                store
                    .native_catalog()
                    .memory_head(&agents[0])
                    .await
                    .unwrap()
                    .revision,
                0
            );
            active.finish(&store).await.unwrap();
            server.finish();
            drop(gateway);
            std::sync::Arc::try_unwrap(store)
                .ok()
                .unwrap()
                .close()
                .await;
        }
    }
}
