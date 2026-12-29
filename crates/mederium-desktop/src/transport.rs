//! Native bounded HTTP. No raw errors or generic HTTP IPC.
use crate::{
    credential_commands::DispatchCredentialRef,
    credential_lease::CredentialLease,
    dispatch_permit::{self, DispatchPermit},
    input_token_count::{parse_input_count, InputCountEvidence},
    profile::{GenerationOutcome, GenerationWait},
    response_contract::{
        parse_chat_response, parse_responses_response, ParsedResponse, ResultFailure, UsageEvidence,
    },
    route_policy::{AuthMode, RouteApproval, RouteSnapshot},
};
use std::{
    future::Future,
    net::{IpAddr, SocketAddr},
    sync::atomic::{AtomicBool, AtomicU16, Ordering},
    task::Poll,
    time::{Duration, Instant},
};
use tokio::sync::watch;
use zeroize::Zeroize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportFailure {
    GateClosed,
    InvalidConfiguration,
    Connect,
    ConnectionInterrupted,
    BodyRead,
    BodyIdleTimeout,
    TotalTimeout,
    Cancelled,
    Redirect,
    BodyTooLarge,
    PeerMismatch,
    CredentialUnavailable,
    InputCredentialEcho,
    DispatchInvalidated,
    ProgressPersistence,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderObservationFailure;
/// Native persistence hook only. Carries no header values, body or credentials.
pub trait HeaderObserver: Send + Sync {
    fn received(
        &self,
        status: u16,
    ) -> impl std::future::Future<Output = Result<(), HeaderObservationFailure>> + Send;
}
struct IgnoreHeaders;
impl HeaderObserver for IgnoreHeaders {
    async fn received(&self, _: u16) -> Result<(), HeaderObservationFailure> {
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestEvidence {
    NotDispatched,
    Unknown,
    ResponseHeaders { status: u16 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransportError {
    pub kind: TransportFailure,
    pub evidence: RequestEvidence,
}
#[derive(Default)]
struct DispatchTrace {
    may_have_sent: AtomicBool,
    header_status: AtomicU16,
}
impl DispatchTrace {
    fn error(&self, kind: TransportFailure) -> TransportError {
        let status = self.header_status.load(Ordering::Acquire);
        let evidence = if status != 0 {
            RequestEvidence::ResponseHeaders { status }
        } else if self.may_have_sent.load(Ordering::Acquire) {
            RequestEvidence::Unknown
        } else {
            RequestEvidence::NotDispatched
        };
        TransportError { kind, evidence }
    }
}
#[derive(Clone, Copy)]
pub struct TransportLimits {
    pub connect: Duration,
    pub body_idle: Duration,
    pub total: Duration,
    pub max_body: usize,
}
/// Native-only fixed paths. No renderer-supplied URL or generic HTTP command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelEndpoint {
    ChatCompletions,
    OpenRouterChatCompletions,
    Responses,
    ResponseInputTokens,
    Models,
}
impl ModelEndpoint {
    fn suffix(self) -> &'static str {
        match self {
            Self::ChatCompletions | Self::OpenRouterChatCompletions => "chat/completions",
            Self::Responses => "responses",
            Self::ResponseInputTokens => "responses/input_tokens",
            Self::Models => "models",
        }
    }
    fn resource_usage(
        self,
        body: &[u8],
        official_responses: bool,
    ) -> crate::resource_ledger::ResourceUsage {
        match self {
            Self::Responses if official_responses => {
                crate::resource_response::parse_official_responses_usage(body)
            }
            Self::Responses => crate::resource_response::parse_resource_usage(body),
            Self::ChatCompletions => crate::resource_response::parse_chat_resource_usage(body),
            _ => crate::resource_ledger::ResourceUsage::Invalid,
        }
    }

    fn parse_generation(self, body: &[u8]) -> ParsedResponse {
        match self {
            Self::ChatCompletions => parse_chat_response(body),
            Self::OpenRouterChatCompletions => {
                crate::response_contract::parse_openrouter_response(body)
            }
            Self::Responses => parse_responses_response(body),
            Self::ResponseInputTokens | Self::Models => ParsedResponse {
                reported_fee_nano_usd: None,
                result: Err(ResultFailure::Unsupported),
                usage: UsageEvidence::Missing,
                unsupported_billing: true,
                billing_rejection: Default::default(),
            },
        }
    }
}
pub(crate) const NATIVE_RESPONSE_BODY_LIMIT: usize = 1024 * 1024;

fn classify_send_failure(error: reqwest::Error) -> TransportFailure {
    use std::{error::Error as _, io::ErrorKind};

    // Setup errors may also wrap EOF or timeouts. Only an interruption
    // during a request on an established connection can qualify.
    if !error.is_request() || error.is_dns() || error.is_connect() {
        return TransportFailure::Connect;
    }
    if error.is_timeout() {
        return TransportFailure::TotalTimeout;
    }
    let mut cause = error.source();
    while let Some(error) = cause {
        let incomplete_http = error
            .downcast_ref::<hyper::Error>()
            .is_some_and(hyper::Error::is_incomplete_message);
        let interrupted_stream = error.downcast_ref::<std::io::Error>().is_some_and(|error| {
            matches!(
                error.kind(),
                ErrorKind::ConnectionReset
                    | ErrorKind::ConnectionAborted
                    | ErrorKind::BrokenPipe
                    | ErrorKind::UnexpectedEof
            )
        });
        if incomplete_http || interrupted_stream {
            return TransportFailure::ConnectionInterrupted;
        }
        cause = error.source();
    }
    TransportFailure::Connect
}

// Redirects are refused before the body is inspected or its length classified.
pub(crate) fn check_response_headers(
    status: reqwest::StatusCode,
    content_length: Option<u64>,
    max_body: usize,
) -> Result<(), TransportFailure> {
    if status.is_redirection() {
        return Err(TransportFailure::Redirect);
    }
    if content_length.is_some_and(|length| length > max_body as u64) {
        return Err(TransportFailure::BodyTooLarge);
    }
    Ok(())
}

pub struct TransportResponse {
    pub status: u16,
    pub body: Vec<u8>,
    redacted_usage: Option<RedactedUsage>,
    endpoint: ModelEndpoint,
    official_responses: bool,
}
struct RedactedUsage {
    resource_usage: crate::resource_ledger::ResourceUsage,
    reported_fee_nano_usd: Option<i64>,
    usage: UsageEvidence,
    unsupported_billing: bool,
    billing_rejection: crate::response_contract::BillingRejection,
}
impl TransportResponse {
    pub(crate) fn into_models(
        self,
    ) -> Result<Vec<crate::model_catalog::DiscoveredModel>, mederium_domain::Error> {
        if self.endpoint != ModelEndpoint::Models
            || self.redacted_usage.is_some()
            || !(200..300).contains(&self.status)
        {
            return Err(mederium_domain::Error::GateClosed);
        }
        crate::model_catalog::parse(&self.body)
    }
    #[cfg(test)]
    pub(crate) fn fixture_responses_unsupported(&self, model: &str) -> bool {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Evidence<'a> {
            code: &'a str,
            model: &'a str,
            endpoint: &'a str,
            generation_started: bool,
        }
        #[derive(serde::Deserialize)]
        struct Envelope<'a> {
            #[serde(borrow)]
            error: Evidence<'a>,
        }
        self.endpoint == ModelEndpoint::Responses
            && matches!(self.status, 400 | 404 | 405 | 422)
            && self.redacted_usage.is_none()
            && serde_json::from_slice::<Envelope<'_>>(&self.body).is_ok_and(|body| {
                body.error.code == "fixture_model_api_format_unsupported"
                    && body.error.model == model
                    && body.error.endpoint == "responses"
                    && !body.error.generation_started
            })
    }

    /// One native contract for valid output, HTTP failures and secret echoes.
    /// Verified numeric usage survives output rejection; no echoed text does.
    pub fn into_contract(self) -> ParsedResponse {
        if let Some(evidence) = self.redacted_usage {
            return ParsedResponse {
                reported_fee_nano_usd: evidence.reported_fee_nano_usd,
                result: Err(ResultFailure::CredentialEcho),
                usage: evidence.usage,
                unsupported_billing: evidence.unsupported_billing,
                billing_rejection: evidence.billing_rejection,
            };
        }
        let mut parsed = self.endpoint.parse_generation(&self.body);
        if !(200..300).contains(&self.status) {
            parsed.result = Err(self.http_failure());
        }
        parsed
    }
    /// Token quantities and output validity are independent. Fee metadata is
    /// excluded; redacted numeric evidence was captured before wiping text.
    pub fn into_resource_contract(self) -> crate::resource_response::ResourceResponse {
        self.resource_contract(None)
    }

    #[cfg(feature = "decision-measurement")]
    pub(crate) fn offline_compatible_responses(status: u16, body: Vec<u8>) -> Self {
        Self {
            status,
            body,
            redacted_usage: None,
            endpoint: ModelEndpoint::Responses,
            official_responses: false,
        }
    }

    pub(crate) fn resource_contract(
        self,
        decision_limit: Option<(u32, bool)>,
    ) -> crate::resource_response::ResourceResponse {
        if let Some(evidence) = self.redacted_usage {
            return crate::resource_response::ResourceResponse {
                result: Err(ResultFailure::CredentialEcho),
                usage: evidence.resource_usage,
            };
        }
        let mut parsed = crate::resource_response::ResourceResponse {
            result: match self.endpoint {
                ModelEndpoint::Responses | ModelEndpoint::ChatCompletions => {
                    self.endpoint.parse_generation(&self.body).result
                }
                _ => Err(ResultFailure::Unsupported),
            },
            usage: self
                .endpoint
                .resource_usage(&self.body, self.official_responses),
        };
        if !(200..300).contains(&self.status) {
            parsed.result = Err(self.http_failure());
        } else if let (Err(ResultFailure::Truncated), Some((sent_limit, confirmed))) = (
            &parsed.result,
            decision_limit.filter(|_| self.status == 200),
        ) {
            if let Some(evidence) = crate::resource_response::output_limit_evidence(
                self.endpoint,
                &self.body,
                parsed.usage,
                sent_limit,
                confirmed,
            ) {
                parsed.result = Err(ResultFailure::OutputTokenLimitReached(evidence));
            }
        }
        parsed
    }
    pub(crate) fn into_resource_contract_for_request(
        self,
        request_bytes: usize,
    ) -> crate::resource_response::ResourceResponse {
        self.resource_contract_for_request(request_bytes, None)
    }

    fn resource_contract_for_request(
        self,
        request_bytes: usize,
        decision_limit: Option<(u32, bool)>,
    ) -> crate::resource_response::ResourceResponse {
        self.resource_contract_and_reported_usage(request_bytes, decision_limit)
            .0
    }

    pub(crate) fn resource_contract_and_reported_usage(
        self,
        request_bytes: usize,
        decision_limit: Option<(u32, bool)>,
    ) -> (
        crate::resource_response::ResourceResponse,
        crate::resource_ledger::ResourceUsage,
    ) {
        use crate::resource_ledger::ResourceUsage;
        let official_responses = self.official_responses;
        let supported = matches!(
            self.endpoint,
            ModelEndpoint::ChatCompletions | ModelEndpoint::Responses
        );
        let mut response = self.resource_contract(decision_limit);
        // Keep the endpoint parser's coverage decision. The raw report may
        // contain a total that the adapter cannot use for settlement.
        let reported = response.usage;
        // Complete absence has no provider observation to contradict. Keep the
        // established postpaid estimate in that case, never for a rejected or
        // insufficient official report.
        let may_estimate = !official_responses
            || matches!(response.usage, ResourceUsage::Normalized(usage)
                if usage.reported().is_none());
        if supported && may_estimate {
            if let Ok(text) = &response.result {
                response.usage = crate::resource_response::estimate_missing_usage(
                    response.usage,
                    request_bytes,
                    text.len(),
                );
            }
        }
        (response, reported)
    }

    // Never classify free text or expose the provider's message.
    fn http_failure(&self) -> ResultFailure {
        if matches!(self.status, 400 | 413 | 422) {
            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&self.body) {
                if value.pointer("/error/code").and_then(|v| v.as_str())
                    == Some("context_length_exceeded")
                {
                    return ResultFailure::ContextLengthExceeded;
                }
            }
        }
        ResultFailure::HttpStatus
    }

    pub fn into_input_count(self) -> Result<InputCountEvidence, ResultFailure> {
        if self.endpoint != ModelEndpoint::ResponseInputTokens {
            return Err(ResultFailure::Unsupported);
        }
        if self.redacted_usage.is_some() {
            return Err(ResultFailure::CredentialEcho);
        }
        if !(200..300).contains(&self.status) {
            return Err(self.http_failure());
        }
        parse_input_count(&self.body)
    }
}
/// One use only. The actor must reobserve the approved network and guard before
/// construction and cancel on power/network changes. This is not an execution
/// retry API and is never exposed through a generic HTTP command.
#[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
pub(crate) trait RawWire: Send + Sync {
    #[cfg(test)]
    fn before_send(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::ready(()))
    }

    #[cfg(test)]
    fn before_response(
        &self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::ready(()))
    }

    fn response_delay(&self) -> Duration {
        Duration::ZERO
    }

    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure>;
}
pub(crate) struct DispatchWindow {
    pub(crate) stop: watch::Receiver<bool>,
    pub(crate) deadline: Instant,
}

