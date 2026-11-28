//! Read-only Windows route/NLM adapter. No shell, service changes or HTTP.
use super::*;
use ::windows::{
    core::GUID,
    Win32::{
        Foundation::RPC_E_CHANGED_MODE,
        NetworkManagement::IpHelper::{
            ConvertInterfaceLuidToGuid, GetBestRoute2, GetUnicastIpAddressEntry,
            InitializeUnicastIpAddressEntry, MIB_IPFORWARD_ROW2, MIB_UNICASTIPADDRESS_ROW,
        },
        Networking::{
            NetworkListManager::{INetworkListManager, NetworkListManager},
            WinSock::{
                AF_INET, AF_INET6, IN6_ADDR, IN6_ADDR_0, IN_ADDR, IN_ADDR_0, SOCKADDR_IN,
                SOCKADDR_IN6, SOCKADDR_IN6_0, SOCKADDR_INET,
            },
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
        },
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::{Ipv6Addr, SocketAddrV6},
};

type Profiles = BTreeMap<String, BTreeSet<String>>;
pub struct WindowsNetworkSource;
struct Apartment(bool);
impl Apartment {
    fn enter() -> Result<Self, ObservationFailure> {
        // Each successful CoInitializeEx increments this thread's COM count.
        // An already initialized STA can still make these read-only COM calls.
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if result.is_ok() {
            Ok(Self(true))
        } else if result == RPC_E_CHANGED_MODE {
            Ok(Self(false))
        } else {
            Err(ObservationFailure::NetworkUnavailable)
        }
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn profiles() -> Result<Profiles, ObservationFailure> {
    let _apartment = Apartment::enter()?;
    // Interfaces drop before the apartment guard. No COM object crosses the
    // blocking thread boundary; only bounded GUID strings are returned.
    let manager: INetworkListManager =
        unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL) }
            .map_err(|_| ObservationFailure::NetworkUnavailable)?;
    let connections = unsafe { manager.GetNetworkConnections() }
        .map_err(|_| ObservationFailure::NetworkUnavailable)?;
    let mut result = Profiles::new();
    for _ in 0..129 {
        let mut slot = [None];
        let mut fetched = 0;
        unsafe { connections.Next(&mut slot, Some(&mut fetched)) }
            .map_err(|_| ObservationFailure::NetworkUnavailable)?;
        if fetched == 0 {
            return Ok(result);
        }
        if fetched != 1 {
            return Err(ObservationFailure::NetworkUnavailable);
        }
        let connection = slot[0]
            .take()
            .ok_or(ObservationFailure::NetworkUnavailable)?;
        if unsafe { connection.GetConnectivity() }
            .map_err(|_| ObservationFailure::NetworkUnavailable)?
            .0
            == 0
        {
            continue;
        }
        let adapter = unsafe { connection.GetAdapterId() }
            .map_err(|_| ObservationFailure::NetworkUnavailable)?;
        let network = unsafe { connection.GetNetwork() }
            .map_err(|_| ObservationFailure::NetworkUnavailable)?;
        let id = unsafe { network.GetNetworkId() }
            .map_err(|_| ObservationFailure::NetworkUnavailable)?;
        result
            .entry(format!("{adapter:?}"))
            .or_default()
            .insert(format!("{id:?}"));
    }
    Err(ObservationFailure::NetworkUnavailable)
}
fn epoch(profiles: &Option<Profiles>) -> Result<String, ObservationFailure> {
    match profiles {
        Some(profiles) => {
            serde_json::to_string(profiles).map_err(|_| ObservationFailure::NetworkUnavailable)
        }
        // A local loopback endpoint does not depend on NLM. Non-loopback route
        // observation below still requires a connected NLM identity.
        None => Ok("nlm-unavailable".into()),
    }
}
fn native_address(address: SocketAddr) -> SOCKADDR_INET {
    match address {
        SocketAddr::V4(address) => SOCKADDR_INET {
            Ipv4: SOCKADDR_IN {
                sin_family: AF_INET,
                sin_port: address.port().to_be(),
                sin_addr: IN_ADDR {
                    S_un: IN_ADDR_0 {
                        S_addr: u32::from_ne_bytes(address.ip().octets()),
                    },
                },
                sin_zero: [0; 8],
            },
        },
        SocketAddr::V6(address) => SOCKADDR_INET {
            Ipv6: SOCKADDR_IN6 {
                sin6_family: AF_INET6,
                sin6_port: address.port().to_be(),
                sin6_flowinfo: 0,
                sin6_addr: IN6_ADDR {
                    u: IN6_ADDR_0 {
                        Byte: address.ip().octets(),
                    },
                },
                Anonymous: SOCKADDR_IN6_0 {
                    sin6_scope_id: address.scope_id(),
                },
            },
        },
    }
}
fn rust_address(address: &SOCKADDR_INET) -> Result<SocketAddr, ObservationFailure> {
    // Read only the union arm selected by the family returned by the OS.
    unsafe {
        if address.si_family == AF_INET {
            let value = address.Ipv4;
            Ok(SocketAddr::new(
                IpAddr::V4(Ipv4Addr::from(value.sin_addr.S_un.S_addr.to_ne_bytes())),
                u16::from_be(value.sin_port),
            ))
        } else if address.si_family == AF_INET6 {
            let value = address.Ipv6;
            Ok(SocketAddr::V6(SocketAddrV6::new(
                Ipv6Addr::from(value.sin6_addr.u.Byte),
                u16::from_be(value.sin6_port),
                0,
                value.Anonymous.sin6_scope_id,
            )))
        } else {
            Err(ObservationFailure::NetworkUnavailable)
        }
    }
}
fn observe(
    addresses: Vec<SocketAddr>,
    selected: Option<u32>,
) -> Result<ObservedNetwork, ObservationFailure> {
    let profiles = profiles().ok();
    let epoch = epoch(&profiles)?;
    let mut identities = BTreeSet::new();
    let mut interfaces = BTreeSet::new();
    let mut prefixes = Vec::new();
    for destination in addresses {
        let native = native_address(destination);
        let mut route = MIB_IPFORWARD_ROW2::default();
        let mut source = SOCKADDR_INET::default();
        let status = unsafe {
            GetBestRoute2(
                None,
                selected.unwrap_or(0),
                None,
                &native,
                0,
                &mut route,
                &mut source,
            )
        };
        if status.0 != 0 || route.InterfaceIndex == 0 {
            return Err(ObservationFailure::NetworkUnavailable);
        }
        if selected.is_some_and(|index| index != route.InterfaceIndex) {
            return Err(ObservationFailure::InterfaceMismatch);
        }
        let source_address = rust_address(&source)?;
        if destination.ip().is_loopback() && !source_address.ip().is_loopback() {
            return Err(ObservationFailure::NetworkUnavailable);
        }
        let mut unicast = MIB_UNICASTIPADDRESS_ROW::default();
        unsafe { InitializeUnicastIpAddressEntry(&mut unicast) };
        unicast.Address = source;
        unicast.InterfaceLuid = route.InterfaceLuid;
        if unsafe { GetUnicastIpAddressEntry(&mut unicast) }.0 != 0 {
            return Err(ObservationFailure::NetworkUnavailable);
        }
        if let IpAddr::V4(address) = source_address.ip() {
            if unicast.OnLinkPrefixLength > 32 {
                return Err(ObservationFailure::NetworkUnavailable);
            }
            prefixes.push(LocalPrefix {
                address,
                length: unicast.OnLinkPrefixLength,
            });
        }
        if (1..=30).contains(&route.DestinationPrefix.PrefixLength) {
            if let IpAddr::V4(address) = rust_address(&route.DestinationPrefix.Prefix)?.ip() {
                prefixes.push(LocalPrefix {
                    address,
                    length: route.DestinationPrefix.PrefixLength,
                });
            }
        }
        let via = rust_address(&route.NextHop)?.to_string();
        let network = if destination.ip().is_loopback() {
            "loopback".into()
        } else {
            let mut adapter = GUID::zeroed();
            if unsafe { ConvertInterfaceLuidToGuid(&route.InterfaceLuid, &mut adapter) }.0 != 0 {
                return Err(ObservationFailure::NetworkUnavailable);
            }
            let profile = profiles
                .as_ref()
                .and_then(|profiles| profiles.get(&format!("{adapter:?}")))
                .ok_or(ObservationFailure::NetworkUnavailable)?;
            format!("{adapter:?}:{profile:?}")
        };
        interfaces.insert(route.InterfaceIndex);
        identities.insert(format!(
            "{network}:if{}:src{source_address}/{}:via{via}",
            route.InterfaceIndex, unicast.OnLinkPrefixLength
        ));
    }
    let interface = if interfaces.len() == 1 {
        interfaces.first().copied()
    } else {
        None
    };
    Ok(ObservedNetwork {
        identity: identities.into_iter().collect::<Vec<_>>().join("|"),
        epoch,
        interface,
        prefixes,
    })
}
impl NetworkSource for WindowsNetworkSource {
    async fn epoch(&self) -> Result<String, ObservationFailure> {
        tokio::task::spawn_blocking(|| epoch(&profiles().ok()))
            .await
            .map_err(|_| ObservationFailure::NetworkUnavailable)?
    }
    async fn observe(
        &self,
        addresses: &[SocketAddr],
        interface: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure> {
        let addresses = addresses.to_vec();
        tokio::task::spawn_blocking(move || observe(addresses, interface))
            .await
            .map_err(|_| ObservationFailure::NetworkUnavailable)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_sockaddr_round_trip_preserves_family_address_port_and_scope() {
        let encoded = native_address("127.0.0.1:8888".parse().unwrap());
        unsafe {
            assert_eq!(encoded.Ipv4.sin_family, AF_INET);
            assert_eq!(
                encoded.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes(),
                [127, 0, 0, 1]
            );
            assert_eq!(encoded.Ipv4.sin_port.to_ne_bytes(), 8888u16.to_be_bytes());
        }
        for source in [
            "127.0.0.1:8888".parse().unwrap(),
            "[::1]:8888".parse().unwrap(),
            SocketAddr::V6(SocketAddrV6::new("fe80::1".parse().unwrap(), 8888, 0, 7)),
        ] {
            assert_eq!(rust_address(&native_address(source)), Ok(source));
        }
    }
    #[tokio::test]
    #[ignore = "Explicit read-only Windows NLM/routing/localhost observation; no HTTP"]
    async fn windows_read_only_loopback_network_observation() {
        for base in ["http://127.0.0.1:8888/v1", "http://localhost:8888/v1"] {
            let route = super::super::observe_route(
                &OsAddressResolver,
                &WindowsNetworkSource,
                base,
                None,
                Duration::from_secs(10),
            )
            .await
            .unwrap();
            assert!(!route.addresses().is_empty());
            assert!(route
                .addresses()
                .iter()
                .all(|address| address.ip().is_loopback()));
            assert_eq!(route.class(), crate::route_policy::AddressClass::Loopback);
        }
    }

    #[tokio::test]
    #[ignore = "Explicit read-only user-configured DNS/mDNS and NLM route probe; no HTTP"]
    async fn windows_read_only_configured_network_observation() {
        let base = std::env::var("MEDERIUM_NETWORK_PROBE_BASE_URL")
            .expect("set the explicit read-only probe URL");
        let route = super::super::observe_route(
            &OsAddressResolver,
            &WindowsNetworkSource,
            &base,
            None,
            Duration::from_secs(10),
        )
        .await
        .unwrap();
        assert!(matches!(
            route.class(),
            crate::route_policy::AddressClass::Lan
                | crate::route_policy::AddressClass::ScopedLinkLocal
        ));
        assert!(route.interface().is_some());
    }
}
