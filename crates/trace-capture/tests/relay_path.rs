//! The rules for the path of a relay, with invented adapters. Nothing is sent.

use std::cell::RefCell;
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};

use trace_capture::relay::{Field, RelayError, RelayPath, RelayRequest, check_path};
use trace_net::inventory::{
    Adapter, AdapterKind, InventoryError, Ipv4Assignment, LinkState, NicInventory,
};

fn adapter(name: &str, kind: AdapterKind, addresses: &[(&str, u8)]) -> Adapter {
    Adapter {
        bsd_name: Some(name.into()),
        present: true,
        hardware_name: None,
        kind,
        mac: None,
        hardware_mac: None,
        link: LinkState::Up,
        speed_bps: None,
        ipv4: addresses
            .iter()
            .map(|(address, prefix)| Ipv4Assignment {
                address: address.parse().unwrap(),
                prefix: Some(*prefix),
            })
            .collect(),
        gateway: None,
        default_route: false,
        fingerprint: None,
        services: Vec::new(),
    }
}

/// The example of the addendum, with the two addresses on two adapters.
struct Site {
    adapters: Vec<Adapter>,
    listen: SocketAddrV4,
    request: RelayRequest,
    direct: io::Result<bool>,
}

impl Site {
    fn new() -> Self {
        Self {
            adapters: vec![
                adapter("en7", AdapterKind::Ethernet, &[("192.168.1.77", 24)]),
                adapter("en8", AdapterKind::Ethernet, &[("2.0.0.53", 24)]),
                adapter("en0", AdapterKind::Wifi, &[("10.1.2.3", 16)]),
                adapter("utun4", AdapterKind::Vpn, &[("10.9.0.2", 24)]),
                adapter("lo0", AdapterKind::Virtual, &[("127.0.0.1", 8)]),
            ],
            listen: "192.168.1.77:20000".parse().unwrap(),
            request: RelayRequest {
                sender: "192.168.1.3".into(),
                source: "2.0.0.53".into(),
                destination: " 2.0.0.5 ".into(),
                destination_port: 20_000,
            },
            direct: Ok(true),
        }
    }

    fn check(self) -> Result<RelayPath, RelayError> {
        let asked = RefCell::new(Vec::new());
        let inventory = NicInventory {
            adapters: self.adapters,
        };
        let path = check_path(
            self.listen,
            &self.request,
            || Ok(inventory),
            |interface, target| {
                asked.borrow_mut().push((interface.to_owned(), target));
                self.direct
            },
        )?;
        // The kernel was asked about exactly the path that is returned.
        let expected = (path.interface.clone(), *path.destination.ip());
        assert_eq!(asked.into_inner(), [expected]);
        Ok(path)
    }
}

fn check(change: impl FnOnce(&mut Site)) -> Result<RelayPath, RelayError> {
    let mut site = Site::new();
    change(&mut site);
    site.check()
}

fn destination(address: &str) -> Result<RelayPath, RelayError> {
    check(|site| site.request.destination = address.into())
}

fn sender(address: &str) -> Result<RelayPath, RelayError> {
    check(|site| site.request.sender = address.into())
}

fn own(field: Field, interface: &str) -> Result<RelayPath, RelayError> {
    let interface = interface.into();
    Err(RelayError::OwnAddress { field, interface })
}

fn not_unicast(field: Field) -> Result<RelayPath, RelayError> {
    Err(RelayError::NotUnicast { field })
}

#[test]
fn the_path_names_both_adapters_and_every_address() {
    let expected = RelayPath {
        listen: "192.168.1.77:20000".parse().unwrap(),
        receive_interface: "en7".into(),
        sender: Ipv4Addr::new(192, 168, 1, 3),
        interface: "en8".into(),
        source: Ipv4Addr::new(2, 0, 0, 53),
        destination: "2.0.0.5:20000".parse().unwrap(),
    };
    assert_eq!(check(|_| {}), Ok(expected));
    // Both addresses on one adapter, as after the addition of a secondary address.
    let path = check(|site| {
        let second = site.adapters.remove(1).ipv4;
        site.adapters[0].ipv4.extend(second);
    });
    assert_eq!(path.unwrap().interface, "en7");
    // Any other values work as well.
    let path = check(|site| {
        site.listen = "10.1.2.3:4001".parse().unwrap();
        site.request = RelayRequest {
            sender: "10.1.9.9".into(),
            source: "10.1.2.3".into(),
            destination: "10.1.200.1".into(),
            destination_port: 65_535,
        };
    });
    assert_eq!(path.unwrap().destination.to_string(), "10.1.200.1:65535");
}