impl DispatchWindow {
    async fn interruption(&mut self) -> TransportFailure {
        tokio::select! {
            biased;
            _ = self.stop.wait_for(|stop| *stop) => TransportFailure::Cancelled,
            _ = tokio::time::sleep_until(self.deadline.into()) => TransportFailure::TotalTimeout,
        }
    }
}

pub struct PinnedTransport {
    client: reqwest::Client,
    endpoint: url::Url,
    route: RouteSnapshot,
    limits: TransportLimits,
    credential: Option<CredentialLease>,
    consent_revision: i64,
    model_endpoint: ModelEndpoint,
    generation_profile: Option<crate::profile::Ids>,
    dispatch_window: Option<DispatchWindow>,
    #[cfg(feature = "experiment-dev")]
    experiment_reservation: Option<crate::experiment::admission::DispatchReservation>,
    #[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
    test_wire: Option<std::sync::Arc<dyn RawWire>>,
}
impl PinnedTransport {
    #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
    pub(crate) fn with_dispatch_window(mut self, window: DispatchWindow) -> Self {
        self.dispatch_window = Some(window);
        self
    }

    pub(crate) fn with_generation_profile(mut self, execution_id: &str) -> Self {
        self.generation_profile = Some(crate::profile::Ids::execution(execution_id));
        self
    }

    #[cfg(feature = "experiment-dev")]
    pub(crate) fn with_experiment_reservation(
        mut self,
        reservation: crate::experiment::admission::DispatchReservation,
    ) -> Self {
        self.experiment_reservation = Some(reservation);
        self
    }
    #[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
    pub(crate) fn with_test_wire(mut self, wire: std::sync::Arc<dyn RawWire>) -> Self {
        self.test_wire = Some(wire);
        self
    }
    #[cfg(feature = "experiment-dev")]
    pub(crate) fn with_experiment_ca(
        mut self,
        root: reqwest::Certificate,
    ) -> Result<Self, TransportFailure> {
        self.client = Self::client_builder(&self.endpoint, &self.route, self.limits)?
            .tls_certs_only([root])
            .build()
            .map_err(|_| TransportFailure::InvalidConfiguration)?;
        Ok(self)
    }

    #[cfg(test)]
    pub(crate) fn with_test_root(
        mut self,
        root: reqwest::Certificate,
    ) -> Result<Self, TransportFailure> {
        self.client = Self::client_builder(&self.endpoint, &self.route, self.limits)?
            .tls_certs_merge([root])
            .build()
            .map_err(|_| TransportFailure::InvalidConfiguration)?;
        Ok(self)
    }
    pub fn new(
        approval: &RouteApproval,
        route: &RouteSnapshot,
        auth: AuthMode,
        revision: i64,
        limits: TransportLimits,
    ) -> Result<Self, TransportFailure> {
        Self::new_at_endpoint(
            approval,
            route,
            auth,
            revision,
            limits,
            ModelEndpoint::ChatCompletions,
        )
    }
    pub fn new_at_endpoint(
        approval: &RouteApproval,
        route: &RouteSnapshot,
        auth: AuthMode,
        revision: i64,
        limits: TransportLimits,
        endpoint: ModelEndpoint,
    ) -> Result<Self, TransportFailure> {
        approval
            .revalidate(route, auth, revision)
            .map_err(|_| TransportFailure::GateClosed)?;
        // Never silently drop requested auth. The authenticated constructor
        // loads a private lease after checking native metadata and approval.
        if auth != AuthMode::None {
            return Err(TransportFailure::GateClosed);
        }
        Self::build_at_endpoint(route, revision, limits, endpoint)
    }
    /// Native composition only. No secret argument or read-secret return value.
    /// The actor still owns execution/profile gates and the final dispatch permit.
    pub(crate) async fn authenticated_generation2_at_endpoint(
        store: &crate::generation2::Generation2Store,
        approval: &RouteApproval,
        route: &RouteSnapshot,
        reference: &DispatchCredentialRef,
        limits: TransportLimits,
        endpoint: ModelEndpoint,
    ) -> Result<Self, TransportFailure> {
        approval
            .revalidate(route, AuthMode::Bearer, reference.consent_revision)
            .map_err(|_| TransportFailure::GateClosed)?;
        let mut transport =
            Self::build_at_endpoint(route, reference.consent_revision, limits, endpoint)?;
        transport.credential = Some(
            store
                .dispatch_credential(reference, route)
                .await
                .map_err(|_| TransportFailure::CredentialUnavailable)?,
        );
        Ok(transport)
    }
    #[cfg(test)]
    fn build(
        route: &RouteSnapshot,
        consent_revision: i64,
        limits: TransportLimits,
    ) -> Result<Self, TransportFailure> {
        Self::build_at_endpoint(
            route,
            consent_revision,
            limits,
            ModelEndpoint::ChatCompletions,
        )
    }
    fn build_at_endpoint(
        route: &RouteSnapshot,
        consent_revision: i64,
        limits: TransportLimits,
        model_endpoint: ModelEndpoint,
    ) -> Result<Self, TransportFailure> {
        if limits.connect.is_zero()
            || limits.connect > Duration::from_secs(120)
            || limits.body_idle.is_zero()
            || limits.body_idle > Duration::from_secs(7200)
            || limits.total.is_zero()
            || limits.total > Duration::from_secs(7200)
            || limits.max_body == 0
            || limits.max_body > 2 * 1024 * 1024
        {
            return Err(TransportFailure::InvalidConfiguration);
        }
        let endpoint =
            url::Url::parse(&format!("{}/{}", route.base_url(), model_endpoint.suffix()))
                .map_err(|_| TransportFailure::InvalidConfiguration)?;
        let client = Self::client_builder(&endpoint, route, limits)?
            .build()
            .map_err(|_| TransportFailure::InvalidConfiguration)?;
        Ok(Self {
            client,
            endpoint,
            route: route.clone(),
            limits,
            credential: None,
            consent_revision,
            model_endpoint,
            generation_profile: None,
            dispatch_window: None,
            #[cfg(feature = "experiment-dev")]
            experiment_reservation: None,
            #[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
            test_wire: None,
        })
    }
    fn client_builder(
        endpoint: &url::Url,
        route: &RouteSnapshot,
        limits: TransportLimits,
    ) -> Result<reqwest::ClientBuilder, TransportFailure> {
        let host = endpoint
            .host_str()
            .ok_or(TransportFailure::InvalidConfiguration)?;
        Ok(reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .http1_only()
            .pool_max_idle_per_host(0)
            .tls_sslkeylogfile(false)
            .tls_sni(true)
            .tls_version_min(reqwest::tls::Version::TLS_1_2)
            .connect_timeout(limits.connect)
            // No read_timeout: it also covers headers wait. Body idle starts
            // only after headers arrive, under the separate total deadline.
            .resolve_to_addrs(host, route.addresses()))
    }
    pub(crate) async fn get_models<P: DispatchPermit>(
        self,
        cancel: &mut watch::Receiver<bool>,
        permit: &P,
    ) -> Result<TransportResponse, TransportError> {
        if self.model_endpoint != ModelEndpoint::Models {
            return Err(DispatchTrace::default().error(TransportFailure::InvalidConfiguration));
        }
        self.post_chat(&[], cancel, permit).await
    }
    /// Failure codes are sanitized diagnostics, never proof of no charge.
    /// After durable send intent, unresolved quantities must retain their hold.
    pub async fn post_chat<P: DispatchPermit>(
        self,
        body: &[u8],
        cancel: &mut watch::Receiver<bool>,
        permit: &P,
    ) -> Result<TransportResponse, TransportError> {
        self.post_chat_observed(body, cancel, permit, &IgnoreHeaders)
            .await
    }
    pub async fn post_chat_observed<P: DispatchPermit, H: HeaderObserver>(
        self,
        body: &[u8],
        cancel: &mut watch::Receiver<bool>,
        permit: &P,
        observer: &H,
    ) -> Result<TransportResponse, TransportError> {
        self.post_chat_with_start_check(body, cancel, permit, observer, &|| Ok(()), async {
            Ok(())
        })
        .await
    }

