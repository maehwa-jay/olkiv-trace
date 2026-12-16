//! What a snapshot keeps of the readings. Only the last test reads this Mac.

use std::net::Ipv4Addr;

use trace_core::snapshot::{AddressState, Configuration, Hop, Method, compare};
use trace_net::dns::{DnsServers, InterfaceDns};
use trace_net::inventory::*;
use trace_net::route::{NextHop, RouteEntry};
use trace_net::snapshot::{assemble, read};

const ROUTER: Ipv4Addr = Ipv4Addr::new(2, 0, 0, 1);

fn service(id: &str, name: Option<&str>, ipv4_method: Ipv4Method) -> NetworkService {
    NetworkService {
        id: id.into(),
        name: name.map(Into::into),
        enabled: id != "OFF",
        ipv4_method,
        static_ipv4: vec![],
        static_router: None,
    }
}

fn adapter(name: &str, kind: AdapterKind, link: LinkState) -> Adapter {
    Adapter {
        bsd_name: Some(name.into()),
        present: true,
        hardware_name: Some("Port".into()),
        kind,
        mac: None,
        hardware_mac: None,
        link,
        speed_bps: Some(1_000),
        ipv4: vec![Ipv4Assignment {
            address: Ipv4Addr::new(2, 0, 0, 10),
            prefix: Some(24),
        }],
        gateway: None,
        default_route: name == "en7",
        fingerprint: Some(format!("id/{name}")),
        services: vec![],
    }
}

fn dns(interface: &str, servers: &[&str]) -> InterfaceDns {
    InterfaceDns {
        interface: interface.into(),
        servers: servers.iter().map(ToString::to_string).collect(),
        manual: false,
    }
}

fn route(next_hop: NextHop, cloned: bool) -> RouteEntry {
    RouteEntry {
        destination: Ipv4Addr::UNSPECIFIED,
        prefix: Some(0),
        next_hop,
        interface: Some("en7".into()),
        scoped: true,
        cloned,
    }
}

fn sample(dns: Option<DnsServers>, routes: Option<Vec<RouteEntry>>) -> Configuration {
    let mut wired = adapter("en7", AdapterKind::Ethernet, LinkState::Up);
    wired.services = vec![
        service("A", None, Ipv4Method::Dhcp),
        service("B", Some("Stage"), Ipv4Method::Static),
        service("C", Some("Other"), Ipv4Method::Other),
        service("OFF", Some("Off"), Ipv4Method::Unknown),
    ];
    let wifi = adapter("en0", AdapterKind::Wifi, LinkState::Down);
    let bridge = adapter("bridge0", AdapterKind::Virtual, LinkState::Unknown);
    let adapters = vec![wired, wifi, bridge];
    let routers = [("en0".into(), vec![]), ("en7".into(), vec![ROUTER])];
    assemble(NicInventory { adapters }, &routers, dns, routes)
}

#[test]
fn every_reading_reaches_its_adapter() {
    let servers = DnsServers {
        general: vec!["192.0.2.53".into()],
        interfaces: vec![
            dns("en0", &["192.0.2.9"]),
            dns("en7", &["192.0.2.2", "192.0.2.1"]),
            dns("en7", &["192.0.2.1", "192.0.2.3"]),
        ],
    };
    let gateway = |address| NextHop::Gateway { address };
    let routes = vec![
        route(gateway(Some(ROUTER)), false),
        route(gateway(Some(ROUTER)), true),
        route(gateway(None), false),
        route(NextHop::Direct, false),
        route(NextHop::Blocked, false),
    ];
    let found = sample(Some(servers), Some(routes));
    let [wired, wifi, bridge] = &found.adapters[..] else {
        panic!("three adapters");
    };
    assert_eq!(wired.identity.as_deref(), Some("id/en7"));
    assert_eq!(wired.interface.as_deref(), Some("en7"));
    assert_eq!(wired.label.as_deref(), Some("Stage"));
    assert_eq!(wifi.label.as_deref(), Some("Port"));
    assert!(wired.present && wired.primary && !wifi.primary);
    assert_eq!(
        (wired.wired, wifi.wired, bridge.wired),
        (true, false, false)
    );
    let links = [wired.link, wifi.link, bridge.link];
    assert_eq!(links, [Some(true), Some(false), None]);
    assert_eq!(wired.speed_bps, Some(1_000));
    let own = AddressState {
        address: Ipv4Addr::new(2, 0, 0, 10),
        prefix: Some(24),
    };
    assert_eq!(wired.ipv4, [own]);
    assert_eq!(
        (&wired.gateways[..], &wifi.gateways[..]),
        (&[ROUTER][..], &[][..])
    );
    let names = |list: &Option<Vec<String>>| list.clone().unwrap().join(" ");
    assert_eq!(names(&wired.dns), "192.0.2.2 192.0.2.1 192.0.2.3");
    assert_eq!(names(&wifi.dns), "192.0.2.9");
    assert_eq!(names(&bridge.dns), "");
    let methods: Vec<_> = wired.services.iter().map(|one| one.method).collect();
    assert_eq!(
        methods,
        [
            Some(Method::Dhcp),
            Some(Method::Static),
            Some(Method::Other),
            None
        ]
    );
    assert!(wired.services[0].enabled && !wired.services[3].enabled);

    assert_eq!(names(&found.dns), "192.0.2.53");
    let hops: Vec<_> = found.routes.unwrap().iter().map(|one| one.hop).collect();
    let address = Some(ROUTER);
    let expected = [
        Hop::Gateway { address },
        Hop::Gateway { address: None },
        Hop::Direct,
        Hop::Blocked,
    ];
    assert_eq!(hops, expected, "copies for single addresses are left out");
}

#[test]
fn what_could_not_be_read_stays_unknown() {
    let found = sample(None, None);
    assert_eq!((found.dns, found.routes), (None, None));
    assert!(found.adapters.iter().all(|one| one.dns.is_none()));
}

#[test]
fn this_mac_is_read_in_full() {
    let found = read().unwrap();
    assert!(found.dns.is_some() && found.routes.is_some());
    let loopback = found.adapters.iter();
    let loopback = loopback.filter(|one| one.interface.as_deref() == Some("lo0"));
    let addresses: Vec<_> = loopback.flat_map(|one| &one.ipv4).collect();
    assert!(
        addresses
            .iter()
            .any(|own| own.address == Ipv4Addr::LOCALHOST)
    );
    assert_eq!(compare(&found, &found).adapters.len(), found.adapters.len());
}

/// The code that reads, stores and compares snapshots names no module that writes.
#[test]
fn snapshot_code_does_not_reach_the_adapter_writer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for file in [
        "trace-core/src/snapshot.rs",
        "trace-core/src/snapshot/compare.rs",
        "trace-core/src/snapshot/store.rs",
        "trace-net/src/snapshot.rs",
        "trace-net/src/dns.rs",
        "../src-tauri/src/snapshots.rs",
    ] {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        let code = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"));
        for line in code {
            for word in [
                "system",
                "change",
                "secondary",
                "Changes",
                "SCPreferences",
                "Socket",
                "unsafe",
            ] {
                assert!(!line.contains(word), "{file} has {word}: {line}");
            }
        }
    }
}
