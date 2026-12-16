//! Read-only inventory of network adapters and the macOS services configured on them.
//!
//! An adapter is one interface. macOS can hold several services for one interface, and
//! services for hardware that is unplugged, so services are listed inside the adapter.
//! `None` always means that macOS did not report the value.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::change::ServiceDetails;
use crate::macos;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NicInventory {
    /// Adapters with services first, in macOS service order, then the others.
    pub adapters: Vec<Adapter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Adapter {
    /// `None` for a service without an interface, such as a disconnected VPN.
    pub bsd_name: Option<String>,
    /// Whether the interface exists now. Unplugged adapters keep their services.
    pub present: bool,
    pub hardware_name: Option<String>,
    pub kind: AdapterKind,
    /// Address in use now. Wi-Fi may use a private address instead of its hardware one.
    pub mac: Option<String>,
    pub hardware_mac: Option<String>,
    pub link: LinkState,
    /// Nominal rate from the driver, only while the link is up.
    pub speed_bps: Option<u64>,
    /// Addresses the interface has now, which can differ from the service settings.
    pub ipv4: Vec<Ipv4Assignment>,
    /// Router in use now. `None` when macOS reports none or more than one.
    pub gateway: Option<Ipv4Addr>,
    /// Whether macOS uses this interface as its primary IPv4 interface. Routes that a
    /// program added without telling macOS are not considered.
    pub default_route: bool,
    /// Identity that survives renaming, replugging and IP changes. `None` when the
    /// adapter has no hardware address of its own or shares it with another adapter.
    pub fingerprint: Option<String>,
    pub services: Vec<NetworkService>,
}

/// Anything that is not certainly physical Ethernet or Wi-Fi is `Vpn` or `Virtual`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AdapterKind {
    Ethernet,
    Wifi,
    Vpn,
    Virtual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LinkState {
    Up,
    Down,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ipv4Assignment {
    pub address: Ipv4Addr,
    /// `None` when the mask is absent or not contiguous.
    pub prefix: Option<u8>,
}

/// One service of the current macOS network location, as saved in its settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkService {
    pub id: String,
    pub name: Option<String>,
    pub enabled: bool,
    pub ipv4_method: Ipv4Method,
    /// Saved static addresses; empty for every other method.
    pub static_ipv4: Vec<Ipv4Assignment>,
    pub static_router: Option<Ipv4Addr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Ipv4Method {
    Dhcp,
    Static,
    /// Read successfully, but neither of the above: off, VPN, BootP and so on.
    Other,
    /// Absent or not understood.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InventoryError {
    InterfaceListUnavailable,
    NetworkStateUnavailable,
    NetworkSettingsUnavailable,
}

/// A saved service and the interface it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceRecord {
    pub service: NetworkService,
    pub port: Port,
}

/// What SystemConfiguration knows about an interface.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Port {
    pub bsd_name: Option<String>,
    pub interface_type: Option<String>,
    pub hardware_name: Option<String>,
    pub hardware_mac: Option<String>,
}

/// What the kernel reports for an interface that exists now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KernelInterface {
    pub name: String,
    pub mac: Option<String>,
    pub baud_rate: Option<u64>,
    pub ipv4: Vec<Ipv4Assignment>,
}

/// Live values from the SystemConfiguration dynamic store.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LiveState {
    /// Interface name and whether its link is active.
    pub links: Vec<(String, bool)>,
    pub services: Vec<LiveService>,
    /// IDs of the services that hold a DHCP lease.
    pub dhcp_leases: Vec<String>,
    pub primary_interface: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveService {
    pub id: String,
    pub interface: String,
    pub router: Option<Ipv4Addr>,
}

pub fn read() -> Result<NicInventory, InventoryError> {
    Ok(read_with_details()?.0)
}

/// BSD names with their routers.
pub(crate) type Routers = Vec<(String, Vec<Ipv4Addr>)>;

/// Also every router in use of each interface, where [`Adapter::gateway`] cannot tell none
/// from several.
pub(crate) fn read_with_routers() -> Result<(NicInventory, Routers), InventoryError> {
    let saved = macos::services(None)?;
    let ports = macos::ports()?;
    let kernel = macos::kernel_interfaces()?;
    let live = macos::live_state()?;
    let routers = kernel.iter().map(|interface| {
        let routers = routers(&interface.name, Some(interface), &live);
        (interface.name.clone(), routers.into_iter().collect())
    });
    let routers = routers.collect();
    let records = saved.into_iter().map(|service| service.record).collect();
    Ok((assemble(records, &ports, &kernel, &live), routers))
}

pub(crate) fn read_with_details() -> Result<(NicInventory, Vec<ServiceDetails>), InventoryError> {
    let saved = macos::services(None)?;
    let ports = macos::ports()?;
    let kernel = macos::kernel_interfaces()?;
    let live = macos::live_state()?;
    let mut details = Vec::new();
    let mut records = Vec::new();
    for service in saved {
        details.push(ServiceDetails {
            dhcp_lease: Some(live.dhcp_leases.contains(&service.record.service.id)),
            service_id: service.record.service.id.clone(),
            dhcp_client_id: service.dhcp_client_id,
            unsupported: service.unsupported,
        });
        records.push(service.record);
    }
    Ok((assemble(records, &ports, &kernel, &live), details))
}

