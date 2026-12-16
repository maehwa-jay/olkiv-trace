use std::net::Ipv4Addr;

use trace_core::ipv4::Ipv4Cidr;
use trace_core::scan::{MAX_ADDRESSES, PortError, ScanTargets, TargetError, ports, targets};

fn scan(range: &str, assigned: &[&str]) -> Result<ScanTargets, TargetError> {
    let assigned: Vec<_> = assigned
        .iter()
        .map(|cidr| Ipv4Cidr::parse(cidr).unwrap())
        .collect();
    targets(range, &assigned)
}

fn ip(text: &str) -> Ipv4Addr {
    text.parse().unwrap()
}

#[test]
fn a_range_leaves_out_network_broadcast_and_own_address() {
    let found = scan("2.0.0.0/24", &["2.0.0.10/24"]).unwrap();
    assert_eq!(found.addresses.len(), 253);
    assert_eq!(found.addresses[0], ip("2.0.0.1"));
    assert_eq!(*found.addresses.last().unwrap(), ip("2.0.0.254"));
    assert_eq!(
        found.excluded,
        [ip("2.0.0.0"), ip("2.0.0.10"), ip("2.0.0.255")]
    );
}

#[test]
fn edges_belong_to_the_subnet_of_the_adapter_not_to_the_range() {
    // Inside a /8, 10.1.1.0 and 10.1.1.255 are ordinary hosts.
    let found = scan("10.1.1.77/24", &["10.9.9.9/8"]).unwrap();
    assert_eq!(found.addresses.len(), MAX_ADDRESSES as usize);
    assert_eq!(found.addresses[0], ip("10.1.1.0"));
    assert!(found.excluded.is_empty());
    // A second, smaller subnet on the same adapter keeps its own broadcast address.
    let found = scan("10.1.1.0/24", &["10.9.9.9/8", "10.1.1.5/25"]).unwrap();
    assert_eq!(
        found.excluded,
        [ip("10.1.1.0"), ip("10.1.1.5"), ip("10.1.1.127")]
    );
    // Two hosts on a /31 have no broadcast address.
    let found = scan("192.0.2.4/31", &["192.0.2.4/31"]).unwrap();
    assert_eq!(found.addresses, [ip("192.0.2.5")]);
}

#[test]
fn at_most_256_addresses() {
    let limit = Err(TargetError::TooManyAddresses { limit: 256 });
    assert!(scan("10.0.4.0/24", &["10.0.0.1/8"]).is_ok());
    assert_eq!(scan("10.0.4.0/23", &["10.0.0.1/8"]), limit);
    assert_eq!(scan("10.0.0.0/1", &["10.0.0.1/8"]), limit);
}

#[test]
fn a_range_must_be_inside_one_subnet() {
    for range in ["192.0.2.128", "192.0.2.0/24", "192.0.2.128/25", "8.8.8.8"] {
        assert_eq!(
            scan(range, &["192.0.2.1/25"]),
            Err(TargetError::OffLink),
            "{range}"
        );
    }
    assert_eq!(scan("192.0.2.5", &[]), Err(TargetError::OffLink));
    assert!(scan(" 192.0.2.127/32 ", &["192.0.2.1/24"]).is_ok());
}

#[test]
fn a_single_address_must_be_another_host() {
    for range in ["192.0.2.0", "192.0.2.255", "192.0.2.1"] {
        assert_eq!(
            scan(range, &["192.0.2.1/24"]),
            Err(TargetError::NothingToProbe),
            "{range}"
        );
    }
    let loopback = scan("127.0.0.1", &["127.0.0.1/8"]).unwrap();
    assert_eq!(loopback.addresses, [Ipv4Addr::LOCALHOST]);
}

#[test]
fn malformed_ranges_are_rejected() {
    for range in [
        "",
        "x",
        "1.2.3",
        "1.2.3.4/",
        "1.2.3.4/0",
        "1.2.3.4/33",
        "1.2.3.4/024",
        "1.2.3.4/24/1",
        "1.2.3.4-9",
        "::1",
    ] {
        assert_eq!(
            scan(range, &["1.2.3.4/24"]),
            Err(TargetError::InvalidRange),
            "{range}"
        );
    }
}

#[test]
fn a_port_check_takes_one_to_eight_different_ports() {
    assert_eq!(ports(&[443, 1, 65_535]), Ok(vec![443, 1, 65_535]));
    let eight: Vec<i64> = (1..=8).collect();
    assert_eq!(ports(&eight).unwrap().len(), 8);
    let nine: Vec<i64> = (1..=9).collect();
    assert_eq!(ports(&nine), Err(PortError::TooManyPorts { limit: 8 }));
    assert_eq!(ports(&[]), Err(PortError::NoPorts));
    for port in [0, -1, 65_536, 65_979] {
        assert_eq!(ports(&[80, port]), Err(PortError::InvalidPort { port }));
    }
    assert_eq!(
        ports(&[80, 22, 80]),
        Err(PortError::DuplicatePort { port: 80 })
    );
}