    pub(crate) async fn post_chat_with_start_check<
        P: DispatchPermit,
        H: HeaderObserver,
        G: Send,
        S,
    >(
        self,
        body: &[u8],
        cancel: &mut watch::Receiver<bool>,
        permit: &P,
        observer: &H,
        authorize_start: &(dyn Fn() -> Result<S, TransportFailure> + Sync),
        acquire_start_guard: impl Future<Output = Result<G, TransportFailure>> + Send,
    ) -> Result<TransportResponse, TransportError> {
        crate::profile::measure(
            crate::profile::Operation::LlmRequest,
            crate::profile::Ids::default(),
            async {
                let trace = DispatchTrace::default();
                if body.len() > 1024 * 1024 {
                    return Err(trace.error(TransportFailure::BodyTooLarge));
                }
                let mut wait = GenerationWait::default();
                let dispatch = async {
                    dispatch_permit::guard(
                        permit,
                        self.send_inner(
                            body,
                            &trace,
                            observer,
                            &mut wait,
                            authorize_start,
                            acquire_start_guard,
                        ),
                    )
                    .await
                    .map_err(|_| TransportFailure::DispatchInvalidated)?
                };
                let interruption = async {
                    match &self.dispatch_window {
                        Some(window) => {
                            DispatchWindow {
                                stop: window.stop.clone(),
                                deadline: window.deadline,
                            }
                            .interruption()
                            .await
                        }
                        None => std::future::pending().await,
                    }
                };
                let result = tokio::select! {
                    biased;
                    _ = cancel.wait_for(|cancelled|*cancelled) => Err(TransportFailure::Cancelled),
                    kind = interruption => Err(kind),
                    result = tokio::time::timeout(self.limits.total,dispatch) =>
                        result.unwrap_or(Err(TransportFailure::TotalTimeout)),
                };
                result.map_err(|kind| {
                    wait.finish(match kind {
                        TransportFailure::TotalTimeout => GenerationOutcome::TotalTimeout,
                        TransportFailure::Cancelled | TransportFailure::DispatchInvalidated => {
                            GenerationOutcome::Interrupted
                        }
                        _ => GenerationOutcome::Failed,
                    });
                    trace.error(kind)
                })
            },
        )
        .await
    }
    async fn start_wire<T, G: Send, S>(
        &self,
        trace: &DispatchTrace,
        wait: &mut GenerationWait,
        authorize_start: &(dyn Fn() -> Result<S, TransportFailure> + Sync),
        acquire_start_guard: impl Future<Output = Result<G, TransportFailure>> + Send,
        future: impl Future<Output = Result<T, TransportFailure>>,
    ) -> Result<T, TransportFailure> {
        let mut start_guard = Some(acquire_start_guard.await?);
        let mut wire = std::pin::pin!(future);
        let mut started = false;
        std::future::poll_fn(|cx| {
            if started {
                return wire.as_mut().poll(cx);
            }
            if let Some(ids) = self.generation_profile {
                wait.start(ids, self.limits.total);
            }
            // Hold the stop read guard through the first wire poll. Once
            // Stop returns, a request that has not started cannot begin.
            let _stop = if let Some(window) = &self.dispatch_window {
                let stop = window.stop.borrow();
                if *stop {
                    return Poll::Ready(Err(TransportFailure::Cancelled));
                }
                if Instant::now() >= window.deadline {
                    return Poll::Ready(Err(TransportFailure::TotalTimeout));
                }
                Some(stop)
            } else {
                None
            };
            // Keep synchronous authorization alive until the first poll
            // returns. It never covers waiting for headers or the body.
            let _authorization = authorize_start()?;
            trace.may_have_sent.store(true, Ordering::Release);
            started = true;
            let next = wire.as_mut().poll(cx);
            drop(start_guard.take());
            next
        })
        .await
    }

