//! Reads a constructed macOS preferences file through the same SystemConfiguration
//! calls that read the real settings. The file holds invented names and addresses.

use std::net::Ipv4Addr;
use std::path::Path;

use trace_net::inventory::{
    InventoryError, Ipv4Assignment, Ipv4Method, ServiceRecord, read_services_from,
};

fn fixture() -> Vec<ServiceRecord> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/preferences.plist");
    read_services_from(&file).unwrap()
}

fn service(id: &str) -> ServiceRecord {
    let mut found = fixture().into_iter().filter(|r| r.service.id == id);
    let record = found.next().unwrap();
    assert!(found.next().is_none());
    record
}

fn address(address: [u8; 4], prefix: u8) -> Ipv4Assignment {
    Ipv4Assignment {
        address: address.into(),
        prefix: Some(prefix),
    }
}

#[test]
fn services_of_the_current_location_keep_the_service_order() {
    let services = fixture();
    let ids: Vec<_> = services.iter().map(|r| r.service.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "KOREAN",
            "RENAMED",
            "COPY-A",
            "COPY-B",
            "DISABLED",
            "IPV4-OFF",
            "VPN",
            "NO-IPV4",
            "BAD-MASK",
            "BAD-ADDRESS",
            "MISSING-MASK"
        ]
    );
}

#[test]
fn a_renamed_service_keeps_its_interface_and_hardware_name() {
    let ServiceRecord { service, port } = service("RENAMED");
    assert_eq!(service.name.as_deref(), Some("Robot LAN"));
    assert!(service.enabled);
    assert_eq!(service.ipv4_method, Ipv4Method::Static);
    assert_eq!(service.static_ipv4, [address([192, 0, 2, 10], 24)]);
    assert_eq!(service.static_router, Some(Ipv4Addr::new(192, 0, 2, 1)));
    assert_eq!(port.bsd_name.as_deref(), Some("en90"));
    assert_eq!(port.interface_type.as_deref(), Some("Ethernet"));
    assert_eq!(port.hardware_name.as_deref(), Some("USB LAN"));
}

#[test]
fn a_korean_name_is_read_unchanged() {
    let ServiceRecord { service, port } = service("KOREAN");
    assert_eq!(service.name.as_deref(), Some("로봇암 유선 랜"));
    assert_eq!(port.bsd_name.as_deref(), Some("en91"));
    assert_eq!(service.static_ipv4, [address([198, 51, 100, 7], 25)]);
    assert_eq!(service.static_router, None, "an empty router is no router");
}

#[test]
fn services_with_the_same_name_stay_separate() {
    let (a, b) = (service("COPY-A"), service("COPY-B"));
    assert_eq!(a.service.name, b.service.name);
    assert_eq!(a.port.bsd_name, b.port.bsd_name);
    assert_eq!(a.service.ipv4_method, Ipv4Method::Static);
    assert_eq!(
        a.service.static_ipv4,
        [address([203, 0, 113, 5], 24), address([203, 0, 113, 6], 32)]
    );
    assert_eq!(b.service.ipv4_method, Ipv4Method::Dhcp);
    assert!(b.service.static_ipv4.is_empty());
}

#[test]
fn a_disabled_service_is_listed_as_disabled() {
    let disabled: Vec<_> = fixture()
        .into_iter()
        .filter(|r| !r.service.enabled)
        .map(|r| r.service.id)
        .collect();
    assert_eq!(disabled, ["DISABLED"]);
    assert_eq!(service("DISABLED").service.ipv4_method, Ipv4Method::Dhcp);
}

#[test]
fn ipv4_turned_off_is_not_reported_as_dhcp() {
    assert_eq!(service("IPV4-OFF").service.ipv4_method, Ipv4Method::Other);
}

#[test]
fn a_vpn_service_has_no_interface_name() {
    let ServiceRecord { service, port } = service("VPN");
    assert_eq!(service.ipv4_method, Ipv4Method::Other);
    assert_eq!(port.bsd_name, None);
    assert_eq!(port.interface_type.as_deref(), Some("VPN"));
}

#[test]
fn absent_or_malformed_ipv4_settings_are_unknown() {
    for id in ["NO-IPV4", "BAD-MASK", "BAD-ADDRESS", "MISSING-MASK"] {
        let service = service(id).service;
        assert_eq!(service.ipv4_method, Ipv4Method::Unknown, "{id}");
        assert!(service.static_ipv4.is_empty(), "{id}");
        assert_eq!(service.static_router, None, "{id}");
    }
}

#[test]
fn a_missing_or_corrupt_file_is_a_typed_error_not_an_empty_list() {
    let file = std::env::temp_dir().join(format!("trace-net-{}.plist", std::process::id()));
    let error = Err(InventoryError::NetworkSettingsUnavailable);
    assert_eq!(read_services_from(&file), error);
    std::fs::write(&file, "not a property list").unwrap();
    let result = read_services_from(&file);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(result, error);
}
