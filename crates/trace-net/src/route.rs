//! One question to the routing table of the kernel. Changes nothing and sends nothing.

use std::io::{self, ErrorKind};
use std::net::Ipv4Addr;

use crate::macos;

/// Whether the kernel would send to `target` straight out of `interface`, without a
/// gateway, for a socket bound to that interface.
pub fn is_direct(interface: &str, target: Ipv4Addr) -> io::Result<bool> {
    let index = macos::interface_index(interface).ok_or(ErrorKind::NotFound)?;
    macos::is_direct(target, index)
}
