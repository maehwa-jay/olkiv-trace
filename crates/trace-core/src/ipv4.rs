//! IPv4 values typed by a user. No private-range whitelist: closed networks may use
//! any unicast block.

use std::fmt;
use std::net::Ipv4Addr;

use serde::{Serialize, Serializer};

/// A host address together with the prefix of its network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ipv4Cidr {
    address: Ipv4Addr,
    prefix: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CidrError {
    InvalidAddress,
    /// Missing, not a number, or outside 1 to 32.
    InvalidPrefix,
    /// Well formed, but no adapter may have it: the network or broadcast address of
    /// its subnet, or a loopback, link-local, multicast or reserved address.
    UnusableHost,
}

impl Ipv4Cidr {
    /// Reads `address/prefix` for an address that an adapter can have.
    pub fn parse_host(text: &str) -> Result<Self, CidrError> {
        let (address, prefix) = match text.trim().split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (text.trim(), None),
        };
        let address: Ipv4Addr = address.parse().map_err(|_| CidrError::InvalidAddress)?;
        let prefix = prefix
            // `u8::from_str` would also accept "+24" and "024".
            .filter(|digits| !digits.starts_with(['+', '0']))
            .and_then(|digits| digits.parse().ok())
            .filter(|prefix| (1..=32).contains(prefix))
            .ok_or(CidrError::InvalidPrefix)?;

        let cidr = Self { address, prefix };
        // Subnets of one or two addresses have no network or broadcast address.
        let edge = prefix <= 30 && (address == cidr.network() || address == cidr.broadcast());
        if edge || !is_unicast(address) || address.is_loopback() || address.is_link_local() {
            return Err(CidrError::UnusableHost);
        }
        Ok(cidr)
    }

    pub fn address(self) -> Ipv4Addr {
        self.address
    }

    pub fn prefix(self) -> u8 {
        self.prefix
    }

    pub fn network(self) -> Ipv4Addr {
        Ipv4Addr::from_bits(self.address.to_bits() & self.mask())
    }

    pub fn broadcast(self) -> Ipv4Addr {
        Ipv4Addr::from_bits(self.address.to_bits() | !self.mask())
    }

    fn mask(self) -> u32 {
        u32::MAX << (32 - self.prefix)
    }
}

impl fmt::Display for Ipv4Cidr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.address, self.prefix)
    }
}

impl Serialize for Ipv4Cidr {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Outside 0.0.0.0/8, multicast, and everything from 240.0.0.0 up.
pub fn is_unicast(address: Ipv4Addr) -> bool {
    (1..224).contains(&address.octets()[0])
}
