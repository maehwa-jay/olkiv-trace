//! The rules for the path of a test signal, with invented adapters. Nothing is sent.

use std::cell::Cell;
use std::io;
use std::net::Ipv4Addr;

use trace_capture::generator::{GeneratorPath, GeneratorRequest, check_path};
use trace_capture::relay::{Field, RelayError};
use trace_core::signal::{Pattern, SignalRequest};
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

fn request((source, destination, port): (&str, &str, i64)) -> GeneratorRequest {
    GeneratorRequest {
        source: source.into(),
        destination: destination.into(),
        destination_port: port,
        signal: SignalRequest {
            camera_id: 1,
            pan_deg: 0.0,
            tilt_deg: 0.0,
            roll_deg: 0.0,
            x_mm: 0.0,
            y_mm: 0.0,
            z_mm: 0.0,
            zoom_raw: 0,
            focus_raw: 0,
            pattern: Pattern::Fixed,
            rate: 60.0,
            seconds: 60,
        },
    }
}

/// The answer for this path on a Mac with several adapters, and whether the Mac was asked.
fn answer(
    path: (&str, &str, i64),
    direct: io::Result<bool>,
    change: impl FnOnce(&mut Vec<Adapter>),
) -> (Result<GeneratorPath, RelayError>, bool) {
    let mut adapters = vec![
        adapter("en8", AdapterKind::Ethernet, &[("2.0.0.53", 24)]),
        adapter("en0", AdapterKind::Wifi, &[("10.1.2.3", 16)]),
        adapter("utun4", AdapterKind::Vpn, &[("10.9.0.2", 24)]),
        adapter("lo0", AdapterKind::Virtual, &[("127.0.0.1", 8)]),
    ];
    change(&mut adapters);
    let request = request(path);
    let asked = Cell::new(false);
    let read = || {
        asked.set(true);
        Ok(NicInventory { adapters })
    };
    let path = check_path(&request, read, |_, _| direct);
    (path, asked.get())
}

fn check(source: &str, destination: &str) -> Result<GeneratorPath, RelayError> {
    answer((source, destination, 20_000), Ok(true), |_| {}).0
}

fn changed(change: impl FnOnce(&mut Vec<Adapter>)) -> Result<GeneratorPath, RelayError> {
    answer(("2.0.0.53", "2.0.0.5", 20_000), Ok(true), change).0
}

const NOT_ONE_DEVICE: RelayError = RelayError::NotUnicast {
    field: Field::Destination,
};

#[test]
fn a_device_on_the_link_of_the_sending_address_is_accepted() {
    let path = GeneratorPath {
        interface: "en8".into(),
        source: Ipv4Addr::new(2, 0, 0, 53),
        destination: "2.0.0.5:20000".parse().unwrap(),
    };
    assert_eq!(check(" 2.0.0.53", "2.0.0.5 "), Ok(path));
    assert_eq!(check("10.1.2.3", "10.1.200.4").unwrap().interface, "en0");
}

#[test]
fn only_exactly_127_0_0_1_to_itself_stays_inside_this_mac() {
    let (path, asked) = answer(("127.0.0.1", "127.0.0.1", 9000), Ok(false), |_| {});
    let path = path.unwrap();
    assert_eq!((path.interface.as_str(), asked), ("lo0", false));
    assert_eq!(path.destination, "127.0.0.1:9000".parse().unwrap());
    for (source, destination) in [
        ("2.0.0.53", "127.0.0.1"),
        ("127.0.0.1", "127.0.0.2"),
        ("127.0.0.2", "127.0.0.1"),
        ("127.0.0.1", "127.255.255.255"),
    ] {
        assert_eq!(check(source, destination), Err(NOT_ONE_DEVICE));
    }
    // From loopback to another device.
    let unsuitable = RelayError::AdapterUnsuitable {
        interface: "lo0".into(),
        kind: AdapterKind::Virtual,
    };
    assert_eq!(check("127.0.0.1", "2.0.0.5"), Err(unsuitable));
}

#[test]
fn broadcast_and_multicast_are_refused() {
    for destination in [
        "255.255.255.255",
        // The broadcast and network address of the sending adapter, and of another one.
        "2.0.0.255",
        "2.0.0.0",
        "10.1.255.255",
        "224.0.0.1",
        "239.255.1.1",
        "240.0.0.1",
        "0.0.0.0",
        "169.254.1.1",
    ] {
        assert_eq!(check("2.0.0.53", destination), Err(NOT_ONE_DEVICE));
    }
}

