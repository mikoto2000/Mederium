//! Native bounded HTTP. No raw errors or generic HTTP IPC.
use crate::route_policy::{AuthMode, RouteApproval, RouteSnapshot};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use tokio::sync::watch;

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
}
/// One use only. The actor must reobserve the approved network and guard before
/// construction and cancel on power/network changes. This is not an execution
/// retry API and is never exposed through a generic HTTP command.
pub struct PinnedTransport {
    client: reqwest::Client,
    endpoint: url::Url,
    route: RouteSnapshot,
    limits: TransportLimits,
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
        // Bearer remains closed until the private credential lease/binding and
        // echo filtering are integrated. Never silently drop requested auth.
        if auth != AuthMode::None {
            return Err(TransportFailure::GateClosed);
        }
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
        let host = endpoint
            .host_str()
            .ok_or(TransportFailure::InvalidConfiguration)?;
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .http1_only()
            .pool_max_idle_per_host(0)
            .connect_timeout(limits.connect)
            // No read_timeout: it also covers headers wait. Body idle starts
            // only after headers arrive, under the separate total deadline.
            .resolve_to_addrs(host, route.addresses())
            .build()
            .map_err(|_| TransportFailure::InvalidConfiguration)?;
        Ok(Self {
            client,
            endpoint,
            route: route.clone(),
            limits,
        })
    }
    /// Failure codes are sanitized diagnostics, never proof of no charge.
    /// After durable send intent, unresolved quantities must retain their hold.
    pub async fn post_chat(
        self,
        body: &[u8],
        cancel: &mut watch::Receiver<bool>,
    ) -> Result<TransportResponse, TransportFailure> {
        if body.len() > 1024 * 1024 {
            return Err(TransportFailure::BodyTooLarge);
        }
        tokio::select! {
            biased;
            _ = cancel.wait_for(|cancelled|*cancelled) => Err(TransportFailure::Cancelled),
            result = tokio::time::timeout(self.limits.total,self.send_inner(body)) =>
                result.unwrap_or(Err(TransportFailure::TotalTimeout)),
        }
    }
    async fn send_inner(&self, body: &[u8]) -> Result<TransportResponse, TransportFailure> {
        let mut response = self
            .client
            .post(self.endpoint.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_vec())
            .send()
            .await
            .map_err(|_| TransportFailure::Connect)?;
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
        Ok(TransportResponse {
            status,
            body: bytes,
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
