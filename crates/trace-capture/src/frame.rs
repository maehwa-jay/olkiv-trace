//! Finds the UDP datagram inside one captured frame.
//!
//! Nothing is guessed: a frame that does not hold one complete IPv4 UDP datagram is
//! reported with the reason. IP and UDP checksums are not verified, because a capture on
//! the sending host sees them before the adapter has filled them in.

use std::net::{Ipv4Addr, SocketAddrV4};

use serde::Serialize;

/// Link-layer formats this parser reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LinkType {
    /// Ethernet II, with any number of VLAN tags.
    Ethernet,
    /// BSD loopback and tunnels: a four-byte address family, then the IP packet.
    Loopback,
    RawIp,
}

impl LinkType {
    /// From the value `pcap_datalink` returns on macOS.
    pub(crate) fn from_dlt(dlt: i32) -> Option<Self> {
        match dlt {
            0 | 108 => Some(Self::Loopback),
            1 => Some(Self::Ethernet),
            12 | 228 => Some(Self::RawIp),
            _ => None,
        }
    }

    pub(crate) fn dlt(self) -> i32 {
        match self {
            Self::Loopback => 0,
            Self::Ethernet => 1,
            Self::RawIp => 12,
        }
    }

    /// The value in the header of a capture file, which is not always the `DLT_` value.
    pub(crate) fn file_value(self) -> u32 {
        match self {
            Self::Loopback => 0,
            Self::Ethernet => 1,
            Self::RawIp => 101,
        }
    }
}

/// One frame as captured, before any parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawFrame<'a> {
    pub unix_micros: u64,
    /// Size of the original frame, which may exceed `bytes`.
    pub wire_len: usize,
    pub bytes: &'a [u8],
}

/// Why a frame yields no UDP datagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FrameIssue {
    /// Part of a fragmented UDP datagram. Fragments are not reassembled.
    Fragmented,
    /// The capture kept fewer bytes than were on the wire, and needed ones are missing.
    Truncated,
    /// The lengths in the headers contradict each other or the size on the wire.
    Malformed,
    /// IPv6 is not supported.
    Ipv6,
    /// Not UDP, for example ARP or TCP. Normal on any network.
    OtherProtocol,
}

/// Frames that held no usable UDP datagram, counted by `FrameIssue`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedFrames {
    pub fragmented: u64,
    pub truncated: u64,
    pub malformed: u64,
    pub ipv6: u64,
    pub other_protocol: u64,
}

impl SkippedFrames {
    pub(crate) fn plus(self, other: Self) -> Self {
        Self {
            fragmented: self.fragmented + other.fragmented,
            truncated: self.truncated + other.truncated,
            malformed: self.malformed + other.malformed,
            ipv6: self.ipv6 + other.ipv6,
            other_protocol: self.other_protocol + other.other_protocol,
        }
    }

    pub(crate) fn add(&mut self, issue: FrameIssue) {
        *match issue {
            FrameIssue::Fragmented => &mut self.fragmented,
            FrameIssue::Truncated => &mut self.truncated,
            FrameIssue::Malformed => &mut self.malformed,
            FrameIssue::Ipv6 => &mut self.ipv6,
            FrameIssue::OtherProtocol => &mut self.other_protocol,
        } += 1;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Datagram<'a> {
    pub src: SocketAddrV4,
    pub dst: SocketAddrV4,
    pub payload: &'a [u8],
}

/// `wire_len` is the size of the original frame, which may exceed `captured`.
pub fn parse_frame(
    link: LinkType,
    captured: &[u8],
    wire_len: usize,
) -> Result<Datagram<'_>, FrameIssue> {
    let mut frame = Reader {
        rest: captured,
        wire_left: wire_len.max(captured.len()),
    };
    match link {
        LinkType::Ethernet => {
            frame.take(12)?;
            let mut ether_type = frame.take_u16()?;
            // 802.1Q, 802.1ad and the older QinQ value.
            while matches!(ether_type, 0x8100 | 0x88A8 | 0x9100) {
                frame.take(2)?;
                ether_type = frame.take_u16()?;
            }
            match ether_type {
                0x0800 => {}
                0x86DD => return Err(FrameIssue::Ipv6),
                _ => return Err(FrameIssue::OtherProtocol),
            }
        }
        LinkType::Loopback => {
            let family = frame.take(4)?;
            let family = u32::from_le_bytes([family[0], family[1], family[2], family[3]]);
            // The byte order is that of the capturing host. Every family fits in 16 bits.
            let family = if family > 0xFFFF {
                family.swap_bytes()
            } else {
                family
            };
            match family {
                2 => {}
                // NetBSD and OpenBSD, FreeBSD, macOS.
                24 | 28 | 30 => return Err(FrameIssue::Ipv6),
                _ => return Err(FrameIssue::OtherProtocol),
            }
        }
        LinkType::RawIp => {
            if captured.first().is_some_and(|first| first >> 4 == 6) {
                return Err(FrameIssue::Ipv6);
            }
        }
    }
    parse_ipv4(frame)
}

fn parse_ipv4(mut packet: Reader<'_>) -> Result<Datagram<'_>, FrameIssue> {
    let on_wire = packet.wire_left;
    let header = packet.take(20)?;
    let header_len = usize::from(header[0] & 0x0F) * 4;
    if header[0] >> 4 != 4 || header_len < 20 {
        return Err(FrameIssue::Malformed);
    }
    if header[9] != 17 {
        return Err(FrameIssue::OtherProtocol);
    }
    // The "more fragments" bit and the 13-bit offset.
    if be16(&header[6..]) & 0x3FFF != 0 {
        return Err(FrameIssue::Fragmented);
    }
    let total_len = usize::from(be16(&header[2..]));
    if total_len > on_wire {
        return Err(FrameIssue::Malformed);
    }
    packet.take(header_len - 20)?;

    let udp = packet.take(8)?;
    let udp_len = usize::from(be16(&udp[4..]));
    if udp_len < 8 || header_len + udp_len > total_len {
        return Err(FrameIssue::Malformed);
    }
    let address =
        |at: usize| Ipv4Addr::new(header[at], header[at + 1], header[at + 2], header[at + 3]);
    Ok(Datagram {
        src: SocketAddrV4::new(address(12), be16(udp)),
        dst: SocketAddrV4::new(address(16), be16(&udp[2..])),
        payload: packet.take(udp_len - 8)?,
    })
}

struct Reader<'a> {
    rest: &'a [u8],
    /// Bytes from here to the end of the original frame, captured or not.
    wire_left: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], FrameIssue> {
        if len > self.wire_left {
            return Err(FrameIssue::Malformed);
        }
        let (taken, rest) = self
            .rest
            .split_at_checked(len)
            .ok_or(FrameIssue::Truncated)?;
        self.rest = rest;
        self.wire_left -= len;
        Ok(taken)
    }

    fn take_u16(&mut self) -> Result<u16, FrameIssue> {
        self.take(2).map(be16)
    }
}

/// The first two bytes as a big-endian number.
fn be16(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}
