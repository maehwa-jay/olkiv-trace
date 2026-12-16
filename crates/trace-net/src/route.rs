//! The IPv4 routing table and the neighbour (ARP) cache of the kernel, and questions about
//! one route. Changes nothing and sends nothing.

use std::io::{self, ErrorKind};
use std::net::Ipv4Addr;

use serde::Serialize;

use crate::macos;

/// Whether the kernel would send to `target` straight out of `interface`, without a
/// gateway, for a socket bound to that interface.
pub fn is_direct(interface: &str, target: Ipv4Addr) -> io::Result<bool> {
    let index = macos::interface_index(interface).ok_or(ErrorKind::NotFound)?;
    macos::is_direct(target, index)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteEntry {
    /// `0.0.0.0` with prefix 0 is a default route. There can be several.
    pub destination: Ipv4Addr,
    /// `None` when the mask is absent or not contiguous.
    pub prefix: Option<u8>,
    pub next_hop: NextHop,
    /// `None` when the interface has gone in the meantime.
    pub interface: Option<String>,
    /// Only for sockets bound to the interface. Other traffic does not take this route.
    pub scoped: bool,
    /// A copy that the kernel made of a wider route for one address.
    pub cloned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NextHop {
    /// `None` for a gateway that is not an IPv4 address.
    Gateway { address: Option<Ipv4Addr> },
    /// Straight out of the interface: a connected network, or a tunnel.
    Direct,
    /// The kernel discards what takes this route.
    Blocked,
}

/// What macOS would do now with a packet to `target` from an ordinary socket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteAnswer {
    pub target: Ipv4Addr,
    #[serde(flatten)]
    pub result: RouteResult,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RouteResult {
    Routed {
        /// The entry of the table that applies.
        route: RouteEntry,
        /// Address of this Mac that it would send from. Equal to the target for an address
        /// of this Mac.
        source: Option<Ipv4Addr>,
    },
    NoRoute,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Neighbor {
    pub address: Ipv4Addr,
    pub interface: Option<String>,
    pub mac: Option<String>,
    pub state: NeighborState,
    /// A broadcast or multicast address, so not one device.
    pub group: bool,
}

/// What the cache says. None of it tells whether a device is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NeighborState {
    /// Answered once, and the entry has not expired.
    Learned,
    /// Answered once. The kernel will ask again before it uses the entry.
    Expired,
    /// Entered without an expiry, by the kernel or by a person.
    Permanent,
    /// The kernel asked and has no answer, or not yet.
    Incomplete,
    /// The entry holds something that is no Ethernet address.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum RouteError {
    InvalidAddress,
    /// macOS did not answer the read.
    ReadFailed {
        os_error: Option<i32>,
    },
}

impl From<io::Error> for RouteError {
    fn from(error: io::Error) -> Self {
        Self::ReadFailed {
            os_error: error.raw_os_error(),
        }
    }
}

/// Every usable IPv4 route, in the order of the kernel.
pub fn read() -> Result<Vec<RouteEntry>, RouteError> {
    Ok(macos::route_table()?)
}

/// The whole neighbour cache. A device can be missing here only because this Mac has not
/// talked to it lately.
pub fn neighbors() -> Result<Vec<Neighbor>, RouteError> {
    Ok(macos::neighbors()?)
}

/// Asks the kernel for the route to one address. Nothing is sent to that address.
pub fn lookup(target: &str) -> Result<RouteAnswer, RouteError> {
    let target: Ipv4Addr = target
        .trim()
        .parse()
        .map_err(|_| RouteError::InvalidAddress)?;
    // 0.0.0.0/8 is no destination, but the kernel would answer with the default route.
    if target.octets()[0] == 0 {
        return Err(RouteError::InvalidAddress);
    }
    let result = match macos::lookup(target)? {
        Some((route, source)) => RouteResult::Routed { route, source },
        None => RouteResult::NoRoute,
    };
    Ok(RouteAnswer { target, result })
}
