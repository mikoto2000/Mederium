//! Native bounded HTTP. No raw errors or generic HTTP IPC.
use crate::{
    credential_commands::DispatchCredentialRef,
    credential_lease::CredentialLease,
    dispatch_permit::{self, DispatchPermit},
    response_contract::{parse_chat_response, ParsedResponse, ResultFailure, UsageEvidence},
    route_policy::{AuthMode, RouteApproval, RouteSnapshot},
    storage::SqliteStore,
};
use std::{
    net::{IpAddr, SocketAddr},
    sync::atomic::{AtomicBool, AtomicU16, Ordering},
    time::Duration,
};
use tokio::sync::watch;
use zeroize::Zeroize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportFailure {
    GateClosed,
    InvalidConfiguration,
    Connect,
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
pub struct TransportResponse {
    pub status: u16,
    pub body: Vec<u8>,
    redacted_usage: Option<RedactedUsage>,
}
struct RedactedUsage {
    usage: UsageEvidence,
    unsupported_billing: bool,
}
impl TransportResponse {
    /// One native contract for valid output, HTTP failures and secret echoes.
    /// Verified numeric usage survives output rejection; no echoed text does.
    pub fn into_contract(self) -> ParsedResponse {
        if let Some(evidence) = self.redacted_usage {
            return ParsedResponse {
                result: Err(ResultFailure::CredentialEcho),
                usage: evidence.usage,
                unsupported_billing: evidence.unsupported_billing,
            };
        }
        let mut parsed = parse_chat_response(&self.body);
        if !(200..300).contains(&self.status) {
            parsed.result = Err(ResultFailure::HttpStatus);
        }
        parsed
    }
}
/// One use only. The actor must reobserve the approved network and guard before
/// construction and cancel on power/network changes. This is not an execution
/// retry API and is never exposed through a generic HTTP command.
pub struct PinnedTransport {
    client: reqwest::Client,
    endpoint: url::Url,
    route: RouteSnapshot,
    limits: TransportLimits,
    credential: Option<CredentialLease>,
    consent_revision: i64,
}
impl PinnedTransport {
    pub fn new(
        approval: &RouteApproval,
        route: &RouteSnapshot,
        auth: AuthMode,
        revision: i64,
        limits: TransportLimits,
    ) -> Result<Self, TransportFailure> {
        approval
            .revalidate(route, auth, revision)
            .map_err(|_| TransportFailure::GateClosed)?;
        // Never silently drop requested auth. The authenticated constructor
        // loads a private lease after checking native metadata and approval.
        if auth != AuthMode::None {
            return Err(TransportFailure::GateClosed);
        }
        Self::build(route, revision, limits)
    }
    /// Native composition only. No secret argument or read-secret return value.
    /// The actor still owns execution/profile gates and the final dispatch permit.
    pub async fn authenticated(
        store: &SqliteStore,
        approval: &RouteApproval,
        route: &RouteSnapshot,
        reference: &DispatchCredentialRef,
        limits: TransportLimits,
    ) -> Result<Self, TransportFailure> {
        approval
            .revalidate(route, AuthMode::Bearer, reference.consent_revision)
            .map_err(|_| TransportFailure::GateClosed)?;
        let mut transport = Self::build(route, reference.consent_revision, limits)?;
        transport.credential = Some(
            store
                .dispatch_credential(reference, route)
                .await
                .map_err(|_| TransportFailure::CredentialUnavailable)?,
        );
        Ok(transport)
    }
    fn build(
        route: &RouteSnapshot,
        consent_revision: i64,
        limits: TransportLimits,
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
        let endpoint = url::Url::parse(&format!("{}/chat/completions", route.base_url()))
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
        let trace = DispatchTrace::default();
        if body.len() > 1024 * 1024 {
            return Err(trace.error(TransportFailure::BodyTooLarge));
        }
        let dispatch = async {
            dispatch_permit::guard(permit, self.send_inner(body, &trace, observer))
                .await
                .map_err(|_| TransportFailure::DispatchInvalidated)?
        };
        let result = tokio::select! {
            biased;
            _ = cancel.wait_for(|cancelled|*cancelled) => Err(TransportFailure::Cancelled),
            result = tokio::time::timeout(self.limits.total,dispatch) =>
                result.unwrap_or(Err(TransportFailure::TotalTimeout)),
        };
        result.map_err(|kind| trace.error(kind))
    }
    async fn send_inner<H: HeaderObserver>(
        &self,
        body: &[u8],
        trace: &DispatchTrace,
        observer: &H,
    ) -> Result<TransportResponse, TransportFailure> {
        if self
            .credential
            .as_ref()
            .is_some_and(|credential| credential.contains_echo(body))
        {
            return Err(TransportFailure::InputCredentialEcho);
        }
        let mut request = self
            .client
            .post(self.endpoint.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_vec());
        if let Some(credential) = &self.credential {
            let header = credential
                .authorization(&self.route, self.consent_revision)
                .map_err(|_| TransportFailure::CredentialUnavailable)?;
            request = request.header(reqwest::header::AUTHORIZATION, header);
        }
        // Once the send future starts, an error cannot prove that no bytes or
        // billable work reached the peer (including TLS/connect failures).
        trace.may_have_sent.store(true, Ordering::Release);
        let mut response = request
            .send()
            .await
            .map_err(|_| TransportFailure::Connect)?;
        trace
            .header_status
            .store(response.status().as_u16(), Ordering::Release);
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
        if response.status().is_redirection() {
            return Err(TransportFailure::Redirect);
        }
        if response
            .content_length()
            .is_some_and(|n| n > self.limits.max_body as u64)
        {
            return Err(TransportFailure::BodyTooLarge);
        }
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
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
        if self
            .credential
            .as_ref()
            .is_some_and(|credential| credential.contains_echo(&bytes))
        {
            let mut parsed = parse_chat_response(&bytes);
            if let Ok(text) = &mut parsed.result {
                text.zeroize();
            }
            let redacted_usage = Some(RedactedUsage {
                usage: parsed.usage,
                unsupported_billing: parsed.unsupported_billing,
            });
            bytes.zeroize();
            bytes.clear();
            return Ok(TransportResponse {
                status,
                body: bytes,
                redacted_usage,
            });
        }
        Ok(TransportResponse {
            status,
            body: bytes,
            redacted_usage: None,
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
mod tls_contract;

#[cfg(test)]
struct CurrentPermit;
#[cfg(test)]
impl DispatchPermit for CurrentPermit {
    fn is_current(&self) -> bool {
        true
    }
    fn register_waker(&self, _: &std::task::Waker) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use zeroize::Zeroizing;

    fn dummy_authenticated(address: SocketAddr) -> PinnedTransport {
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
        let mut transport = PinnedTransport::build(&route, 2, limits)
            .unwrap_or_else(|_| panic!("fixture transport rejected"));
        transport.credential = Some(
            CredentialLease::new(Zeroizing::new("DUMMY-AUTH-KEY".into()), route, 2)
                .unwrap_or_else(|_| panic!("fixture lease rejected")),
        );
        transport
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
            let server = tokio::spawn(async move {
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
            });
            let (_send, mut cancel) = watch::channel(false);
            let response = dummy_authenticated(address)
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
            server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn escaped_secret_in_the_input_is_rejected_before_connecting() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (_send, mut cancel) = watch::channel(false);
        let result = dummy_authenticated(listener.local_addr().unwrap())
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
    fn http_failure_preserves_usage_without_publishing_the_body() {
        let response = TransportResponse {
            status: 503,
            body: br#"{"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#.to_vec(),
            redacted_usage: None,
        };
        let parsed = response.into_contract();
        assert_eq!(parsed.result, Err(ResultFailure::HttpStatus));
        assert!(matches!(parsed.usage, UsageEvidence::Complete(_)));
    }

    #[tokio::test]
    async fn invalidated_dispatch_does_not_connect_or_resume_a_pending_read() {
        use crate::dispatch_permit::PermitSignal;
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
        let server = tokio::spawn(async move {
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
        let invalidate = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(60)).await;
            changed.invalidate();
        });
        let result = dummy_authenticated(address)
            .post_chat(b"{}", &mut cancel, &permit)
            .await;
        assert!(matches!(
            result,
            Err(TransportError {
                kind: TransportFailure::DispatchInvalidated,
                evidence: RequestEvidence::ResponseHeaders { status: 200 }
            })
        ));
        invalidate.await.unwrap();
        server.await.unwrap();
    }

    #[tokio::test]
    async fn request_evidence_survives_a_body_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request).await;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nx")
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(400)).await;
        });
        let mut transport = dummy_authenticated(address);
        transport.limits.body_idle = Duration::from_millis(50);
        let (_send, mut cancel) = watch::channel(false);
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
                Ok(())
            }
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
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
        let result = dummy_authenticated(address)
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
        server.await.unwrap();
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
        let server = tokio::spawn(async move {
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
        let result = dummy_authenticated(address)
            .post_chat_observed(b"{}", &mut cancel, &CurrentPermit, &FailingObserver)
            .await;
        assert!(matches!(
            result,
            Err(TransportError {
                kind: TransportFailure::ProgressPersistence,
                evidence: RequestEvidence::ResponseHeaders { status: 200 }
            })
        ));
        server.await.unwrap();
    }
}
