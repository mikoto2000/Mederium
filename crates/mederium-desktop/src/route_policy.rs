//! Native endpoint consent and resolved-route policy. No network side effects.
use mederium_domain::Error;
use std::{
    collections::BTreeSet,
    net::{IpAddr, Ipv4Addr, SocketAddr},
};
use url::{Host, Url};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressClass {
    Public,
    Loopback,
    Lan,
    ScopedLinkLocal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthMode {
    None,
    Bearer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaintextConsent {
    Denied,
    BodyOnly,
    DedicatedKeyAndBody,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteSnapshot {
    base: String,
    addresses: Vec<SocketAddr>,
    network: String,
    interface: Option<u32>,
    class: AddressClass,
}

fn ipv4_class(ip: Ipv4Addr) -> Result<AddressClass, Error> {
    let [a, b, c, _] = ip.octets();
    if a == 127 {
        return Ok(AddressClass::Loopback);
    }
    if ip.is_private() {
        return Ok(AddressClass::Lan);
    }
    // Deliberately conservative special-purpose policy, not a claim that every
    // rejected address is unroutable. Never broaden these to a LAN exception.
    if a == 0
        || a >= 224
        || (a == 100 && (64..128).contains(&b))
        || (a == 169 && b == 254)
        || (a == 192 && b == 0 && (c == 0 || c == 2))
        || (a == 192 && b == 88 && c == 99)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
    {
        return Err(Error::GateClosed);
    }
    Ok(AddressClass::Public)
}
fn normalize_address(address: SocketAddr) -> Result<SocketAddr, Error> {
    match address {
        SocketAddr::V6(v6) if v6.ip().to_ipv4_mapped().is_some() => {
            if v6.scope_id() != 0 || v6.flowinfo() != 0 {
                return Err(Error::InvalidInput);
            }
            Ok(SocketAddr::new(
                IpAddr::V4(v6.ip().to_ipv4_mapped().ok_or(Error::InvalidInput)?),
                v6.port(),
            ))
        }
        _ => Ok(address),
    }
}
fn address_class(address: SocketAddr, interface: Option<u32>) -> Result<AddressClass, Error> {
    match address {
        SocketAddr::V4(v4) => ipv4_class(*v4.ip()),
        SocketAddr::V6(v6) => {
            let ip = v6.ip();
            let seg = ip.segments();
            if v6.flowinfo() != 0 {
                return Err(Error::InvalidInput);
            }
            if seg[0] & 0xffc0 == 0xfe80 {
                return if v6.scope_id() != 0 && interface == Some(v6.scope_id()) {
                    Ok(AddressClass::ScopedLinkLocal)
                } else {
                    Err(Error::GateClosed)
                };
            }
            if v6.scope_id() != 0 {
                return Err(Error::GateClosed);
            }
            if ip.is_loopback() {
                return Ok(AddressClass::Loopback);
            }
            if seg == [0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254] {
                return Err(Error::GateClosed);
            }
            if seg[0] & 0xfe00 == 0xfc00 {
                return Ok(AddressClass::Lan);
            }
            // Exclude translation/tunnelling and special-purpose ranges rather
            // than overlooking a private IPv4 destination embedded inside one.
            if seg[0] & 0xe000 != 0x2000
                || (seg[0] == 0x2001 && seg[1] & 0xfe00 == 0)
                || (seg[0] == 0x2001 && seg[1] == 0x0db8)
                || seg[0] == 0x2002
                || seg[0] == 0x3fff
            {
                return Err(Error::GateClosed);
            }
            Ok(AddressClass::Public)
        }
    }
}
pub(crate) fn endpoint_url(base: &str) -> Result<Url, Error> {
    if base.len() > 4096 {
        return Err(Error::InvalidInput);
    }
    let url = Url::parse(base).map_err(|_| Error::InvalidInput)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default().is_none_or(|port| port == 0)
    {
        return Err(Error::InvalidInput);
    }
    Ok(url)
}
impl RouteSnapshot {
    /// `network` and `interface` must come from the native network observer;
    /// caller-provided UI text cannot establish an observed network identity.
    pub fn new(
        base: &str,
        addresses: &[SocketAddr],
        network: &str,
        interface: Option<u32>,
    ) -> Result<Self, Error> {
        if base.len() > 4096
            || network.trim().is_empty()
            || network.len() > 32768
            || network.chars().any(char::is_control)
            || interface == Some(0)
            || addresses.is_empty()
            || addresses.len() > 32
        {
            return Err(Error::InvalidInput);
        }
        let url = endpoint_url(base)?;
        let port = url.port_or_known_default().ok_or(Error::InvalidInput)?;
        let addresses: BTreeSet<_> = addresses
            .iter()
            .copied()
            .map(normalize_address)
            .collect::<Result<_, _>>()?;
        let addresses: Vec<_> = addresses.into_iter().collect();
        let class = address_class(addresses[0], interface)?;
        for address in &addresses {
            if address.port() != port || address_class(*address, interface)? != class {
                return Err(Error::GateClosed);
            }
        }
        match url.host().ok_or(Error::InvalidInput)? {
            Host::Ipv4(ip) => {
                if addresses.iter().any(|a| a.ip() != IpAddr::V4(ip)) {
                    return Err(Error::GateClosed);
                }
            }
            Host::Ipv6(ip) => {
                let ip = ip
                    .to_ipv4_mapped()
                    .map(IpAddr::V4)
                    .unwrap_or(IpAddr::V6(ip));
                if addresses.iter().any(|a| a.ip() != ip) {
                    return Err(Error::GateClosed);
                }
            }
            Host::Domain(host) => {
                let host = host.trim_end_matches('.').to_ascii_lowercase();
                if (host == "localhost" || host.ends_with(".localhost"))
                    && class != AddressClass::Loopback
                {
                    return Err(Error::GateClosed);
                }
                if host.ends_with(".local")
                    && !matches!(class, AddressClass::Lan | AddressClass::ScopedLinkLocal)
                {
                    return Err(Error::GateClosed);
                }
            }
        }
        Ok(Self {
            base: url.to_string().trim_end_matches('/').into(),
            addresses,
            network: network.into(),
            interface,
            class,
        })
    }
    pub fn class(&self) -> AddressClass {
        self.class
    }
    pub fn addresses(&self) -> &[SocketAddr] {
        &self.addresses
    }
    pub fn base_url(&self) -> &str {
        &self.base
    }
    pub fn interface(&self) -> Option<u32> {
        self.interface
    }
    pub(crate) fn network_identity(&self) -> &str {
        &self.network
    }
}
pub struct RouteApproval {
    route: RouteSnapshot,
    auth: AuthMode,
    revision: i64,
}
impl RouteApproval {
    pub fn approve(
        route: RouteSnapshot,
        auth: AuthMode,
        plaintext: PlaintextConsent,
        revision: i64,
    ) -> Result<Self, Error> {
        if revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let is_http = route.base.starts_with("http:");
        if is_http
            && (route.class == AddressClass::Public
                || plaintext == PlaintextConsent::Denied
                || (auth == AuthMode::Bearer && plaintext != PlaintextConsent::DedicatedKeyAndBody))
        {
            return Err(Error::GateClosed);
        }
        Ok(Self {
            route,
            auth,
            revision,
        })
    }
    pub fn revalidate(
        &self,
        route: &RouteSnapshot,
        auth: AuthMode,
        revision: i64,
    ) -> Result<(), Error> {
        if &self.route != route || self.auth != auth || self.revision != revision {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
}