#[test]
fn the_destination_is_never_this_mac_the_sender_or_a_group() {
    for (address, interface) in [
        ("2.0.0.53", "en8"),
        ("192.168.1.77", "en7"),
        ("10.1.2.3", "en0"),
        ("10.9.0.2", "utun4"),
    ] {
        assert_eq!(destination(address), own(Field::Destination, interface));
    }
    assert_eq!(
        destination("192.168.1.3"),
        Err(RelayError::DestinationIsSender)
    );
    for address in [
        "2.0.0.255",
        "2.0.0.0",
        "192.168.1.255",
        "255.255.255.255",
        "224.0.0.1",
        "239.1.2.3",
        "0.0.0.0",
        "127.0.0.1",
        "127.8.8.8",
        "169.254.1.1",
        "240.0.0.1",
    ] {
        assert_eq!(
            destination(address),
            not_unicast(Field::Destination),
            "{address}"
        );
    }
}

#[test]
fn the_destination_is_reached_without_a_gateway() {
    for address in ["2.0.1.5", "8.8.8.8", "10.1.200.1"] {
        assert_eq!(destination(address), Err(RelayError::OutsideSubnet));
    }
    assert_eq!(
        check(|site| site.direct = Ok(false)),
        Err(RelayError::NotDirect)
    );
    assert_eq!(
        check(|site| site.direct = Err(io::Error::from_raw_os_error(13))),
        Err(RelayError::RouteUnavailable { os_error: Some(13) })
    );
}

#[test]
fn the_sender_is_one_other_device() {
    assert_eq!(sender("192.168.1.77"), own(Field::Sender, "en7"));
    assert_eq!(sender("2.0.0.53"), own(Field::Sender, "en8"));
    for address in ["0.0.0.0", "127.0.0.1", "224.0.0.1", "255.255.255.255"] {
        assert_eq!(sender(address), not_unicast(Field::Sender), "{address}");
    }
}

#[test]
fn both_own_addresses_are_on_a_connected_adapter() {
    let listen = |address: &str| {
        let address = format!("{address}:20000").parse().unwrap();
        check(|site| site.listen = address)
    };
    let source = |address: &str| check(|site| site.request.source = address.into());
    assert_eq!(listen("0.0.0.0"), Err(RelayError::ListenAddressRequired));
    let missing = Ipv4Addr::new(192, 168, 1, 78);
    let not_local = Err(RelayError::AddressNotLocal { address: missing });
    for check_address in [&listen as &dyn Fn(&str) -> _, &source] {
        assert_eq!(check_address("192.168.1.78"), not_local);
        for (address, interface, kind) in [
            ("127.0.0.1", "lo0", AdapterKind::Virtual),
            ("10.9.0.2", "utun4", AdapterKind::Vpn),
        ] {
            let interface = interface.into();
            assert_eq!(
                check_address(address),
                Err(RelayError::AdapterUnsuitable { interface, kind })
            );
        }
    }
    for (index, name) in [(0, "en7"), (1, "en8")] {
        let interface = name.to_owned();
        assert_eq!(
            check(|site| site.adapters[index].link = LinkState::Down),
            Err(RelayError::LinkDown { interface })
        );
        // Unplugged, although macOS still lists the service.
        assert!(matches!(
            check(|site| site.adapters[index].present = false),
            Err(RelayError::AddressNotLocal { .. })
        ));
    }
    let twice = check(|site| {
        let copy = adapter("en9", AdapterKind::Ethernet, &[("2.0.0.53", 24)]);
        site.adapters.push(copy);
    });
    let address = Ipv4Addr::new(2, 0, 0, 53);
    assert_eq!(twice, Err(RelayError::AmbiguousAddress { address }));
    assert_eq!(
        check(|site| site.adapters[1].ipv4[0].prefix = None),
        Err(RelayError::SubnetUnknown {
            interface: "en8".into()
        })
    );
}

#[test]
fn what_is_typed_wrong_is_refused_before_this_mac_is_read() {
    let check = |change: &dyn Fn(&mut RelayRequest)| {
        let mut site = Site::new();
        change(&mut site.request);
        check_path(
            site.listen,
            &site.request,
            || panic!("nothing is read"),
            |_, _| panic!("no route is asked for"),
        )
    };
    let invalid = |field| Err(RelayError::InvalidAddress { field });
    for text in ["", "2.0.0", "2.0.0.5/24", "2.0.0.5:20000", "xr-box.local"] {
        let typed = || text.to_owned();
        assert_eq!(check(&|r| r.sender = typed()), invalid(Field::Sender));
        assert_eq!(check(&|r| r.source = typed()), invalid(Field::Source));
        assert_eq!(
            check(&|r| r.destination = typed()),
            invalid(Field::Destination)
        );
    }
    for port in [0, -1, 65_536] {
        assert_eq!(
            check(&|r| r.destination_port = port),
            Err(RelayError::InvalidPort)
        );
    }
}

#[test]
fn an_unreadable_mac_allows_nothing() {
    let site = Site::new();
    let reason = InventoryError::InterfaceListUnavailable;
    let result = check_path(site.listen, &site.request, || Err(reason), |_, _| Ok(true));
    assert_eq!(result, Err(RelayError::AdaptersUnavailable { reason }));
}
