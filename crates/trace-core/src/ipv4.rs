//! IPv4 values typed by a user. No private-range whitelist: closed networks may use
//! any unicast block.

use std::fmt;
use std::net::Ipv4Addr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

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
    /// `None` for a prefix outside 1 to 32.
    pub fn new(address: Ipv4Addr, prefix: u8) -> Option<Self> {
        (1..=32)
            .contains(&prefix)
            .then_some(Self { address, prefix })
    }

    /// Reads `address/prefix` without judging what the address is used for.
    pub fn parse(text: &str) -> Result<Self, CidrError> {
        let (address, prefix) = match text.trim().split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (text.trim(), None),
        };
        let address = address.parse().map_err(|_| CidrError::InvalidAddress)?;
        prefix
            // `u8::from_str` would also accept "+24" and "024".
            .filter(|digits| !digits.starts_with(['+', '0']))
            .and_then(|digits| digits.parse().ok())
            .and_then(|prefix| Self::new(address, prefix))
            .ok_or(CidrError::InvalidPrefix)
    }

    /// Reads `address/prefix` for an address that an adapter can have.
    pub fn parse_host(text: &str) -> Result<Self, CidrError> {
        let cidr = Self::parse(text)?;
        match cidr.is_usable_host() {
            true => Ok(cidr),
            false => Err(CidrError::UnusableHost),
        }
    }

    /// Whether an adapter can have this address, see [`CidrError::UnusableHost`].
    pub fn is_usable_host(self) -> bool {
        let address = self.address;
        !self.is_edge(address)
            && is_unicast(address)
            && !address.is_loopback()
            && !address.is_link_local()
    }

    pub fn address(self) -> Ipv4Addr {
        self.address
    }

    pub fn prefix(self) -> u8 {
        self.prefix
    }

    pub fn network(self) -> Ipv4Addr {
        Ipv4Addr::from_bits(self.address.to_bits() & self.mask().to_bits())
    }

    pub fn broadcast(self) -> Ipv4Addr {
        Ipv4Addr::from_bits(self.address.to_bits() | !self.mask().to_bits())
    }

    /// Whether this is the network or broadcast address. Subnets of one or two addresses
    /// have neither.
    pub fn is_edge(self, address: Ipv4Addr) -> bool {
        self.prefix <= 30 && (address == self.network() || address == self.broadcast())
    }

    pub fn contains(self, address: Ipv4Addr) -> bool {
        (self.network()..=self.broadcast()).contains(&address)
    }

    /// Whether any address belongs to both subnets.
    pub fn overlaps(self, other: Self) -> bool {
        self.contains(other.network()) || other.contains(self.network())
    }

    pub fn mask(self) -> Ipv4Addr {
        Ipv4Addr::from_bits(u32::MAX << (32 - self.prefix))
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

impl<'de> Deserialize<'de> for Ipv4Cidr {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(|_| de::Error::custom("not an IPv4 address with prefix"))
    }
}

/// Outside 0.0.0.0/8, multicast, and everything from 240.0.0.0 up.
pub fn is_unicast(address: Ipv4Addr) -> bool {
    (1..224).contains(&address.octets()[0])
}