#[test]
fn routed_and_foreign_destinations_are_refused() {
    assert_eq!(check("2.0.0.53", "2.0.1.5"), Err(RelayError::OutsideSubnet));
    assert_eq!(check("2.0.0.53", "8.8.8.8"), Err(RelayError::OutsideSubnet));
    // Another adapter of this Mac would reach it.
    assert_eq!(
        check("2.0.0.53", "10.1.2.9"),
        Err(RelayError::OutsideSubnet)
    );
    let on_link = ("2.0.0.53", "2.0.0.5", 20_000);
    let (routed, _) = answer(on_link, Ok(false), |_| {});
    assert_eq!(routed, Err(RelayError::NotDirect));
    let (unknown, _) = answer(on_link, Err(io::Error::from_raw_os_error(13)), |_| {});
    let os_error = Some(13);
    assert_eq!(unknown, Err(RelayError::RouteUnavailable { os_error }));
    // This Mac itself, under another address than 127.0.0.1.
    for own in ["2.0.0.53", "10.1.2.3"] {
        let refused = check("2.0.0.53", own).unwrap_err();
        assert!(matches!(refused, RelayError::OwnAddress { .. }), "{own}");
    }
}

#[test]
fn the_sending_address_needs_one_usable_adapter() {
    let address = Ipv4Addr::new(2, 0, 0, 54);
    let foreign = Err(RelayError::AddressNotLocal { address });
    assert_eq!(check("2.0.0.54", "2.0.0.5"), foreign);
    let vpn = check("10.9.0.2", "10.9.0.3").unwrap_err();
    assert!(matches!(vpn, RelayError::AdapterUnsuitable { .. }));

    let interface = || "en8".to_owned();
    let down = changed(|adapters| adapters[0].link = LinkState::Down);
    assert_eq!(
        down,
        Err(RelayError::LinkDown {
            interface: interface()
        })
    );
    let unknown = changed(|adapters| adapters[0].ipv4[0].prefix = None);
    assert_eq!(
        unknown,
        Err(RelayError::SubnetUnknown {
            interface: interface()
        })
    );
    let address = Ipv4Addr::new(2, 0, 0, 53);
    let unplugged = changed(|adapters| adapters[0].present = false);
    assert_eq!(unplugged, Err(RelayError::AddressNotLocal { address }));
    let twice = changed(|adapters| {
        adapters.push(adapter("en9", AdapterKind::Ethernet, &[("2.0.0.53", 24)]));
    });
    assert_eq!(twice, Err(RelayError::AmbiguousAddress { address }));
}

#[test]
fn a_malformed_request_is_refused_before_this_mac_is_read() {
    let invalid = |field| Err(RelayError::InvalidAddress { field });
    for (path, expected) in [
        (("", "2.0.0.5", 20_000), invalid(Field::Source)),
        (
            ("2.0.0.53", "camera.local", 20_000),
            invalid(Field::Destination),
        ),
        (("2.0.0.53", "", 20_000), invalid(Field::Destination)),
        (("2.0.0.53", "2.0.0.5", 0), Err(RelayError::InvalidPort)),
        (
            ("2.0.0.53", "2.0.0.5", 65_536),
            Err(RelayError::InvalidPort),
        ),
        (("127.0.0.1", "127.0.0.1", -1), Err(RelayError::InvalidPort)),
        (("2.0.0.53", "224.0.0.1", 20_000), Err(NOT_ONE_DEVICE)),
    ] {
        assert_eq!(
            answer(path, Ok(true), |_| {}),
            (expected, false),
            "{path:?}"
        );
    }
}

#[test]
fn an_unreadable_mac_allows_only_itself() {
    let unreadable = |source: &str, destination: &str| {
        check_path(
            &request((source, destination, 20_000)),
            || Err(InventoryError::InterfaceListUnavailable),
            |_, _| unreachable!("the adapters come first"),
        )
    };
    let reason = InventoryError::InterfaceListUnavailable;
    let refused = Err(RelayError::AdaptersUnavailable { reason });
    assert_eq!(unreadable("2.0.0.53", "2.0.0.5"), refused);
    assert!(unreadable("127.0.0.1", "127.0.0.1").is_ok());
}
