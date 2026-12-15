//! ICMP echo through the socket type macOS gives to ordinary users.

use std::io::{self, ErrorKind, Read};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use socket2::{Domain, Protocol, Socket, Type};

use crate::macos;
use crate::scan::{EchoReply, Transport};

const ECHO_REPLY: u8 = 0;
const ECHO_REQUEST: u8 = 8;
const REQUEST_LENGTH: usize = 16;

/// Only [`crate::scan::Scanner`] can open one, so nothing is sent without an approval.
pub struct IcmpTransport {
    socket: Socket,
    interface: u32,
    started: Instant,
    /// Other programs' replies reach this socket too, so the payload marks our own.
    nonce: [u8; 8],
}

impl IcmpTransport {
    pub(crate) fn open(interface: &str) -> io::Result<Self> {
        let index = macos::interface_index(interface).ok_or(ErrorKind::NotFound)?;
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4))?;
        socket.bind_device_by_index_v4(NonZeroU32::new(index))?;
        // No router forwards a packet with TTL 1, even if a route changes mid-scan.
        socket.set_ttl_v4(1)?;
        Ok(Self {
            socket,
            interface: index,
            started: Instant::now(),
            nonce: random(),
        })
    }
}

impl Transport for IcmpTransport {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn is_direct(&mut self, target: Ipv4Addr) -> io::Result<bool> {
        macos::is_direct(target, self.interface)
    }

    fn neighbor(&mut self, target: Ipv4Addr) -> io::Result<Option<String>> {
        macos::neighbor(target, self.interface)
    }

    fn send_echo(&mut self, target: Ipv4Addr, seq: u16) -> io::Result<()> {
        let request = echo_request(seq, self.nonce);
        let target = SocketAddrV4::new(target, 0);
        let sent = self.socket.send_to(&request, &target.into())?;
        if sent == request.len() {
            Ok(())
        } else {
            Err(ErrorKind::WriteZero.into())
        }
    }

    fn receive(&mut self, wait: Duration) -> io::Result<Option<EchoReply>> {
        // Zero would mean no limit.
        let wait = wait.max(Duration::from_millis(1));
        self.socket.set_read_timeout(Some(wait))?;
        let mut buffer = [0u8; 2048];
        match (&self.socket).read(&mut buffer) {
            Ok(length) => Ok(echo_reply(&buffer[..length], self.nonce)),
            Err(error) => match error.kind() {
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted => Ok(None),
                _ => Err(error),
            },
        }
    }
}

pub(crate) fn random() -> [u8; 8] {
    let mut bytes = [0u8; 8];
    // SAFETY: the buffer has the stated size. The call cannot fail.
    unsafe { libc::arc4random_buf(bytes.as_mut_ptr().cast(), bytes.len()) };
    bytes
}

fn echo_request(seq: u16, nonce: [u8; 8]) -> [u8; REQUEST_LENGTH] {
    let mut packet = [0u8; REQUEST_LENGTH];
    packet[0] = ECHO_REQUEST;
    packet[4..6].copy_from_slice(&nonce[..2]);
    packet[6..8].copy_from_slice(&seq.to_be_bytes());
    packet[8..].copy_from_slice(&nonce);
    let checksum = checksum(&packet);
    packet[2..4].copy_from_slice(&checksum.to_be_bytes());
    packet
}

/// Internet checksum of an even number of bytes (RFC 1071).
fn checksum(packet: &[u8; REQUEST_LENGTH]) -> u16 {
    let (words, _) = packet.as_chunks::<2>();
    let sum: u32 = words
        .iter()
        .map(|w| u32::from(u16::from_be_bytes(*w)))
        .sum();
    // Eight words carry at most three bits, so two folds are enough.
    let sum = (sum & 0xFFFF) + (sum >> 16);
    !((sum & 0xFFFF) + (sum >> 16)) as u16
}

/// Reads an IPv4 packet as macOS delivers it, header included. `None` for anything but
/// an answer to one of our requests.
fn echo_reply(packet: &[u8], nonce: [u8; 8]) -> Option<EchoReply> {
    let first = *packet.first()?;
    let header_length = usize::from(first & 0x0F) * 4;
    if first >> 4 != 4 || header_length < 20 {
        return None;
    }
    let source: [u8; 4] = packet.get(12..16)?.try_into().ok()?;
    let icmp = packet.get(header_length..header_length + REQUEST_LENGTH)?;
    (icmp[0] == ECHO_REPLY && icmp[1] == 0 && icmp[4..6] == nonce[..2] && icmp[8..] == nonce).then(
        || EchoReply {
            from: source.into(),
            seq: u16::from_be_bytes([icmp[6], icmp[7]]),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONCE: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

    #[test]
    fn request_bytes_match_a_hand_computed_packet() {
        // 0800 + 0102 + 0103 + 0102 + 0304 + 0506 + 0708 = 1A19, complement E5E6.
        assert_eq!(
            echo_request(0x0103, NONCE),
            [8, 0, 0xE5, 0xE6, 1, 2, 1, 3, 1, 2, 3, 4, 5, 6, 7, 8]
        );
        // 0800 + 5 * FFFF + 0000 = 507FB, folded 07FB + 5 = 0800, complement F7FF.
        assert_eq!(echo_request(0, [0xFF; 8])[2..4], [0xF7, 0xFF]);
    }

    fn reply() -> Vec<u8> {
        let mut packet = vec![0x45, 0, 0, 36, 0, 0, 0, 0, 64, 1, 0, 0, 192, 0, 2, 7];
        packet.extend([192, 0, 2, 1]);
        packet.extend([0, 0, 0, 0, 1, 2, 1, 3, 1, 2, 3, 4, 5, 6, 7, 8]);
        packet
    }

    #[test]
    fn only_an_answer_to_our_own_request_counts() {
        let expected = EchoReply {
            from: [192, 0, 2, 7].into(),
            seq: 0x0103,
        };
        assert_eq!(echo_reply(&reply(), NONCE), Some(expected));
        // Version, header length, ICMP type and code, identifier, nonce.
        for (at, value) in [
            (0, 0x65),
            (0, 0x44),
            (20, 8),
            (20, 3),
            (21, 1),
            (24, 9),
            (35, 9),
        ] {
            let mut packet = reply();
            packet[at] = value;
            assert_eq!(echo_reply(&packet, NONCE), None, "byte {at}");
        }
        for length in 0..reply().len() {
            assert_eq!(
                echo_reply(&reply()[..length], NONCE),
                None,
                "{length} bytes"
            );
        }
        let mut with_options = reply();
        with_options[0] = 0x46;
        with_options.splice(20..20, [1, 1, 1, 1]);
        assert_eq!(echo_reply(&with_options, NONCE), Some(expected));
    }
}
