use mederium_desktop::route_policy::*;
use mederium_domain::Error;
use std::net::{Ipv6Addr, SocketAddr, SocketAddrV6};

fn route(base: &str, ips: &[&str], network: &str) -> Result<RouteSnapshot, Error> {
    RouteSnapshot::new(
        base,
        &ips.iter()
            .map(|s| s.parse::<SocketAddr>().unwrap())
            .collect::<Vec<_>>(),
        network,
        None,
    )
}

#[test]
fn all_resolved_candidates_must_have_one_allowed_class() {
    for (base, ips, class) in [
        (
            "https://api.example/v1",
            vec!["8.8.8.8:443", "[2001:4860:4860::8888]:443"],
            AddressClass::Public,
        ),
        (
            "http://localhost:8888/v1",
            vec!["127.0.0.2:8888", "[::1]:8888"],
            AddressClass::Loopback,
        ),
        (
            "http://server.local:8888/v1",
            vec![
                "10.0.0.1:8888",
                "172.16.0.1:8888",
                "192.168.0.2:8888",
                "[fd12::1]:8888",
            ],
            AddressClass::Lan,
        ),
        (
            "http://server.local:8888/v1",
            vec!["[::ffff:192.168.0.2]:8888"],
            AddressClass::Lan,
        ),
    ] {
        assert_eq!(route(base, &ips, "network-a").unwrap().class(), class);
    }
    assert!(route(
        "https://api.example/v1",
        &["8.8.8.8:443", "10.0.0.1:443"],
        "network-a"
    )
    .is_err());
    assert!(route("http://localhost:8888", &["10.0.0.1:8888"], "network-a").is_err());
    assert!(route("https://server.local", &["8.8.8.8:443"], "network-a").is_err());
}

#[test]
fn special_addresses_are_never_an_implicit_lan_exception() {
    for ip in [
        "0.0.0.0:80",
        "100.64.0.1:80",
        "169.254.169.254:80",
        "192.0.0.1:80",
        "192.0.2.1:80",
        "192.88.99.1:80",
        "198.18.0.1:80",
        "198.51.100.1:80",
        "203.0.113.1:80",
        "224.0.0.1:80",
        "240.0.0.1:80",
        "255.255.255.255:80",
        "[::]:80",
        "[ff02::1]:80",
        "[fec0::1]:80",
        "[fd00:ec2::254]:80",
        "[64:ff9b::a00:1]:80",
        "[2001:db8::1]:80",
        "[2002:a00:1::]:80",
        "[::ffff:169.254.169.254]:80",
    ] {
        assert!(
            route("http://api.example", &[ip], "network-a").is_err(),
            "{ip}"
        );
    }
}

#[test]
fn scoped_link_local_requires_the_same_observed_interface() {
    let ip: Ipv6Addr = "fe80::1".parse().unwrap();
    let scoped = SocketAddr::V6(SocketAddrV6::new(ip, 8888, 0, 7));
    let good =
        RouteSnapshot::new("http://server.local:8888", &[scoped], "network-a", Some(7)).unwrap();
    assert_eq!(good.class(), AddressClass::ScopedLinkLocal);
    assert!(
        RouteSnapshot::new("http://server.local:8888", &[scoped], "network-a", Some(8)).is_err()
    );
    assert!(RouteSnapshot::new("http://server.local:8888", &[scoped], "network-a", None).is_err());
    assert!(route("http://server.local:8888", &["[fe80::1]:8888"], "network-a").is_err());
}

#[test]
fn plaintext_consent_is_explicit_and_never_allows_public_http() {
    let local = route(
        "http://server.local:8888/v1",
        &["10.0.0.1:8888"],
        "network-a",
    )
    .unwrap();
    assert!(
        RouteApproval::approve(local.clone(), AuthMode::None, PlaintextConsent::Denied, 1).is_err()
    );
    assert!(
        RouteApproval::approve(local.clone(), AuthMode::None, PlaintextConsent::BodyOnly, 1)
            .is_ok()
    );
    assert!(RouteApproval::approve(
        local.clone(),
        AuthMode::Bearer,
        PlaintextConsent::BodyOnly,
        1
    )
    .is_err());
    assert!(RouteApproval::approve(
        local,
        AuthMode::Bearer,
        PlaintextConsent::DedicatedKeyAndBody,
        1
    )
    .is_ok());
    let public = route("http://api.example/v1", &["8.8.8.8:80"], "network-a").unwrap();
    assert!(RouteApproval::approve(
        public,
        AuthMode::None,
        PlaintextConsent::DedicatedKeyAndBody,
        1
    )
    .is_err());
}

#[test]
fn consent_is_bound_to_url_entire_ip_set_network_auth_and_revision() {
    let original = route(
        "https://api.example/v1/",
        &["8.8.8.8:443", "8.8.4.4:443"],
        "network-a",
    )
    .unwrap();
    let approval = RouteApproval::approve(
        original.clone(),
        AuthMode::Bearer,
        PlaintextConsent::Denied,
        4,
    )
    .unwrap();
    let reordered = route(
        "https://api.example:443/v1",
        &["8.8.4.4:443", "8.8.8.8:443", "8.8.8.8:443"],
        "network-a",
    )
    .unwrap();
    assert_eq!(approval.revalidate(&reordered, AuthMode::Bearer, 4), Ok(()));
    for changed in [
        route(
            "https://api.example/v2",
            &["8.8.8.8:443", "8.8.4.4:443"],
            "network-a",
        )
        .unwrap(),
        route("https://api.example/v1", &["8.8.8.8:443"], "network-a").unwrap(),
        route(
            "https://api.example/v1",
            &["8.8.8.8:443", "8.8.4.4:443"],
            "network-b",
        )
        .unwrap(),
    ] {
        assert_eq!(
            approval.revalidate(&changed, AuthMode::Bearer, 4),
            Err(Error::GateClosed)
        );
    }
    assert!(approval.revalidate(&original, AuthMode::None, 4).is_err());
    assert!(approval.revalidate(&original, AuthMode::Bearer, 5).is_err());
}

#[test]
fn malformed_urls_missing_network_and_literal_dns_mismatch_are_rejected() {
    for base in [
        "file:///etc/passwd",
        "http://u:p@localhost",
        "http://localhost/?key=dummy",
        "http://localhost/#fragment",
        "https://api.example:0/v1",
    ] {
        assert!(route(base, &["127.0.0.1:80"], "network-a").is_err());
    }
    assert!(route("http://10.0.0.1:8888", &["10.0.0.2:8888"], "network-a").is_err());
    assert!(route("http://server.local:8888", &[], "network-a").is_err());
    assert!(route("http://server.local:8888", &["10.0.0.1:8888"], "").is_err());
}
