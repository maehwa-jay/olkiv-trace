//! Joins constructed OS readings into adapters. Only the last test reads this host.

use trace_net::inventory::*;

fn record(id: &str, bsd_name: Option<&str>, interface_type: &str) -> ServiceRecord {
    ServiceRecord {
        service: NetworkService {
            id: id.to_owned(),
            name: Some(format!("{id} name")),
            enabled: true,
            ipv4_method: Ipv4Method::Dhcp,
            static_ipv4: Vec::new(),
            static_router: None,
        },
        port: Port {
            hardware_mac: None,
            ..port(bsd_name.unwrap_or_default(), interface_type, "")
        },
    }
}

fn port(bsd_name: &str, interface_type: &str, mac: &str) -> Port {
    Port {
        bsd_name: (!bsd_name.is_empty()).then(|| bsd_name.to_owned()),
        interface_type: Some(interface_type.to_owned()),
        hardware_name: Some("Port".to_owned()),
        hardware_mac: Some(mac.to_owned()),
    }
}

fn interface(name: &str) -> KernelInterface {
    KernelInterface {
        name: name.to_owned(),
        mac: Some("02:00:00:00:00:99".to_owned()),
        baud_rate: Some(1_000_000_000),
        ipv4: vec![Ipv4Assignment {
            address: [192, 0, 2, 10].into(),
            prefix: Some(24),
        }],
    }
}

fn live(id: &str, interface: &str, router: Option<[u8; 4]>) -> LiveService {
    LiveService {
        id: id.to_owned(),
        interface: interface.to_owned(),
        router: router.map(Into::into),
    }
}

const MAC: &str = "02:00:00:00:00:01";

fn wired(link: Option<bool>) -> Adapter {
    let state = LiveState {
        links: link.map(|up| ("en90".to_owned(), up)).into_iter().collect(),
        services: vec![live("A", "en90", Some([192, 0, 2, 1]))],
        primary_interface: Some("en90".to_owned()),
        ..LiveState::default()
    };
    let inventory = assemble(
        vec![record("A", Some("en90"), "Ethernet")],
        &[port("en90", "Ethernet", MAC)],
        &[interface("en90")],
        &state,
    );
    assert_eq!(inventory.adapters.len(), 1);
    inventory.adapters.into_iter().next().unwrap()
}

#[test]
fn a_connected_adapter_serializes_with_stable_names() {
    let expected = serde_json::json!({
        "bsdName": "en90",
        "present": true,
        "hardwareName": "Port",
        "kind": "ETHERNET",
        "mac": "02:00:00:00:00:99",
        "hardwareMac": MAC,
        "link": "UP",
        "speedBps": 1_000_000_000u64,
        "ipv4": [{ "address": "192.0.2.10", "prefix": 24 }],
        "gateway": "192.0.2.1",
        "defaultRoute": true,
        "fingerprint": "ethernet/02:00:00:00:00:01",
        "services": [{
            "id": "A",
            "name": "A name",
            "enabled": true,
            "ipv4Method": "DHCP",
            "staticIpv4": [],
            "staticRouter": null
        }]
    });
    assert_eq!(serde_json::to_value(wired(Some(true))).unwrap(), expected);
    assert_eq!(
        serde_json::to_string(&InventoryError::NetworkStateUnavailable).unwrap(),
        r#"{"code":"NETWORK_STATE_UNAVAILABLE"}"#
    );
}

#[test]
fn link_is_unknown_when_not_reported_and_speed_needs_a_link() {
    assert_eq!(wired(Some(false)).link, LinkState::Down);
    assert_eq!(wired(Some(false)).speed_bps, None);
    assert_eq!(wired(None).link, LinkState::Unknown);
    assert_eq!(wired(None).speed_bps, None);
}

#[test]
fn an_unplugged_adapter_keeps_its_services_but_no_live_values() {
    let inventory = assemble(
        vec![record("A", Some("en90"), "Ethernet")],
        &[],
        &[interface("lo0")],
        &LiveState::default(),
    );
    let adapter = &inventory.adapters[0];
    assert!(!adapter.present);
    assert_eq!(adapter.kind, AdapterKind::Ethernet);
    assert_eq!(adapter.link, LinkState::Unknown);
    assert_eq!((adapter.mac.as_ref(), adapter.speed_bps), (None, None));
    assert!(adapter.ipv4.is_empty());
    assert!(!adapter.default_route);
    assert_eq!(adapter.fingerprint, None);
    assert_eq!(adapter.services.len(), 1);
    assert_eq!(inventory.adapters[1].bsd_name.as_deref(), Some("lo0"));
}

#[test]
fn two_services_on_one_interface_are_one_adapter() {
    let records = vec![
        record("A", Some("en90"), "Ethernet"),
        record("C", Some("en91"), "Ethernet"),
        record("B", Some("en90"), "Ethernet"),
    ];
    let kernel = [interface("en91"), interface("en90")];
    let adapters = assemble(records, &[], &kernel, &LiveState::default()).adapters;
    let ids = |at: usize| -> Vec<_> { adapters[at].services.iter().map(|s| &s.id).collect() };
    assert_eq!(adapters.len(), 2);
    assert_eq!(ids(0), ["A", "B"]);
    assert_eq!(ids(1), ["C"]);
}

