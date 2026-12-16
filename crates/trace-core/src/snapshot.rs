//! The network configuration of this Mac at one moment, and what differs between two of
//! them. It is a record for reading. Nothing here can put a configuration back.

mod compare;
mod store;

use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

pub use compare::{
    AdapterDifference, Comparison, Difference, DifferenceKind, Field, FieldDifference, Match,
    RouteDifference, RouteVia, compare,
};
pub use store::{MAX_SNAPSHOTS, SnapshotError, SnapshotStore, StoredSnapshot};

/// `None` always means that macOS did not report the value. An empty list means none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Configuration {
    pub adapters: Vec<AdapterState>,
    /// Servers for names in general, in order.
    pub dns: Option<Vec<String>>,
    /// Without the copies that the kernel makes for single addresses.
    pub routes: Option<Vec<RouteState>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterState {
    /// Of the hardware. `None` for an adapter without a hardware address of its own.
    pub identity: Option<String>,
    /// BSD name, which can change and can go to another adapter.
    pub interface: Option<String>,
    /// For display only.
    pub label: Option<String>,
    pub present: bool,
    /// Physical Ethernet.
    pub wired: bool,
    /// Whether the link is up.
    pub link: Option<bool>,
    /// Only while the link is up.
    pub speed_bps: Option<u64>,
    pub ipv4: Vec<AddressState>,
    pub gateways: Vec<Ipv4Addr>,
    pub dns: Option<Vec<String>>,
    /// Whether macOS prefers this adapter for IPv4.
    pub primary: bool,
    pub services: Vec<ServiceState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddressState {
    pub address: Ipv4Addr,
    pub prefix: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceState {
    pub id: String,
    pub name: Option<String>,
    pub enabled: bool,
    pub method: Option<Method>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Method {
    Dhcp,
    Static,
    /// Off, VPN, BootP and so on.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RouteState {
    pub destination: Ipv4Addr,
    pub prefix: Option<u8>,
    pub hop: Hop,
    pub interface: Option<String>,
    /// Only for traffic bound to the interface.
    pub scoped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Hop {
    /// `None` for a gateway that is not an IPv4 address.
    Gateway {
        address: Option<Ipv4Addr>,
    },
    Direct,
    Blocked,
}