    async fn send_inner<H: HeaderObserver, G: Send, S>(
        &self,
        body: &[u8],
        trace: &DispatchTrace,
        observer: &H,
        wait: &mut GenerationWait,
        authorize_start: &(dyn Fn() -> Result<S, TransportFailure> + Sync),
        acquire_start_guard: impl Future<Output = Result<G, TransportFailure>> + Send,
    ) -> Result<TransportResponse, TransportFailure> {
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("transport-entry");
        #[cfg(feature = "experiment-dev")]
        match (&self.test_wire, &self.experiment_reservation) {
            (None, Some(reservation))
                if reservation.is_socket()
                    && reservation.expects_credential() == self.credential.is_some() => {}
            (Some(_), reservation) if reservation.as_ref().is_none_or(|r| !r.is_socket()) => {}
            _ => return Err(TransportFailure::GateClosed),
        }
        #[cfg(feature = "local-evaluation-fixture")]
        if self.test_wire.is_none() || self.credential.is_some() {
            return Err(TransportFailure::GateClosed);
        }
        if self
            .credential
            .as_ref()
            .is_some_and(|credential| credential.contains_echo(body))
        {
            return Err(TransportFailure::InputCredentialEcho);
        }
        let mut request = if self.model_endpoint == ModelEndpoint::Models {
            if !body.is_empty() {
                return Err(TransportFailure::InvalidConfiguration);
            }
            self.client.get(self.endpoint.clone())
        } else {
            self.client
                .post(self.endpoint.clone())
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body.to_vec())
        };
        if let Some(credential) = &self.credential {
            let header = credential
                .authorization(&self.route, self.consent_revision)
                .map_err(|_| TransportFailure::CredentialUnavailable)?;
            request = request.header(reqwest::header::AUTHORIZATION, header);
        }
        #[cfg(feature = "experiment-dev")]
        if let Some(reservation) = &self.experiment_reservation {
            Box::pin(reservation.before_wire(self.model_endpoint, &self.route, body))
                .await
                .map_err(|_| TransportFailure::GateClosed)?;
        }
        #[cfg(all(test, feature = "experiment-dev", windows))]
        tls_contract::reserved_test_boundary();
        #[cfg(test)]
        if let Some(wire) = &self.test_wire {
            wire.before_send().await;
        }
        #[cfg(any(test, feature = "experiment-dev", feature = "local-evaluation-fixture"))]
        if let Some(wire) = &self.test_wire {
            // Replace only raw I/O, after the same route and credential
            // authorization. Native claims, header persistence and parsing stay.
            let (status, bytes) = self
                .start_wire(trace, wait, authorize_start, acquire_start_guard, async {
                    #[cfg(all(test, feature = "experiment-dev", windows))]
                    crate::experiment::ir06::hit("fake-send");
                    wire.respond(self.model_endpoint, body)
                })
                .await?;
            #[cfg(test)]
            wire.before_response().await;
            #[cfg(all(test, feature = "experiment-dev", windows))]
            crate::experiment::ir06::hit("fake-receive");
            let delay = wire.response_delay();
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let status_code = reqwest::StatusCode::from_u16(status)
                .map_err(|_| TransportFailure::InvalidConfiguration)?;
            trace.header_status.store(status, Ordering::Release);
            observer
                .received(status)
                .await
                .map_err(|_| TransportFailure::ProgressPersistence)?;
            check_response_headers(status_code, Some(bytes.len() as u64), self.limits.max_body)?;
            return self.finish_response(status, bytes, wait);
        }

        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("socket-send");
        #[cfg(all(test, feature = "experiment-dev", windows))]
        if crate::experiment::ir06::worker() {
            return Err(TransportFailure::GateClosed);
        }
        let mut response = crate::profile::measure(
            crate::profile::Operation::HttpHeaders,
            crate::profile::Ids::default(),
            self.start_wire(trace, wait, authorize_start, acquire_start_guard, async {
                request.send().await.map_err(classify_send_failure)
            }),
        )
        .await?;
        trace
            .header_status
            .store(response.status().as_u16(), Ordering::Release);
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("socket-headers");
        let peer = response
            .remote_addr()
            .ok_or(TransportFailure::PeerMismatch)?;
        if !self
            .route
            .addresses()
            .iter()
            .any(|candidate| normalized_peer(*candidate) == normalized_peer(peer))
        {
            return Err(TransportFailure::PeerMismatch);
        }
        observer
            .received(response.status().as_u16())
            .await
            .map_err(|_| TransportFailure::ProgressPersistence)?;
        check_response_headers(
            response.status(),
            response.content_length(),
            self.limits.max_body,
        )?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        crate::profile::measure(
            crate::profile::Operation::HttpBody,
            crate::profile::Ids::default(),
            async {
                loop {
                    let next = tokio::time::timeout(self.limits.body_idle, response.chunk())
                        .await
                        .map_err(|_| TransportFailure::BodyIdleTimeout)?
                        .map_err(|_| TransportFailure::BodyRead)?;
                    let Some(next) = next else { break };
                    if next.len() > self.limits.max_body - bytes.len() {
                        return Err(TransportFailure::BodyTooLarge);
                    }
                    bytes.extend_from_slice(&next);
                }
                Ok::<_, TransportFailure>(())
            },
        )
        .await?;
        self.finish_response(status, bytes, wait)
    }

    fn finish_response(
        &self,
        status: u16,
        mut bytes: Vec<u8>,
        wait: &mut GenerationWait,
    ) -> Result<TransportResponse, TransportFailure> {
        wait.finish(if (200..300).contains(&status) {
            GenerationOutcome::Ok
        } else {
            GenerationOutcome::Failed
        });
        let official_responses = self.model_endpoint == ModelEndpoint::Responses
            && self.route.base_url() == "https://api.openai.com/v1";
        if self
            .credential
            .as_ref()
            .is_some_and(|credential| credential.contains_echo(&bytes))
        {
            let mut parsed = self.model_endpoint.parse_generation(&bytes);
            if let Ok(text) = &mut parsed.result {
                text.zeroize();
            }
            let redacted_usage = Some(RedactedUsage {
                resource_usage: self
                    .model_endpoint
                    .resource_usage(&bytes, official_responses),
                reported_fee_nano_usd: parsed.reported_fee_nano_usd,
                usage: parsed.usage,
                unsupported_billing: parsed.unsupported_billing,
                billing_rejection: parsed.billing_rejection,
            });
            bytes.zeroize();
            bytes.clear();
            return Ok(TransportResponse {
                status,
                body: bytes,
                redacted_usage,
                endpoint: self.model_endpoint,
                official_responses,
            });
        }
        Ok(TransportResponse {
            status,
            body: bytes,
            redacted_usage: None,
            endpoint: self.model_endpoint,
            official_responses,
        })
    }
}

fn normalized_peer(address: SocketAddr) -> SocketAddr {
    if let SocketAddr::V6(v6) = address {
        if v6.scope_id() == 0 {
            if let Some(mapped) = v6.ip().to_ipv4_mapped() {
                return SocketAddr::new(IpAddr::V4(mapped), v6.port());
            }
        }
    }
    address
}

#[cfg(all(test, windows))]
#[path = "../tests/support/tls_contract.rs"]
pub(crate) mod tls_contract;

#[cfg(test)]
struct CurrentPermit;
#[cfg(test)]
impl DispatchPermit for CurrentPermit {
    fn is_current(&self) -> bool {
        true
    }
    fn register_waker(&self, _: &std::task::Waker) {}
}

