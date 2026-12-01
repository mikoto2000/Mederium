//! Native single-attempt composition. The actor owns the immutable permit and
//! publishes only after its own final lifecycle/turn commit fence.
use crate::{
    dispatch_permit::{self, DispatchPermit},
    inference_binding::{ApprovedRecovery, InferenceOwner, PreparedInference},
    network_observation::{observe_route, AddressResolver, NetworkSource},
    response_contract::ResultFailure,
    route_policy::AuthMode,
    storage::SqliteStore,
    transport::{PinnedTransport, TransportFailure, TransportLimits},
    transport_evidence::BoundHeaderObserver,
};
use mederium_domain::Error;
use mederium_engine::gateway::Request;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::watch;

// ALPHA_TASK 8.8: a scoped real-provider trial must precede public admission.
// A renderer flag or a capability checkbox cannot open this gate.
// Windows x64 proof: docs/verification/phase-3/COUNTED_PROVIDER_RESULT.json.
pub(crate) const COUNTED_PROVIDER_READY: bool = true;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GatewayFailure {
    InputCountUnavailable,
    Admission(Error),
    Transport(TransportFailure),
    Result(ResultFailure),
    Invalidated,
}
impl From<Error> for GatewayFailure {
    fn from(error: Error) -> Self {
        Self::Admission(error)
    }
}
/// Clock is injected in milliseconds; the gateway never reads an OS clock.
pub struct NativeGateway<'a, R, N, C> {
    store: &'a SqliteStore,
    resolver: &'a R,
    network: &'a N,
    now_ms: &'a C,
    limits: TransportLimits,
    #[cfg(test)]
    pub(crate) test_root: Option<reqwest::Certificate>,
}
impl<'a, R: AddressResolver, N: NetworkSource, C: Fn() -> Result<i64, Error>>
    NativeGateway<'a, R, N, C>
{
    pub fn new(
        store: &'a SqliteStore,
        resolver: &'a R,
        network: &'a N,
        now_ms: &'a C,
        limits: TransportLimits,
    ) -> Self {
        Self {
            store,
            resolver,
            network,
            now_ms,
            limits,
            #[cfg(test)]
            test_root: None,
        }
    }
    pub async fn prepare(
        &self,
        request: &Request,
        owner: &InferenceOwner,
    ) -> Result<PreparedInference, GatewayFailure> {
        self.store
            .prepare_approved_inference(request, owner, (self.now_ms)()?)
            .await
            .map_err(Into::into)
    }
    pub async fn prepare_with_count<A: DispatchPermit, F: DispatchPermit>(
        &self,
        request: &Request,
        owner: &InferenceOwner,
        admission: &A,
        flight: &F,
        cancel: watch::Receiver<bool>,
    ) -> Result<PreparedInference, GatewayFailure> {
        if !self
            .store
            .request_requires_count(request, owner, (self.now_ms)()?)
            .await?
        {
            return self.prepare(request, owner).await;
        }
        let count = self
            .store
            .prepare_approved_input_count(request, owner, (self.now_ms)()?)
            .await
            .map_err(|error| count_preparation_failure(error.into()))?;
        let counted = self
            .count_input(count, admission, flight, cancel)
            .await
            .map_err(count_preparation_failure)?;
        self.store
            .prepare_counted_inference(counted, (self.now_ms)()?)
            .await
            .map_err(Into::into)
    }
    async fn transport(
        &self,
        prepared: &PreparedInference,
    ) -> Result<PinnedTransport, GatewayFailure> {
        let result = match prepared.connection().auth_mode.as_str() {
            "none" => PinnedTransport::new_at_endpoint(
                prepared.approval(),
                prepared.route(),
                AuthMode::None,
                prepared.consent_revision(),
                self.limits,
                prepared.endpoint(),
            ),
            "bearer" => {
                PinnedTransport::authenticated_at_endpoint(
                    self.store,
                    prepared.approval(),
                    prepared.route(),
                    &prepared.credential_reference()?,
                    self.limits,
                    prepared.endpoint(),
                )
                .await
            }
            _ => return Err(Error::GateClosed.into()),
        };
        let transport = result.map_err(GatewayFailure::Transport)?;
        #[cfg(test)]
        if let Some(root) = &self.test_root {
            return transport
                .with_test_root(root.clone())
                .map_err(GatewayFailure::Transport);
        }
        Ok(transport)
    }
    pub async fn execute<P: DispatchPermit>(
        &self,
        prepared: PreparedInference,
        permit: &P,
        cancel: watch::Receiver<bool>,
    ) -> Result<String, GatewayFailure> {
        self.store
            .reserve_prepared_inference(&prepared, (self.now_ms)()?)
            .await?;
        self.execute_reserved(prepared, permit, permit, cancel)
            .await
    }
    /// Pause closes admission while an already-started HTTP attempt may finish.
    /// Power/network/abort must also invalidate `flight`; usage is still saved.
    pub async fn execute_with_flight_permit<A: DispatchPermit, F: DispatchPermit>(
        &self,
        prepared: PreparedInference,
        admission: &A,
        flight: &F,
        cancel: watch::Receiver<bool>,
    ) -> Result<String, GatewayFailure> {
        self.store
            .reserve_prepared_inference(&prepared, (self.now_ms)()?)
            .await?;
        self.execute_reserved(prepared, admission, flight, cancel)
            .await
    }
    pub async fn execute_recovery<P: DispatchPermit>(
        &self,
        approved: ApprovedRecovery,
        permit: &P,
        cancel: watch::Receiver<bool>,
    ) -> Result<String, GatewayFailure> {
        self.execute_reserved(approved.into_prepared(), permit, permit, cancel)
            .await
    }
    /// One additional zero-fee HTTP request, under the same durable claim and
    /// flight fences as generation. No renderer can supply count evidence.
    pub async fn count_input<A: DispatchPermit, F: DispatchPermit>(
        &self,
        prepared: crate::inference_binding::PreparedInputCount,
        admission: &A,
        flight: &F,
        cancel: watch::Receiver<bool>,
    ) -> Result<crate::inference_binding::CountedResponsesDraft, GatewayFailure> {
        crate::profile::measure(
            crate::profile::Operation::TokenCount,
            crate::profile::Ids::execution(prepared.prepared().execution_id()),
            async {
                self.store
                    .reserve_prepared_inference(prepared.prepared(), (self.now_ms)()?)
                    .await?;
                let (response, claim) = self
                    .send_reserved(prepared.prepared(), admission, flight, cancel.clone())
                    .await?;
                let status = response.status;
                let count = match response.into_input_count() {
                    Ok(count) => count,
                    Err(reason) => {
                        let facts = crate::response_contract::ParsedResponse {
                            reported_fee_nano_usd: None,
                            result: Err(reason),
                            usage: crate::response_contract::UsageEvidence::Missing,
                            unsupported_billing: false,
                            billing_rejection: Default::default(),
                        };
                        self.store
                            .record_native_response(&claim, status, &facts)
                            .await?;
                        return Err(GatewayFailure::Result(reason));
                    }
                };
                let counted = self
                    .store
                    .complete_input_count(prepared, claim, status, count, (self.now_ms)()?)
                    .await?;
                if !admission.is_current()
                    || !flight.is_current()
                    || *cancel.borrow()
                    || cancel.has_changed().is_err()
                {
                    return Err(GatewayFailure::Invalidated);
                }
                Ok(counted)
            },
        )
        .await
    }
    async fn send_reserved<A: DispatchPermit, F: DispatchPermit>(
        &self,
        prepared: &PreparedInference,
        admission: &A,
        flight: &F,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<
        (
            crate::transport::TransportResponse,
            crate::inference_binding::DispatchClaim,
        ),
        GatewayFailure,
    > {
        // All failures in this block precede the durable one-shot claim. No
        // send future exists yet, so the original reservation can be released.
        let before_claim = async {
            if !admission.is_current()
                || !flight.is_current()
                || *cancel.borrow()
                || cancel.has_changed().is_err()
            {
                return Err(GatewayFailure::Invalidated);
            }
            let transport = self.transport(prepared).await?;
            let fresh = dispatch_permit::guard(
                admission,
                observe_route(
                    self.resolver,
                    self.network,
                    prepared.route().base_url(),
                    prepared.route().interface(),
                    Duration::from_secs(10),
                ),
            )
            .await
            .map_err(|_| GatewayFailure::Invalidated)?
            .map_err(|_| GatewayFailure::Admission(Error::GateClosed))?;
            if !admission.is_current()
                || !flight.is_current()
                || *cancel.borrow()
                || cancel.has_changed().is_err()
            {
                return Err(GatewayFailure::Invalidated);
            }
            self.store
                .record_bound_send_intent(prepared, (self.now_ms)()?)
                .await?;
            let claim = self
                .store
                .claim_bound_dispatch(prepared.execution_id(), &fresh, (self.now_ms)()?)
                .await?;
            Ok((transport, claim))
        }
        .await;
        let (transport, claim) = match before_claim {
            Ok(ready) => ready,
            Err(failure) => {
                if let GatewayFailure::Transport(kind) = failure {
                    self.store
                        .record_native_preflight_failure(prepared, kind)
                        .await?;
                } else {
                    self.store.cancel_bound_before_claim(prepared).await?;
                }
                return Err(failure);
            }
        };
        let observer = BoundHeaderObserver::new(self.store, &claim);
        let permit = StartedFlight {
            admission,
            flight,
            started: AtomicBool::new(false),
        };
        let response = match transport
            .post_chat_observed(prepared.body(), &mut cancel, &permit, &observer)
            .await
        {
            Ok(response) => response,
            Err(failure) => {
                self.store.record_native_failure(&claim, &failure).await?;
                return Err(GatewayFailure::Transport(failure.kind));
            }
        };
        Ok((response, claim))
    }
    async fn execute_reserved<A: DispatchPermit, F: DispatchPermit>(
        &self,
        prepared: PreparedInference,
        admission: &A,
        flight: &F,
        cancel: watch::Receiver<bool>,
    ) -> Result<String, GatewayFailure> {
        crate::profile::measure(
            crate::profile::Operation::LlmRequest,
            crate::profile::Ids::execution(prepared.execution_id()),
            async {
                let (response, claim) = self
                    .send_reserved(&prepared, admission, flight, cancel.clone())
                    .await?;
                let status = response.status;
                let mut parsed = response.into_contract();
                if let Ok(text) = &parsed.result {
                    if !valid_purpose(prepared.purpose(), text) {
                        parsed.result = Err(ResultFailure::PurposeContract);
                    }
                }
                self.store
                    .record_native_response(&claim, status, &parsed)
                    .await?;
                if self
                    .store
                    .connection_hold(&prepared.connection().id)
                    .await?
                    .is_some_and(|hold| hold.active)
                {
                    return Err(Error::GateClosed.into());
                }
                if !flight.is_current() || *cancel.borrow() || cancel.has_changed().is_err() {
                    return Err(GatewayFailure::Invalidated);
                }
                parsed.result.map_err(GatewayFailure::Result)
            },
        )
        .await
    }
}
fn count_preparation_failure(failure: GatewayFailure) -> GatewayFailure {
    match failure {
        GatewayFailure::Admission(
            Error::Storage
            | Error::InvariantViolation
            | Error::Overflow
            | Error::AccountingReviewRequired
            | Error::StaleBudgetSnapshot,
        )
        | GatewayFailure::Transport(TransportFailure::ProgressPersistence)
        | GatewayFailure::Invalidated => failure,
        _ => GatewayFailure::InputCountUnavailable,
    }
}
// The first transport poll must still be admitted. Once it starts, a normal
// pause does not discard a completion; the immutable flight fence remains.
struct StartedFlight<'a, A, F> {
    admission: &'a A,
    flight: &'a F,
    started: AtomicBool,
}
impl<A: DispatchPermit, F: DispatchPermit> DispatchPermit for StartedFlight<'_, A, F> {
    fn is_current(&self) -> bool {
        if !self.flight.is_current() {
            return false;
        }
        if !self.started.load(Ordering::Acquire) {
            if !self.admission.is_current() {
                return false;
            }
            self.started.store(true, Ordering::Release);
        }
        true
    }
    fn register_waker(&self, waker: &std::task::Waker) {
        self.flight.register_waker(waker);
    }
    fn clear_waker(&self) {
        self.flight.clear_waker();
    }
}
fn valid_purpose(purpose: &str, text: &str) -> bool {
    match purpose {
        "Decision" => crate::purpose_contract::parse_decision(text).is_ok(),
        "ConnectionTest" => crate::purpose_contract::valid_connection_decision(text),
        "Utterance" => mederium_domain::turn::validated_utterance(text).is_ok(),
        // Coverage and atomic adoption of a summary are Phase 4 concerns.
        "Summary" => !text.trim().is_empty() && text.len() <= 65536,
        _ => false,
    }
}
