//! Which addresses a scan may probe. Pure arithmetic; `trace-net` asks the OS for routes.

use std::net::Ipv4Addr;

use serde::Serialize;

use crate::ipv4::Ipv4Cidr;

/// Largest range one scan may cover.
pub const MAX_ADDRESSES: u32 = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanTargets {
    pub addresses: Vec<Ipv4Addr>,
    /// Addresses of the range that are left out: network and broadcast addresses, and
    /// the adapter's own.
    pub excluded: Vec<Ipv4Addr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TargetError {
    /// Neither an IPv4 address nor `address/prefix`.
    InvalidRange,
    TooManyAddresses {
        limit: u32,
    },
    /// Not entirely inside one subnet of the adapter.
    OffLink,
    /// Only a network or broadcast address, or the adapter's own address.
    NothingToProbe,
}

/// Lists the addresses of `range`, a single address or a CIDR block, that an adapter
/// with the `assigned` addresses can reach without a router.
pub fn targets(range: &str, assigned: &[Ipv4Cidr]) -> Result<ScanTargets, TargetError> {
    let range = match range.trim().parse() {
        Ok(address) => Ipv4Cidr::new(address, 32),
        Err(_) => Ipv4Cidr::parse(range).ok(),
    }
    .ok_or(TargetError::InvalidRange)?;
    let (first, last) = (range.network(), range.broadcast());
    // Before anything is listed, so a huge range costs nothing.
    if last.to_bits() - first.to_bits() >= MAX_ADDRESSES {
        return Err(TargetError::TooManyAddresses {
            limit: MAX_ADDRESSES,
        });
    }
    if !assigned
        .iter()
        .any(|subnet| subnet.contains(first) && subnet.contains(last))
    {
        return Err(TargetError::OffLink);
    }

    // This Mac answers for its own address itself, which says nothing about the cable.
    // On the loopback interface that is the purpose.
    let own = |address: Ipv4Addr| {
        !address.is_loopback() && assigned.iter().any(|subnet| subnet.address() == address)
    };
    let (excluded, addresses): (Vec<_>, Vec<_>) = (first.to_bits()..=last.to_bits())
        .map(Ipv4Addr::from_bits)
        .partition(|&address| {
            own(address) || assigned.iter().any(|subnet| subnet.is_edge(address))
        });
    if addresses.is_empty() {
        return Err(TargetError::NothingToProbe);
    }
    Ok(ScanTargets {
        addresses,
        excluded,
    })
}