/// Services of the current location in a preferences file, in service order.
pub fn read_services_from(file: &Path) -> Result<Vec<ServiceRecord>, InventoryError> {
    let saved = macos::services(Some(file))?;
    Ok(saved.into_iter().map(|service| service.record).collect())
}

pub fn assemble(
    records: Vec<ServiceRecord>,
    ports: &[Port],
    kernel: &[KernelInterface],
    live: &LiveState,
) -> NicInventory {
    let mut adapters: Vec<Adapter> = Vec::new();
    for ServiceRecord { service, port } in records {
        // A connected VPN service learns its interface only from the live state.
        let bsd_name = port.bsd_name.clone().or_else(|| {
            let found = live.services.iter().find(|entry| entry.id == service.id)?;
            Some(found.interface.clone())
        });
        let existing = adapters
            .iter_mut()
            .find(|adapter| bsd_name.is_some() && adapter.bsd_name == bsd_name);
        match existing {
            Some(adapter) => adapter.services.push(service),
            None => {
                let mut adapter = adapter(Port { bsd_name, ..port }, ports, kernel, live);
                adapter.services.push(service);
                adapters.push(adapter);
            }
        }
    }
    for interface in kernel {
        let bsd_name = Some(interface.name.clone());
        if !adapters.iter().any(|adapter| adapter.bsd_name == bsd_name) {
            let port = Port {
                bsd_name,
                ..Port::default()
            };
            adapters.push(adapter(port, ports, kernel, live));
        }
    }
    drop_shared_fingerprints(&mut adapters);
    NicInventory { adapters }
}

/// Describes one interface. `saved` fills in for hardware that is not plugged in.
fn adapter(saved: Port, ports: &[Port], kernel: &[KernelInterface], live: &LiveState) -> Adapter {
    let name = saved.bsd_name.as_deref();
    let current = kernel
        .iter()
        .find(|entry| Some(entry.name.as_str()) == name);
    let port = ports
        .iter()
        .find(|port| name.is_some() && port.bsd_name.as_deref() == name)
        .unwrap_or(&saved);

    let kind = kind(port.interface_type.as_deref(), name);
    let link = match live
        .links
        .iter()
        .find(|(link, _)| Some(link.as_str()) == name)
    {
        Some((_, true)) => LinkState::Up,
        Some((_, false)) => LinkState::Down,
        None => LinkState::Unknown,
    };
    let routers = name.map_or_else(BTreeSet::new, |name| routers(name, current, live));
    let fingerprint = match (kind, &port.hardware_mac) {
        (AdapterKind::Ethernet, Some(mac)) => Some(format!("ethernet/{mac}")),
        (AdapterKind::Wifi, Some(mac)) => Some(format!("wifi/{mac}")),
        _ => None,
    };

    Adapter {
        present: current.is_some(),
        hardware_name: port.hardware_name.clone(),
        kind,
        mac: current.and_then(|entry| entry.mac.clone()),
        hardware_mac: port.hardware_mac.clone(),
        link,
        speed_bps: current
            .and_then(|entry| entry.baud_rate)
            .filter(|rate| *rate > 0 && link == LinkState::Up),
        ipv4: current.map(|entry| entry.ipv4.clone()).unwrap_or_default(),
        gateway: routers.first().copied().filter(|_| routers.len() == 1),
        default_route: name.is_some() && live.primary_interface.as_deref() == name,
        fingerprint,
        services: Vec::new(),
        bsd_name: saved.bsd_name,
    }
}

fn routers(name: &str, current: Option<&KernelInterface>, live: &LiveState) -> BTreeSet<Ipv4Addr> {
    let mut routers: BTreeSet<Ipv4Addr> = live
        .services
        .iter()
        .filter(|entry| entry.interface == name)
        .filter_map(|entry| entry.router)
        .collect();
    if routers.len() > 1 {
        // For a service without a router, macOS may name an address of the adapter itself.
        routers.retain(|router| {
            current.is_none_or(|entry| entry.ipv4.iter().all(|own| own.address != *router))
        });
    }
    routers
}

fn kind(interface_type: Option<&str>, bsd_name: Option<&str>) -> AdapterKind {
    match interface_type {
        Some("Ethernet") => AdapterKind::Ethernet,
        Some("IEEE80211") => AdapterKind::Wifi,
        Some("VPN" | "PPP" | "PPTP" | "L2TP" | "IPSec") => AdapterKind::Vpn,
        Some(_) => AdapterKind::Virtual,
        None => {
            let tunnel = ["utun", "ipsec", "ppp", "tun", "tap"];
            match bsd_name {
                Some(name) if tunnel.iter().any(|prefix| name.starts_with(prefix)) => {
                    AdapterKind::Vpn
                }
                _ => AdapterKind::Virtual,
            }
        }
    }
}

/// Two adapters with the same hardware address cannot be told apart by it.
fn drop_shared_fingerprints(adapters: &mut [Adapter]) {
    let all: Vec<_> = adapters.iter().map(|a| a.fingerprint.clone()).collect();
    for adapter in adapters {
        if all
            .iter()
            .filter(|other| **other == adapter.fingerprint)
            .count()
            > 1
        {
            adapter.fingerprint = None;
        }
    }
}

/// Prefix length of a contiguous mask.
pub(crate) fn prefix_of(mask: Ipv4Addr) -> Option<u8> {
    let bits = mask.to_bits();
    (bits.leading_ones() + bits.trailing_zeros() >= 32).then(|| bits.leading_ones() as u8)
}