/// Bounds accept, reads, writes and coordination, dropping the fixture on timeout.
#[cfg(test)]
pub(crate) fn spawn_socket_fixture<T>(
    server: impl std::future::Future<Output = T> + Send + 'static,
) -> tokio::task::JoinHandle<T>
where
    T: Send + 'static,
{
    tokio::spawn(async move {
        tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .expect("loopback fixture exceeded its deadline")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use zeroize::Zeroizing;

    #[tokio::test]
    async fn request_setup_failures_remain_connect_failures() {
        struct RejectDns;
        impl reqwest::dns::Resolve for RejectDns {
            fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
                assert_eq!(name.as_str(), "transport-fixture.invalid");
                Box::pin(async {
                    Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into())
                })
            }
        }

        let client = reqwest::Client::builder()
            .no_proxy()
            .http1_only()
            .retry(reqwest::retry::never())
            .dns_resolver(std::sync::Arc::new(RejectDns))
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let dns = client
            .post("http://transport-fixture.invalid")
            .send()
            .await
            .unwrap_err();
        assert!(dns.is_dns());
        assert_eq!(classify_send_failure(dns), TransportFailure::Connect);

        // Keep the port bound without listening so nothing can accept the TCP request.
        let bound = tokio::net::TcpSocket::new_v4().unwrap();
        bound.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let refused = client
            .post(format!("http://{}", bound.local_addr().unwrap()))
            .send()
            .await
            .unwrap_err();
        assert!(refused.is_connect());
        assert_eq!(classify_send_failure(refused), TransportFailure::Connect);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut peer, _) = listener.accept().await.unwrap();
            let mut record_type = [0];
            peer.read_exact(&mut record_type).await.unwrap();
            assert_eq!(record_type, [22]); // TLS handshake record.
            peer.shutdown().await.unwrap();
        });
        let tls = client
            .post(format!("https://{address}"))
            .send()
            .await
            .unwrap_err();
        assert!(tls.is_connect());
        assert_eq!(classify_send_failure(tls), TransportFailure::Connect);
        tokio::time::timeout(Duration::from_secs(3), server)
            .await
            .unwrap()
            .unwrap();
    }

    struct FixtureReply {
        endpoint: ModelEndpoint,
        status: u16,
        body: Vec<u8>,
    }

    impl RawWire for FixtureReply {
        fn respond(
            &self,
            endpoint: ModelEndpoint,
            input: &[u8],
        ) -> Result<(u16, Vec<u8>), TransportFailure> {
            assert_eq!(endpoint, self.endpoint);
            assert_eq!(
                input,
                if endpoint == ModelEndpoint::Models {
                    &b""[..]
                } else {
                    &b"{}"[..]
                }
            );
            Ok((self.status, self.body.clone()))
        }
    }

    fn response_fixture(
        transport: PinnedTransport,
        reply: FixtureReply,
        socket_server: impl std::future::Future<Output = ()> + Send + 'static,
    ) -> (PinnedTransport, Option<tokio::task::JoinHandle<()>>) {
        if cfg!(feature = "experiment-dev") {
            // The response and credential contracts can exercise the supported
            // in-process wire in DEV. The normal build also checks HTTP framing.
            (transport.with_test_wire(std::sync::Arc::new(reply)), None)
        } else {
            (transport, Some(spawn_socket_fixture(socket_server)))
        }
    }

    async fn rejects_unreserved_socket(
        transport: PinnedTransport,
        listener: &TcpListener,
        cancel: &mut watch::Receiver<bool>,
    ) {
        let response = if transport.model_endpoint == ModelEndpoint::Models {
            transport.get_models(cancel, &CurrentPermit).await
        } else {
            transport.post_chat(b"{}", cancel, &CurrentPermit).await
        };
        assert!(
            matches!(
                response,
                Err(TransportError {
                    kind: TransportFailure::GateClosed,
                    evidence: RequestEvidence::NotDispatched,
                })
            ),
            "unreserved socket unexpectedly passed the DEV gate"
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(100), listener.accept())
                .await
                .is_err(),
            "unreserved socket reached the loopback fixture"
        );
    }

    #[cfg(feature = "experiment-dev")]
    #[tokio::test]
    async fn experiment_build_rejects_unreserved_socket_requests_at_every_endpoint() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let route = RouteSnapshot::new(
            &format!("http://fixture.invalid:{}/v1", address.port()),
            &[address],
            "offline-worker-test",
            None,
        )
        .unwrap();
        let limits = TransportLimits {
            connect: Duration::from_millis(100),
            body_idle: Duration::from_millis(100),
            total: Duration::from_millis(250),
            max_body: 1024,
        };
        let (_owner, mut cancel) = watch::channel(false);
        for endpoint in [
            ModelEndpoint::Models,
            ModelEndpoint::ChatCompletions,
            ModelEndpoint::Responses,
            ModelEndpoint::ResponseInputTokens,
        ] {
            let transport =
                PinnedTransport::build_at_endpoint(&route, 1, limits, endpoint).unwrap();
            rejects_unreserved_socket(transport, &listener, &mut cancel).await;
        }
    }
    #[tokio::test(start_paused = true)]
    async fn generation_profile_records_the_applied_deadline_and_wire_outcome() {
        use std::sync::{atomic::AtomicUsize, Arc};

        struct DelayedWire(AtomicUsize, u16);
        impl RawWire for DelayedWire {
            fn response_delay(&self) -> Duration {
                Duration::from_secs(150)
            }

            fn respond(
                &self,
                _: ModelEndpoint,
                _: &[u8],
            ) -> Result<(u16, Vec<u8>), TransportFailure> {
                self.0.fetch_add(1, Ordering::Relaxed);
                Ok((self.1, b"PRIVATE RESPONSE".to_vec()))
            }
        }

        for (seconds, stop, status, outcome) in [
            (120, false, 200, "totalTimeout"),
            (180, false, 200, "ok"),
            (500, false, 200, "ok"),
            (180, true, 200, "interrupted"),
            (180, false, 503, "failed"),
        ] {
            let execution = uuid::Uuid::new_v4().to_string();
            let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            let profile = crate::profile::ProfileRun::start(&dir, true).unwrap();
            let wire = Arc::new(DelayedWire(AtomicUsize::new(0), status));
            let route = RouteSnapshot::new(
                "http://fixture.invalid:8888/v1",
                &["127.0.0.1:8888".parse().unwrap()],
                "fixture",
                None,
            )
            .unwrap();
            let transport = PinnedTransport::build(
                &route,
                1,
                TransportLimits {
                    connect: Duration::from_secs(10),
                    body_idle: Duration::from_secs(30),
                    total: Duration::from_secs(seconds),
                    max_body: 1024,
                },
            )
            .unwrap()
            .with_test_wire(wire.clone())
            .with_generation_profile(&execution);
            let (sender, mut cancel) = watch::channel(false);
            if stop {
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(20)).await;
                    sender.send(true).unwrap();
                });
            }
            let start = tokio::time::Instant::now();
            let result = profile
                .profile()
                .measure(
                    crate::profile::Operation::LlmRequest,
                    crate::profile::Ids::execution(&execution),
                    transport.post_chat(b"PRIVATE PROMPT", &mut cancel, &CurrentPermit),
                )
                .await;
            if stop || seconds == 120 {
                assert!(matches!(result, Err(TransportError {
                    kind,
                    evidence: RequestEvidence::Unknown
                }) if kind == if stop { TransportFailure::Cancelled } else { TransportFailure::TotalTimeout }));
                assert_eq!(
                    start.elapsed(),
                    Duration::from_secs(if stop { 20 } else { 120 })
                );
            } else {
                assert!(matches!(result, Ok(response) if response.status == status));
                assert_eq!(start.elapsed(), Duration::from_secs(150));
            }
            assert_eq!(wire.0.load(Ordering::Relaxed), 1);
            profile.finish();
            let log = std::fs::read_to_string(dir.join("profile-0.jsonl")).unwrap();
            assert!(!log.contains("PRIVATE"));
            let rows: Vec<serde_json::Value> = log
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            let ends: Vec<_> = rows
                .iter()
                .filter(|row| row["event"] == "spanEnd")
                .collect();
            let waits: Vec<_> = ends
                .iter()
                .filter(|row| row["operation"] == "generationWait")
                .collect();
            assert_eq!(waits.len(), 1);
            let wait = waits[0];
            let transport = ends
                .iter()
                .find(|row| row["spanId"] == wait["parentSpanId"])
                .unwrap();
            assert_eq!(transport["operation"], "llmRequest");
            assert_eq!(wait["executionId"], execution);
            assert_eq!(wait["timeoutMs"], seconds * 1000);
            assert_eq!(wait["outcome"], outcome);
            let start = wait["startOffsetUs"].as_u64().unwrap();
            let end = wait["endOffsetUs"].as_u64().unwrap();
            assert_eq!(wait["durationUs"], end - start);
            assert!(start >= transport["startOffsetUs"].as_u64().unwrap());
            assert!(end <= transport["endOffsetUs"].as_u64().unwrap());
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn definition_capacity_provider_error_is_fixed_and_usage_stays_unknown() {
        for endpoint in [ModelEndpoint::ChatCompletions, ModelEndpoint::Responses] {
            for (code, expected) in [
                (
                    "context_length_exceeded",
                    ResultFailure::ContextLengthExceeded,
                ),
                ("invalid_request", ResultFailure::HttpStatus),
            ] {
                let response = TransportResponse {
                    status: 400, official_responses: false, redacted_usage: None, endpoint,
                    body: serde_json::to_vec(&serde_json::json!({"error":{"code":code,"message":"private context_length_exceeded"}})).unwrap(),
                }.into_resource_contract_for_request(90000);
                assert_eq!(response.result.unwrap_err(), expected);
                if let crate::resource_ledger::ResourceUsage::Normalized(usage) = response.usage {
                    assert_eq!(usage.total().unwrap(), None);
                }
            }
        }
    }
    #[test]
    fn response_format_is_native_bound_and_count_is_never_assistant_output() {
        let body = br#"{"object":"response.input_tokens","input_tokens":37}"#.to_vec();
        let count = TransportResponse {
            status: 200,
            body: body.clone(),
            official_responses: false,
            redacted_usage: None,
            endpoint: ModelEndpoint::ResponseInputTokens,
        };
        assert_eq!(count.into_input_count().unwrap().input_tokens(), 37);
        let count = TransportResponse {
            status: 200,
            body,
            official_responses: false,
            redacted_usage: None,
            endpoint: ModelEndpoint::ResponseInputTokens,
        };
        assert_eq!(
            count.into_contract().result,
            Err(ResultFailure::Unsupported)
        );
        let wrong = TransportResponse {
            status: 200,
            body: br#"{"object":"response.input_tokens","input_tokens":37}"#.to_vec(),
            official_responses: false,
            redacted_usage: None,
            endpoint: ModelEndpoint::Responses,
        };
        assert!(matches!(
            wrong.into_input_count(),
            Err(ResultFailure::Unsupported)
        ));
        let failed = TransportResponse {
            status: 503,
            body: br#"{"object":"response.input_tokens","input_tokens":37}"#.to_vec(),
            official_responses: false,
            redacted_usage: None,
            endpoint: ModelEndpoint::ResponseInputTokens,
        };
        assert!(matches!(
            failed.into_input_count(),
            Err(ResultFailure::HttpStatus)
        ));
    }

    #[test]
    fn model_endpoint_paths_are_closed_and_preserve_the_approved_base() {
        let route = RouteSnapshot::new(
            "http://does-not-resolve.invalid:8888/v1",
            &["127.0.0.1:8888".parse().unwrap()],
            "loopback-fixture",
            None,
        )
        .unwrap();
        let limits = TransportLimits {
            connect: Duration::from_secs(1),
            body_idle: Duration::from_secs(1),
            total: Duration::from_secs(3),
            max_body: 2048,
        };
        for (endpoint, suffix) in [
            (ModelEndpoint::Models, "models"),
            (ModelEndpoint::ChatCompletions, "chat/completions"),
            (ModelEndpoint::Responses, "responses"),
            (ModelEndpoint::ResponseInputTokens, "responses/input_tokens"),
        ] {
            let transport =
                PinnedTransport::build_at_endpoint(&route, 2, limits, endpoint).unwrap();
            assert_eq!(
                transport.endpoint.as_str(),
                format!("http://does-not-resolve.invalid:8888/v1/{suffix}")
            );
        }
    }

    fn dummy_authenticated(address: SocketAddr) -> PinnedTransport {
        dummy_authenticated_at(address, ModelEndpoint::ChatCompletions)
    }

    #[tokio::test]
    async fn models_get_sends_no_body_and_never_follows_redirects_or_publishes_secret_echo() {
        for (status, body) in [
            (
                200,
                r#"{"data":[{"id":"fixture","max_model_len":8192,"max_output_tokens":1024}]}"#,
            ),
            (200, r#"{"data":[{"id":"\u0044UMMY-AUTH-KEY"}]}"#),
            (302, r#"{"data":[{"id":"redirected"}]}"#),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let reply = FixtureReply {
                endpoint: ModelEndpoint::Models,
                status,
                body: body.as_bytes().to_vec(),
            };
            let (transport, server) = response_fixture(
                dummy_authenticated_at(address, reply.endpoint),
                reply,
                async move {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    let mut block = [0; 1024];
                    while !request.windows(4).any(|part| part == b"\r\n\r\n") {
                        let n = socket.read(&mut block).await.unwrap();
                        assert!(n > 0);
                        request.extend_from_slice(&block[..n]);
                    }
                    let text = String::from_utf8(request).unwrap();
                    assert!(text.starts_with("GET /v1/models HTTP/1.1\r\n"));
                    assert!(text.ends_with("\r\n\r\n"));
                    assert!(!text
                        .to_lowercase()
                        .contains("content-type: application/json"));
                    socket.write_all(format!("HTTP/1.1 {status} OK\r\nLocation: http://127.0.0.1:{}/forbidden\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",address.port(),body.len()).as_bytes()).await.unwrap();
                    assert!(
                        tokio::time::timeout(Duration::from_millis(100), listener.accept())
                            .await
                            .is_err()
                    );
                },
            );
            let (_sender, mut cancel) = watch::channel(false);
            let response = transport.get_models(&mut cancel, &CurrentPermit).await;
            if status == 200 && !body.contains("KEY") {
                let models = response.unwrap().into_models().unwrap();
                assert_eq!(models[0].id, "fixture");
                assert_eq!(models[0].context_limit, Some(8192));
            } else {
                assert!(response.is_err() || response.unwrap().into_models().is_err());
            }
            if let Some(server) = server {
                server.await.unwrap();
            }
        }
    }
    fn dummy_authenticated_at(address: SocketAddr, endpoint: ModelEndpoint) -> PinnedTransport {
        let route = RouteSnapshot::new(
            &format!("http://does-not-resolve.invalid:{}/v1", address.port()),
            &[address],
            "loopback-fixture",
            None,
        )
        .unwrap();
        let limits = TransportLimits {
            connect: Duration::from_secs(1),
            body_idle: Duration::from_secs(1),
            total: Duration::from_secs(3),
            max_body: 2048,
        };
        let mut transport = PinnedTransport::build_at_endpoint(&route, 2, limits, endpoint)
            .unwrap_or_else(|_| panic!("fixture transport rejected"));
        transport.credential = Some(
            CredentialLease::new(Zeroizing::new("DUMMY-AUTH-KEY".into()), route, 2)
                .unwrap_or_else(|_| panic!("fixture lease rejected")),
        );
        transport
    }

    #[tokio::test]
    async fn response_and_count_paths_keep_auth_echo_and_usage_boundaries() {
        for (endpoint, body) in [
            (
                ModelEndpoint::Responses,
                r#"{"status":"completed","output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"DUMMY-AUTH-KEY"}]}],"usage":{"input_tokens":7,"output_tokens":2,"total_tokens":9}}"#,
            ),
            (
                ModelEndpoint::ResponseInputTokens,
                r#"{"object":"response.input_tokens","input_tokens":7,"extra":"\u0044UMMY-AUTH-KEY"}"#,
            ),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let reply = FixtureReply {
                endpoint,
                status: 200,
                body: body.as_bytes().to_vec(),
            };
            let (transport, server) = response_fixture(
                dummy_authenticated_at(address, endpoint),
                reply,
                async move {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    let mut block = [0; 1024];
                    while !request.windows(4).any(|part| part == b"\r\n\r\n") {
                        let n = socket.read(&mut block).await.unwrap();
                        assert!(n > 0);
                        request.extend_from_slice(&block[..n]);
                        assert!(request.len() < 4096);
                    }
                    let request = String::from_utf8(request).unwrap();
                    assert!(request
                        .starts_with(&format!("POST /v1/{} HTTP/1.1\r\n", endpoint.suffix())));
                    assert!(request
                        .to_ascii_lowercase()
                        .contains("authorization: bearer dummy-auth-key"));
                    socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
                },
            );
            let (_send, mut cancel) = watch::channel(false);
            let response = transport
                .post_chat(b"{}", &mut cancel, &CurrentPermit)
                .await
                .unwrap();
            assert!(response.body.is_empty());
            if endpoint == ModelEndpoint::ResponseInputTokens {
                assert!(matches!(
                    response.into_input_count(),
                    Err(ResultFailure::CredentialEcho)
                ));
            } else {
                let parsed = response.into_contract();
                assert_eq!(parsed.result, Err(ResultFailure::CredentialEcho));
                assert!(
                    matches!(parsed.usage,UsageEvidence::Complete(usage) if usage.total_tokens()==Ok(9))
                );
            }
            if let Some(server) = server {
                server.await.unwrap();
            }
        }
    }

    #[tokio::test]
    async fn authenticated_wire_echoes_are_removed_but_known_usage_survives() {
        for content in [
            "DUMMY-AUTH-KEY",
            r"\u0044UMMY-AUTH-KEY",
            r#"{\"reason\":\"\\u0044UMMY-AUTH-KEY\"}"#,
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let body = format!(
                r#"{{"choices":[{{"index":0,"message":{{"role":"assistant","content":"{content}"}},"finish_reason":"stop"}}],"usage":{{"prompt_tokens":1,"completion_tokens":1}}}}"#
            );
            let reply = FixtureReply {
                endpoint: ModelEndpoint::ChatCompletions,
                status: 200,
                body: body.as_bytes().to_vec(),
            };
            let (transport, server) = response_fixture(
                dummy_authenticated(address),
                reply,
                async move {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    let mut block = [0; 1024];
                    while !request.windows(4).any(|part| part == b"\r\n\r\n") {
                        let n = socket.read(&mut block).await.unwrap();
                        assert!(n > 0);
                        request.extend_from_slice(&block[..n]);
                        assert!(request.len() < 4096);
                    }
                    let request = String::from_utf8(request).unwrap();
                    assert!(request
                        .to_ascii_lowercase()
                        .contains("authorization: bearer dummy-auth-key"));
                    socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
                },
            );
            let (_send, mut cancel) = watch::channel(false);
            let response = transport
                .post_chat(b"{}", &mut cancel, &CurrentPermit)
                .await
                .unwrap_or_else(|e| panic!("{e:?}"));
            assert_eq!(response.status, 200);
            assert!(response.body.is_empty());
            let parsed = response.into_contract();
            assert_eq!(parsed.result, Err(ResultFailure::CredentialEcho));
            assert!(
                matches!(parsed.usage,UsageEvidence::Complete(usage) if usage.total_tokens()==Ok(2))
            );
            if let Some(server) = server {
                server.await.unwrap();
            }
        }
    }

    #[tokio::test]
    async fn escaped_secret_in_the_input_is_rejected_before_connecting() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (_send, mut cancel) = watch::channel(false);
        let mut transport = dummy_authenticated(listener.local_addr().unwrap());
        if cfg!(feature = "experiment-dev") {
            // FixtureReply rejects a request body other than "{}". The
            // credential guard must short-circuit before reaching the wire.
            transport = transport.with_test_wire(std::sync::Arc::new(FixtureReply {
                endpoint: ModelEndpoint::ChatCompletions,
                status: 200,
                body: Vec::new(),
            }));
        }
        let result = transport
            .post_chat(
                br#"{"text":"\u0044UMMY-AUTH-KEY"}"#,
                &mut cancel,
                &CurrentPermit,
            )
            .await;
        assert!(matches!(
            result,
            Err(TransportError {
                kind: TransportFailure::InputCredentialEcho,
                evidence: RequestEvidence::NotDispatched
            })
        ));
        assert!(
            tokio::time::timeout(Duration::from_millis(100), listener.accept())
                .await
                .is_err()
        );
    }

    #[test]
    fn chat_resource_response_preserves_output_and_optional_token_usage() {
        let base = serde_json::json!({
            "choices": [{"index": 0, "finish_reason": "stop", "message": {"role": "assistant", "content": "hello"}}]
        });
        for (usage, expected) in [
            (None, None),
            (Some(serde_json::json!({"total_tokens": 15})), Some(15)),
            (
                Some(serde_json::json!({
                    "prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15,
                    "prompt_tokens_details": {"cached_tokens": 8},
                    "completion_tokens_details": {"reasoning_tokens": 4}
                })),
                Some(15),
            ),
        ] {
            let mut body = base.clone();
            if let Some(usage) = usage {
                body["usage"] = usage;
            }
            let response = TransportResponse {
                status: 200,
                body: serde_json::to_vec(&body).unwrap(),
                official_responses: false,
                redacted_usage: None,
                endpoint: ModelEndpoint::ChatCompletions,
            };
            let parsed = response.into_resource_contract();
            assert_eq!(parsed.result.as_deref(), Ok("hello"));
            let crate::resource_ledger::ResourceUsage::Normalized(usage) = parsed.usage else {
                panic!("usage should be normalized");
            };
            assert_eq!(usage.total().unwrap(), expected);
        }
    }

    #[test]
    fn complete_compatible_turn_estimates_missing_usage_from_the_observed_text() {
        use mederium_domain::resources::usage::{Quantity, Source};
        let make = |status| {
            TransportResponse {
            status,
            body: br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"abcdefgh"},"finish_reason":"stop"}]}"#.to_vec(),
            official_responses: false,
            redacted_usage: None,
            endpoint: ModelEndpoint::ChatCompletions,
        }
        };
        let resource = make(200).into_resource_contract_for_request(40);
        let crate::resource_ledger::ResourceUsage::Normalized(usage) = resource.usage else {
            panic!("missing reported usage should be estimated");
        };
        assert_eq!(usage.total().unwrap(), Some(12));
        assert!(matches!(
            usage.output(),
            Quantity::Known {
                tokens: 2,
                source: Source::ConservativeEstimate
            }
        ));
        let resource = make(503).into_resource_contract_for_request(40);
        let crate::resource_ledger::ResourceUsage::Normalized(usage) = resource.usage else {
            panic!("missing output remains unknown");
        };
        assert_eq!(usage.output(), Quantity::Unknown);
        assert_eq!(usage.total().unwrap(), None);
    }
    #[cfg(feature = "decision-measurement")]
    #[tokio::test]
    async fn offline_decision_measurement_matches_compatible_responses_fake() {
        use crate::resource_decision_contract::validate_native_decision;
        use mederium_domain::resources::activity::{Activity, ActivityKind};
        use serde_json::{json, Value};

        const MARKER: &str = "PRIVATE_SYNTHETIC_ECHO_SENTINEL";
        let activity = Activity::new(MARKER.into(), ActivityKind::Normal).unwrap();
        let metadata = json!({
            "http_status": 200, "max_output_tokens": 13, "reasoning_mode": "default",
            "current_activity":{"text":MARKER,"kind":"NORMAL"}
        });
        let route = RouteSnapshot::new(
            "https://fixture.invalid/v1",
            &["127.0.0.1:443".parse().unwrap()],
            "offline",
            None,
        )
        .unwrap();
        let limits = TransportLimits {
            connect: Duration::from_secs(1),
            body_idle: Duration::from_secs(1),
            total: Duration::from_secs(2),
            max_body: 1024,
        };
        let decision = |text, kind| {
            json!({
                "wantsToSpeak":true,"speakingDesire":30,"reason":MARKER,
                "currentActivity":text,"activityKind":kind
            })
            .to_string()
        };
        for (text, extraction, decision_result, detail) in [
            (
                Some(decision("new action", "NORMAL")),
                "accepted",
                Some("accepted"),
                None,
            ),
            (
                Some(decision(MARKER, "NORMAL")),
                "accepted",
                Some("accepted"),
                None,
            ),
            (
                Some(decision(MARKER, "REST")),
                "accepted",
                Some("decision_contract"),
                Some("ActivityKindOnlyChange"),
            ),
            (
                Some("{".to_owned()),
                "accepted",
                Some("decision_contract"),
                Some("InvalidJson"),
            ),
            (None, "empty", None, None),
        ] {
            let body = serde_json::to_vec(&json!({"status":"completed",
                "output":[{"type":"message","role":"assistant","status":"completed",
                            "content":[{"type":"output_text","text":text}]}],
                "usage":{"input_tokens":10,"output_tokens":3,"total_tokens":13,
                         "input_tokens_details":{"cached_tokens":8}}
            }))
            .unwrap();
            let wire = FixtureReply {
                endpoint: ModelEndpoint::Responses,
                status: 200,
                body: body.clone(),
            };
            let transport =
                PinnedTransport::build_at_endpoint(&route, 1, limits, ModelEndpoint::Responses)
                    .unwrap()
                    .with_test_wire(std::sync::Arc::new(wire));
            let (_owner, mut cancel) = watch::channel(false);
            let response = transport
                .post_chat(b"{}", &mut cancel, &CurrentPermit)
                .await
                .unwrap();
            let product = response.resource_contract_for_request(200, Some((13, false)));
            let product_decision = match product.result {
                Ok(text) => Some(validate_native_decision(&text, Some(&activity))),
                Err(error) => {
                    assert_eq!(error, ResultFailure::Empty);
                    None
                }
            };
            let crate::resource_ledger::ResourceUsage::Normalized(usage) = product.usage else {
                panic!("expected reported usage from fake");
            };
            let mut frame = serde_json::to_vec(&metadata).unwrap();
            frame.push(b'\n');
            frame.extend(body);
            let measured = crate::decision_measurement::inspect(frame.as_slice()).unwrap();
            let output = serde_json::to_string(&measured).unwrap();
            assert!(!output.contains(MARKER));
            let measured: Value = serde_json::from_str(&output).unwrap();
            assert_eq!(measured["extraction"], extraction);
            assert_eq!(measured["decision"]["result"].as_str(), decision_result);
            match (product_decision, decision_result) {
                (None, None) => assert!(measured["decision"].is_null()),
                (Some(Ok(_)), Some("accepted")) => {}
                (
                    Some(Err(ResultFailure::DecisionContract(observed))),
                    Some("decision_contract"),
                ) => {
                    assert_eq!(measured["decision"]["detail"], json!(observed));
                    assert_eq!(measured["decision"]["detail"]["code"].as_str(), detail);
                }
                _ => panic!("product and measurement disagree"),
            }
            assert_eq!(
                measured["usage"]["cached_input"],
                json!(usage.reported().unwrap().cached_input())
            );
        }
    }

    #[cfg(feature = "decision-measurement")]
    #[tokio::test]
    async fn offline_measurement_matches_native_receive_and_reasoning_order() {
        use crate::resource_decision_contract::validate_native_decision;
        use crate::resource_model::ReasoningMode;
        use crate::resource_response::validate_reported_reasoning;
        use serde_json::{json, Value};

        const MARKER: &str = "PRIVATE_SYNTHETIC_ECHO_SENTINEL";
        let route = RouteSnapshot::new(
            "https://fixture.invalid/v1",
            &["127.0.0.1:443".parse().unwrap()],
            "offline",
            None,
        )
        .unwrap();
        let limits = TransportLimits {
            connect: Duration::from_secs(1),
            body_idle: Duration::from_secs(1),
            total: Duration::from_secs(2),
            max_body: NATIVE_RESPONSE_BODY_LIMIT,
        };
        let cap = NATIVE_RESPONSE_BODY_LIMIT;
        let modes = [ReasoningMode::Default, ReasoningMode::NonReasoning];
        let reasoning = modes.into_iter().flat_map(|mode| {
            [None, Some(0), Some(1)]
                .into_iter()
                .map(move |count| (200, None, mode, count))
        });
        let boundaries = [
            (429, Some(cap - 1)),
            (429, Some(cap)),
            (429, Some(cap + 1)),
            (429, Some(1_100_422)),
            (302, Some(cap + 1)),
        ]
        .into_iter()
        .map(|(status, size)| (status, size, ReasoningMode::NonReasoning, Some(1)));
        for (status, size, mode, count) in reasoning.chain(boundaries) {
            let decision = json!({"wantsToSpeak":true,"speakingDesire":30,"reason":MARKER,
                                  "currentActivity":null,"activityKind":null});
            let mut usage = json!({"input_tokens":10,"output_tokens":3,"total_tokens":13,
                                   "input_tokens_details":{"cached_tokens":8}});
            if let Some(count) = count {
                usage["output_tokens_details"] = json!({"reasoning_tokens": count});
            }
            let mut body = serde_json::to_vec(&json!({
                "status":"completed",
                "output":[{"type":"message","role":"assistant","status":"completed",
                            "content":[{"type":"output_text","text":decision.to_string()}]}],
                "usage":usage
            }))
            .unwrap();
            if let Some(size) = size {
                body.resize(size, b' ');
            }
            let wire = FixtureReply {
                endpoint: ModelEndpoint::Responses,
                status,
                body: body.clone(),
            };
            let transport =
                PinnedTransport::build_at_endpoint(&route, 1, limits, ModelEndpoint::Responses)
                    .unwrap()
                    .with_test_wire(std::sync::Arc::new(wire));
            let (_owner, mut cancel) = watch::channel(false);
            let product = transport
                .post_chat(b"{}", &mut cancel, &CurrentPermit)
                .await;
            let mut frame = serde_json::to_vec(&json!({
                "http_status":status,"max_output_tokens":13,"current_activity":null,"reasoning_mode":mode,
            })).unwrap();
            frame.push(b'\n');
            frame.extend(body);
            let report = serde_json::to_string(
                &crate::decision_measurement::inspect(frame.as_slice()).unwrap(),
            )
            .unwrap();
            assert!(!report.contains(MARKER));
            let measured: Value = serde_json::from_str(&report).unwrap();
            match product {
                Err(error) => {
                    let expected = match error.kind {
                        TransportFailure::BodyTooLarge => "body_too_large",
                        TransportFailure::Redirect => "redirect",
                        _ => panic!("unexpected Fake transport failure"),
                    };
                    assert_eq!(measured["transport"], expected);
                    assert!(measured["extraction"].is_null());
                    assert!(measured["decision"].is_null());
                    assert_eq!(measured["usage"]["state"], "unavailable");
                }
                Ok(response) => {
                    let parsed = response.resource_contract_for_request(200, Some((13, false)));
                    let usage = parsed.usage;
                    assert_eq!(measured["transport"], "accepted");
                    if status == 429 {
                        assert!(matches!(parsed.result, Err(ResultFailure::HttpStatus)));
                        assert_eq!(measured["extraction"], "http_status");
                        assert!(measured["decision"].is_null());
                    } else {
                        let text = parsed.result.unwrap();
                        let result =
                            validate_reported_reasoning(mode == ReasoningMode::NonReasoning, usage)
                                .and_then(|()| validate_native_decision(&text, None));
                        let expected = if mode == ReasoningMode::NonReasoning && count == Some(1) {
                            assert!(matches!(result, Err(ResultFailure::Unsupported)));
                            "unsupported"
                        } else {
                            assert!(result.is_ok());
                            "accepted"
                        };
                        assert_eq!(measured["extraction"], "accepted");
                        assert_eq!(measured["decision"]["result"], expected);
                    }
                    assert_eq!(measured["usage"]["reasoning_output"], json!(count));
                    assert_eq!(measured["usage"]["cached_input"], 8);
                }
            }
        }
    }

    #[test]
    fn resource_contract_preserves_token_facts_after_http_or_secret_rejection() {
        let body=br#"{"status":"completed","output":[],"usage":{"input_tokens":10,"output_tokens":5,"total_tokens":15,"cost":999}}"#;
        let resource_usage = crate::resource_response::parse_resource_usage(body);
        for redacted in [false, true] {
            let response = TransportResponse {
                status: 401,
                body: if redacted { vec![] } else { body.to_vec() },
                endpoint: ModelEndpoint::Responses,
                official_responses: false,
                redacted_usage: if redacted {
                    Some(RedactedUsage {
                        reported_fee_nano_usd: None,
                        usage: UsageEvidence::Missing,
                        unsupported_billing: false,
                        billing_rejection: Default::default(),
                        resource_usage,
                    })
                } else {
                    None
                },
            };
            let parsed = response.into_resource_contract();
            assert_eq!(
                parsed.result,
                Err(if redacted {
                    ResultFailure::CredentialEcho
                } else {
                    ResultFailure::HttpStatus
                })
            );
            let crate::resource_ledger::ResourceUsage::Normalized(usage) = parsed.usage else {
                panic!("known numeric report survives")
            };
            assert_eq!(usage.total().unwrap(), Some(15));
        }
    }
    #[test]
    fn http_failure_preserves_usage_without_publishing_the_body() {
        let response = TransportResponse {
            status: 503,
            body: br#"{"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#.to_vec(),
            official_responses: false,
            redacted_usage: None,
            endpoint: ModelEndpoint::ChatCompletions,
        };
        let parsed = response.into_contract();
        assert_eq!(parsed.result, Err(ResultFailure::HttpStatus));
        assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
    }

    #[tokio::test]
    async fn invalidated_dispatch_does_not_connect_or_resume_a_pending_read() {
        use crate::dispatch_permit::PermitSignal;
        struct PendingHeaders(std::sync::Arc<tokio::sync::Notify>);
        impl HeaderObserver for PendingHeaders {
            async fn received(&self, _: u16) -> Result<(), HeaderObservationFailure> {
                self.0.notify_one();
                if cfg!(feature = "experiment-dev") {
                    // Hold after header evidence, with no real TCP stream.
                    std::future::pending::<()>().await;
                }
                Ok(())
            }
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let signal = std::sync::Arc::new(PermitSignal::new());
        signal.activate();
        let permit = signal.permit();
        signal.invalidate();
        let (_send, mut cancel) = watch::channel(false);
        let result = dummy_authenticated(listener.local_addr().unwrap())
            .post_chat(b"{}", &mut cancel, &permit)
            .await;
        assert!(matches!(
            result,
            Err(TransportError {
                kind: TransportFailure::DispatchInvalidated,
                evidence: RequestEvidence::NotDispatched
            })
        ));
        assert!(
            tokio::time::timeout(Duration::from_millis(100), listener.accept())
                .await
                .is_err()
        );

        let address = listener.local_addr().unwrap();
        let reply = FixtureReply {
            endpoint: ModelEndpoint::ChatCompletions,
            status: 200,
            body: b"x".to_vec(),
        };
        let (transport, server) =
            response_fixture(dummy_authenticated(address), reply, async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                let _ = stream.read(&mut request).await;
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nx")
                    .await
                    .unwrap();
                tokio::time::sleep(Duration::from_millis(500)).await;
            });
        let permit = signal.permit();
        let changed = signal.clone();
        let received = std::sync::Arc::new(tokio::sync::Notify::new());
        let observer = PendingHeaders(received.clone());
        let invalidate = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(2), received.notified())
                .await
                .expect("invalidating fixture never saw response headers");
            changed.invalidate();
        });
        let result = transport
            .post_chat_observed(b"{}", &mut cancel, &permit, &observer)
            .await;
        assert!(matches!(
            result,
            Err(TransportError {
                kind: TransportFailure::DispatchInvalidated,
                evidence: RequestEvidence::ResponseHeaders { status: 200 }
            })
        ));
        invalidate.await.unwrap();
        if let Some(server) = server {
            server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn request_evidence_survives_a_body_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mut transport = dummy_authenticated(address);
        let (_send, mut cancel) = watch::channel(false);
        if cfg!(feature = "experiment-dev") {
            // DEV's actual body stall is exercised with a signed HTTPS
            // reservation by experiment_r10_scoped_https_reserves_before_the_only_loopback_request.
            rejects_unreserved_socket(transport, &listener, &mut cancel).await;
            return;
        }
        let server = spawn_socket_fixture(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request).await;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nx")
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(400)).await;
        });
        transport.limits.body_idle = Duration::from_millis(50);
        match transport
            .post_chat(b"{}", &mut cancel, &CurrentPermit)
            .await
        {
            Ok(_) => panic!("stalled fixture unexpectedly succeeded"),
            Err(error) => assert_eq!(
                error.evidence,
                RequestEvidence::ResponseHeaders { status: 200 }
            ),
        }
        server.await.unwrap();
    }

    #[tokio::test]
    async fn verified_headers_are_observed_before_waiting_for_the_body() {
        struct Observer(std::sync::Arc<AtomicU16>);
        impl HeaderObserver for Observer {
            async fn received(&self, status: u16) -> Result<(), HeaderObservationFailure> {
                self.0.store(status, Ordering::Release);
                if cfg!(feature = "experiment-dev") {
                    std::future::pending::<()>().await;
                }
                Ok(())
            }
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let reply = FixtureReply {
            endpoint: ModelEndpoint::ChatCompletions,
            status: 200,
            body: b"x".to_vec(),
        };
        let (transport, server) =
            response_fixture(dummy_authenticated(address), reply, async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut input = [0; 4096];
                let _ = stream.read(&mut input).await;
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nx")
                    .await
                    .unwrap();
                tokio::time::sleep(Duration::from_millis(500)).await;
            });
        let status = std::sync::Arc::new(AtomicU16::new(0));
        let observer = Observer(status.clone());
        let (cancel_sender, mut cancel) = watch::channel(false);
        let waiting = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(1), async {
                while status.load(Ordering::Acquire) != 200 {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            cancel_sender.send(true).unwrap();
        });
        let result = transport
            .post_chat_observed(b"{}", &mut cancel, &CurrentPermit, &observer)
            .await;
        assert!(matches!(
            result,
            Err(TransportError {
                kind: TransportFailure::Cancelled,
                evidence: RequestEvidence::ResponseHeaders { status: 200 }
            })
        ));
        waiting.await.unwrap();
        if let Some(server) = server {
            server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn header_persistence_failure_stops_the_body_without_losing_header_evidence() {
        struct FailingObserver;
        impl HeaderObserver for FailingObserver {
            async fn received(&self, _: u16) -> Result<(), HeaderObservationFailure> {
                Err(HeaderObservationFailure)
            }
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let reply = FixtureReply {
            endpoint: ModelEndpoint::ChatCompletions,
            status: 200,
            body: b"x".to_vec(),
        };
        let (transport, server) =
            response_fixture(dummy_authenticated(address), reply, async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut input = [0; 4096];
                let _ = stream.read(&mut input).await;
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nx")
                    .await
                    .unwrap();
                tokio::time::sleep(Duration::from_millis(100)).await;
            });
        let (_sender, mut cancel) = watch::channel(false);
        let result = transport
            .post_chat_observed(b"{}", &mut cancel, &CurrentPermit, &FailingObserver)
            .await;
        assert!(matches!(
            result,
            Err(TransportError {
                kind: TransportFailure::ProgressPersistence,
                evidence: RequestEvidence::ResponseHeaders { status: 200 }
            })
        ));
        if let Some(server) = server {
            server.await.unwrap();
        }
    }
}

#[cfg(test)]
mod official_usage_settlement_tests {
    use super::*;

    #[test]
    fn official_cache_write_is_known_and_imperfect_reports_cannot_be_estimated() {
        use crate::resource_ledger::ResourceUsage;
        let make = |details: serde_json::Value, expected_total: i64| TransportResponse {
            status: 200,
            body: serde_json::to_vec(&serde_json::json!({
                "status":"completed",
                "output":[{"type":"message","role":"assistant","status":"completed",
                    "content":[{"type":"output_text","text":"valid body"}]}],
                "usage":{"input_tokens":1800,"output_tokens":150,"total_tokens":expected_total,
                    "input_tokens_details":details,"output_tokens_details":{"reasoning_tokens":20}}
            }))
            .unwrap(),
            redacted_usage: None,
            endpoint: ModelEndpoint::Responses,
            official_responses: true,
        };
        let complete = serde_json::json!({"cached_tokens":200,"cache_write_tokens":1024,
            "cache_write_tokens_details":{"ttl_30m_tokens":724,"ttl_12h_tokens":300}});
        for details in [
            complete.clone(),
            serde_json::json!({"cached_tokens":200,"cache_write_tokens":1024}),
        ] {
            let ResourceUsage::Normalized(known) =
                make(details, 1950).into_resource_contract().usage
            else {
                panic!("expected validated usage")
            };
            assert_eq!(known.total().unwrap(), Some(1950));
        }
        let unknown = serde_json::json!({"cached_tokens":200,"cache_write_tokens":1024,
            "cache_write_tokens_details":{"ttl_30m_tokens":1024}});
        let outcome = make(unknown, 1950).into_resource_contract_for_request(20);
        assert!(outcome.result.is_ok());
        let ResourceUsage::Normalized(unknown) = outcome.usage else {
            panic!("expected unknown")
        };
        assert_eq!(unknown.total().unwrap(), None);
        assert!(matches!(
            make(complete, 1951)
                .into_resource_contract_for_request(20)
                .usage,
            ResourceUsage::Invalid
        ));
    }
}