#[test]
fn vpn_services_join_their_tunnel_only_while_connected() {
    let records = || vec![record("V", None, "VPN"), record("W", None, "VPN")];
    let state = LiveState {
        services: vec![live("V", "utun9", None)],
        ..LiveState::default()
    };
    let adapters = assemble(records(), &[], &[interface("utun9")], &state).adapters;
    assert_eq!(adapters.len(), 2);
    assert_eq!(adapters[0].bsd_name.as_deref(), Some("utun9"));
    assert!(adapters[0].present);
    assert_eq!(adapters[1].bsd_name, None);
    assert!(!adapters[1].present && !adapters[1].default_route);

    let adapters = assemble(records(), &[], &[], &LiveState::default()).adapters;
    assert_eq!(
        adapters.len(),
        2,
        "services without an interface never merge"
    );
}

#[test]
fn only_certain_types_are_physical() {
    let kind = |name: &str, interface_type: Option<&str>| {
        let ports: Vec<_> = interface_type
            .map(|t| port(name, t, MAC))
            .into_iter()
            .collect();
        let adapters = assemble(
            Vec::new(),
            &ports,
            &[interface(name)],
            &LiveState::default(),
        );
        (
            adapters.adapters[0].kind,
            adapters.adapters[0].fingerprint.is_some(),
        )
    };
    assert_eq!(kind("en0", Some("Ethernet")), (AdapterKind::Ethernet, true));
    assert_eq!(kind("en0", Some("IEEE80211")), (AdapterKind::Wifi, true));
    for other in ["Bridge", "VLAN", "Bond", "WWAN", "Something new"] {
        assert_eq!(
            kind("en0", Some(other)),
            (AdapterKind::Virtual, false),
            "{other}"
        );
    }
    for tunnel in ["utun0", "ipsec0", "ppp0"] {
        assert_eq!(kind(tunnel, None), (AdapterKind::Vpn, false), "{tunnel}");
    }
    for other in ["lo0", "awdl0", "en0", "feth0"] {
        assert_eq!(kind(other, None), (AdapterKind::Virtual, false), "{other}");
    }
}

#[test]
fn the_fingerprint_follows_the_hardware_not_the_name_or_address() {
    let fingerprint = |name: &str, mac: &str, interface_type: &str| {
        let mut current = interface(name);
        current.ipv4.clear();
        let ports = [port(name, interface_type, mac)];
        let records = vec![record("renamed", Some(name), interface_type)];
        let inventory = assemble(records, &ports, &[current], &LiveState::default());
        inventory.adapters[0].fingerprint.clone()
    };
    let original = wired(Some(true)).fingerprint;
    assert!(original.is_some());
    assert_eq!(fingerprint("en95", MAC, "Ethernet"), original);
    assert_ne!(
        fingerprint("en90", "02:00:00:00:00:02", "Ethernet"),
        original
    );
    assert_ne!(fingerprint("en90", MAC, "IEEE80211"), original);
}

#[test]
fn adapters_that_share_a_hardware_address_have_no_fingerprint() {
    let ports = [
        port("en90", "Ethernet", MAC),
        port("en91", "Ethernet", MAC),
        port("en92", "Ethernet", "02:00:00:00:00:02"),
    ];
    let kernel = ["en90", "en91", "en92"].map(interface);
    let adapters = assemble(Vec::new(), &ports, &kernel, &LiveState::default()).adapters;
    let known: Vec<_> = adapters.iter().map(|a| a.fingerprint.is_some()).collect();
    assert_eq!(known, [false, false, true]);
}

#[test]
fn conflicting_routers_are_unknown() {
    let gateway = |second: [u8; 4]| {
        let state = LiveState {
            services: vec![
                live("A", "en90", Some([192, 0, 2, 1])),
                live("B", "en90", Some(second)),
                live("C", "en91", Some([198, 51, 100, 1])),
            ],
            ..LiveState::default()
        };
        assemble(Vec::new(), &[], &[interface("en90")], &state).adapters[0].gateway
    };
    assert_eq!(gateway([192, 0, 2, 1]), Some([192, 0, 2, 1].into()));
    assert_eq!(gateway([192, 0, 2, 2]), None);
}

#[test]
fn this_host_has_a_loopback_interface() {
    let inventory = read().unwrap();
    let find = |a: &&Adapter| a.bsd_name.as_deref() == Some("lo0");
    let loopback = inventory.adapters.iter().find(find).unwrap();
    assert!(loopback.present && !loopback.default_route);
    assert_eq!(loopback.kind, AdapterKind::Virtual);
    assert!(loopback.ipv4.contains(&Ipv4Assignment {
        address: [127, 0, 0, 1].into(),
        prefix: Some(8),
    }));
}

/// A service without a router, such as the one for a secondary address, must not hide the
/// router of the service next to it.
#[test]
fn an_address_of_the_adapter_itself_does_not_hide_the_router() {
    let gateway = |routers: &[[u8; 4]]| {
        let services = routers
            .iter()
            .enumerate()
            .map(|(index, router)| live(&index.to_string(), "en90", Some(*router)))
            .collect();
        let state = LiveState {
            services,
            ..LiveState::default()
        };
        assemble(Vec::new(), &[], &[interface("en90")], &state).adapters[0].gateway
    };
    let (own, router) = ([192, 0, 2, 10], [192, 0, 2, 1]);
    assert_eq!(gateway(&[router, own]), Some(router.into()));
    assert_eq!(gateway(&[own]), Some(own.into()), "as macOS reports it");
    assert_eq!(gateway(&[router, [192, 0, 2, 2]]), None);
}
