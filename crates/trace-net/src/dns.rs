//! The DNS servers that macOS uses. Reads the live state of macOS: no name is looked up and
//! no server is asked.

use serde::Serialize;

use crate::macos;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsServers {
    /// For names in general, in order. IPv4 and IPv6. Empty when macOS has none.
    pub general: Vec<String>,
    /// One entry for each service in use. An interface can have several.
    pub interfaces: Vec<InterfaceDns>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceDns {
    pub interface: String,
    pub servers: Vec<String>,
    /// Typed into the settings, instead of given by the network.
    pub manual: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DnsError {
    NetworkStateUnavailable,
}

pub fn read() -> Result<DnsServers, DnsError> {
    macos::dns_servers().ok_or(DnsError::NetworkStateUnavailable)
}
