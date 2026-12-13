//! Native DNS/network observation ports. No HTTP, credentials or model input.
use crate::route_policy::{endpoint_url, RouteSnapshot};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::Duration,
};
use url::Host;
#[cfg(windows)]
#[path = "network_observation/windows.rs"]
mod windows_source;
#[cfg(windows)]
pub use windows_source::WindowsNetworkSource;
#[cfg(windows)]
pub use windows_source::WindowsNetworkSource as NativeNetworkSource;
#[cfg(not(windows))]
pub struct NativeNetworkSource;
#[cfg(not(windows))]
impl NetworkSource for NativeNetworkSource {
    async fn epoch(&self) -> Result<String, ObservationFailure> {
        Err(ObservationFailure::NetworkUnavailable)
    }
    async fn observe(
        &self,
        _: &[SocketAddr],
        _: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure> {
        Err(ObservationFailure::NetworkUnavailable)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationFailure {
    InvalidInput,
    Resolution,
    Timeout,
    NetworkUnavailable,
    NetworkChanged,
    InterfaceMismatch,
    PolicyDenied,
}
#[derive(Clone)]
pub struct LocalPrefix {
    pub address: Ipv4Addr,
    pub length: u8,
}
pub struct ObservedNetwork {
    pub identity: String,
    pub epoch: String,
    pub interface: Option<u32>,
    pub prefixes: Vec<LocalPrefix>,
}
#[allow(async_fn_in_trait)]
pub trait AddressResolver {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, ObservationFailure>;
}
#[allow(async_fn_in_trait)]
pub trait NetworkSource {
    async fn epoch(&self) -> Result<String, ObservationFailure>;
    async fn observe(
        &self,
        addresses: &[SocketAddr],
        interface: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure>;
}
pub async fn observe_route<R: AddressResolver, N: NetworkSource>(
    resolver: &R,
    network: &N,
    base: &str,
    interface: Option<u32>,
    timeout: Duration,
) -> Result<RouteSnapshot, ObservationFailure> {
    let url = endpoint_url(base).map_err(|_| ObservationFailure::InvalidInput)?;
    if timeout.is_zero() || timeout > Duration::from_secs(120) || interface == Some(0) {
        return Err(ObservationFailure::InvalidInput);
    }
    let port = url
        .port_or_known_default()
        .ok_or(ObservationFailure::InvalidInput)?;
    tokio::time::timeout(timeout, async {
        let before = network.epoch().await?;
        let addresses = match url.host().ok_or(ObservationFailure::InvalidInput)? {
            Host::Ipv4(ip) => vec![SocketAddr::new(IpAddr::V4(ip), port)],
            Host::Ipv6(ip) => vec![SocketAddr::new(IpAddr::V6(ip), port)],
            Host::Domain(host) => {
                #[cfg(all(test, windows, feature = "experiment-dev"))]
                {
                    crate::experiment::ir06::hit("route-resolve");
                    if crate::experiment::ir06::worker() {
                        return Err(ObservationFailure::Resolution);
                    }
                }
                resolver.resolve(host, port).await?
            }
        };
        if addresses.is_empty() {
            return Err(ObservationFailure::Resolution);
        }
        // Policy checks all candidates before OS route observation. In
        // particular, link-local requires an explicitly selected interface.
        let preflight = RouteSnapshot::new(base, &addresses, "preflight", interface)
            .map_err(|_| ObservationFailure::PolicyDenied)?;
        let observed = network.observe(preflight.addresses(), interface).await?;
        let after = network.epoch().await?;
        if before != after || before != observed.epoch {
            return Err(ObservationFailure::NetworkChanged);
        }
        if observed.interface.is_none() || (interface.is_some() && interface != observed.interface)
        {
            return Err(ObservationFailure::InterfaceMismatch);
        }
        if observed.prefixes.len() > 64 || observed.prefixes.iter().any(|prefix| prefix.length > 32)
        {
            return Err(ObservationFailure::NetworkUnavailable);
        }
        for address in preflight.addresses() {
            if let IpAddr::V4(ip) = address.ip() {
                for prefix in &observed.prefixes {
                    // /31 point-to-point and /32 host routes have no directed
                    // broadcast; /0 is not an observed local subnet.
                    if (1..=30).contains(&prefix.length) {
                        let mask = u32::MAX << (32 - prefix.length);
                        let broadcast = (u32::from(prefix.address) & mask) | !mask;
                        if u32::from(ip) == broadcast {
                            return Err(ObservationFailure::PolicyDenied);
                        }
                    }
                }
            }
        }
        RouteSnapshot::new(
            base,
            preflight.addresses(),
            &observed.identity,
            observed.interface,
        )
        .map_err(|_| ObservationFailure::PolicyDenied)
    })
    .await
    .map_err(|_| ObservationFailure::Timeout)?
}

pub struct OsAddressResolver;
impl AddressResolver for OsAddressResolver {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
        // Native OS resolver (including its configured mDNS support), not a
        // second HTTP client's resolver. Keep an overflow candidate to reject
        // an excessive set rather than silently selecting a safe subset.
        tokio::net::lookup_host((host, port))
            .await
            .map(|addresses| addresses.take(33).collect())
            .map_err(|_| ObservationFailure::Resolution)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Resolver {
        addresses: Vec<SocketAddr>,
        calls: AtomicUsize,
        delay: Duration,
    }
    impl AddressResolver for Resolver {
        async fn resolve(&self, _: &str, port: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(self.delay).await;
            Ok(self
                .addresses
                .iter()
                .map(|address| {
                    let mut address = *address;
                    address.set_port(port);
                    address
                })
                .collect())
        }
    }
    struct Network {
        change: bool,
        interface: Option<u32>,
        prefix: Option<LocalPrefix>,
        epochs: AtomicUsize,
    }
    impl NetworkSource for Network {
        async fn epoch(&self) -> Result<String, ObservationFailure> {
            let count = self.epochs.fetch_add(1, Ordering::SeqCst);
            Ok(if self.change && count > 0 {
                "changed"
            } else {
                "initial"
            }
            .into())
        }
        async fn observe(
            &self,
            _: &[SocketAddr],
            _: Option<u32>,
        ) -> Result<ObservedNetwork, ObservationFailure> {
            Ok(ObservedNetwork {
                identity: "observed-network".into(),
                epoch: "initial".into(),
                interface: self.interface,
                prefixes: self.prefix.clone().into_iter().collect(),
            })
        }
    }
    fn resolver(ips: &[&str]) -> Resolver {
        Resolver {
            addresses: ips.iter().map(|ip| ip.parse().unwrap()).collect(),
            calls: AtomicUsize::new(0),
            delay: Duration::ZERO,
        }
    }
    fn network() -> Network {
        Network {
            change: false,
            interface: Some(7),
            prefix: Some(LocalPrefix {
                address: "10.0.0.5".parse().unwrap(),
                length: 24,
            }),
            epochs: AtomicUsize::new(0),
        }
    }
    #[tokio::test]
    async fn full_dns_set_is_checked_and_literal_addresses_do_not_call_the_resolver() {
        let dns = resolver(&["10.0.0.1:80", "10.0.0.2:80"]);
        let route = observe_route(
            &dns,
            &network(),
            "http://fixture.local:8888/v1",
            None,
            Duration::from_secs(1),
        )
        .await
        .unwrap();
        assert_eq!(route.addresses().len(), 2);
        assert_eq!(dns.calls.load(Ordering::SeqCst), 1);
        observe_route(
            &dns,
            &network(),
            "http://10.0.0.1:8888/v1",
            None,
            Duration::from_secs(1),
        )
        .await
        .unwrap();
        assert_eq!(dns.calls.load(Ordering::SeqCst), 1);
        let mixed = resolver(&["10.0.0.1:80", "8.8.8.8:80"]);
        assert!(observe_route(
            &mixed,
            &network(),
            "https://fixture.example/v1",
            None,
            Duration::from_secs(1)
        )
        .await
        .is_err());
    }
    #[tokio::test]
    async fn network_change_during_resolution_and_interface_mismatch_stop_observation() {
        let dns = resolver(&["10.0.0.1:80"]);
        let mut changed = network();
        changed.change = true;
        assert_eq!(
            observe_route(
                &dns,
                &changed,
                "http://fixture.local",
                None,
                Duration::from_secs(1)
            )
            .await
            .err(),
            Some(ObservationFailure::NetworkChanged)
        );
        assert_eq!(
            observe_route(
                &dns,
                &network(),
                "http://fixture.local",
                Some(8),
                Duration::from_secs(1)
            )
            .await
            .err(),
            Some(ObservationFailure::InterfaceMismatch)
        );
        let mut multiple = network();
        multiple.interface = None;
        assert_eq!(
            observe_route(
                &dns,
                &multiple,
                "http://fixture.local",
                None,
                Duration::from_secs(1)
            )
            .await
            .err(),
            Some(ObservationFailure::InterfaceMismatch)
        );
    }
    #[tokio::test]
    async fn directed_broadcast_is_rejected_but_point_to_point_prefix_is_not_misclassified() {
        let dns = resolver(&["10.0.0.255:80"]);
        assert_eq!(
            observe_route(
                &dns,
                &network(),
                "http://fixture.local",
                None,
                Duration::from_secs(1)
            )
            .await
            .err(),
            Some(ObservationFailure::PolicyDenied)
        );
        let mut point = network();
        point.prefix = Some(LocalPrefix {
            address: "10.0.0.254".parse().unwrap(),
            length: 31,
        });
        assert!(observe_route(
            &dns,
            &point,
            "http://fixture.local",
            None,
            Duration::from_secs(1)
        )
        .await
        .is_ok());
    }
    #[tokio::test]
    async fn invalid_urls_and_timed_out_resolution_never_produce_an_approved_route() {
        let mut dns = resolver(&["10.0.0.1:80"]);
        assert_eq!(
            observe_route(
                &dns,
                &network(),
                "http://user:dummy@fixture.local",
                None,
                Duration::from_secs(1)
            )
            .await
            .err(),
            Some(ObservationFailure::InvalidInput)
        );
        assert_eq!(dns.calls.load(Ordering::SeqCst), 0);
        dns.delay = Duration::from_millis(100);
        assert_eq!(
            observe_route(
                &dns,
                &network(),
                "http://fixture.local",
                None,
                Duration::from_millis(10)
            )
            .await
            .err(),
            Some(ObservationFailure::Timeout)
        );
    }
}
