//! Direct UDP: an ordinary socket that receives what is sent to this Mac.
//!
//! It sees payloads and the endpoints the OS reports, never the original frames, and
//! nothing that is addressed to another host.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ffi::{CStr, CString};
use std::io::{self, ErrorKind};
use std::mem::{MaybeUninit, size_of, zeroed};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::os::fd::AsRawFd;
use std::ptr;
use std::time::Duration;

use socket2::{Domain, Protocol, Socket, Type};
use trace_core::metrics::{Destination, FlowKey};

use crate::session::{Arrival, Source};
use crate::{BindFailure, CaptureError};

/// Upper bound on how long a stop request waits for a silent socket.
const POLL_INTERVAL: Duration = Duration::from_millis(100);
/// No IPv4 datagram is larger, so a payload is never cut short.
const MAX_DATAGRAM: usize = 65_535;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdpConfig {
    /// `0.0.0.0` receives on every local address. Port 0 lets the OS choose.
    pub bind: SocketAddrV4,
    /// BSD name. Packets the OS reports on any other interface are ignored, uncounted.
    pub interface: Option<String>,
}

pub struct UdpSource {
    socket: UdpSocket,
    local: SocketAddrV4,
    /// Compared by name, because an adapter that was unplugged can return with another index.
    interface: Option<String>,
    buffer: Box<[u8]>,
    interface_names: HashMap<u32, String>,
}

impl UdpSource {
    pub fn bind(config: &UdpConfig) -> Result<Self, CaptureError> {
        if config.bind.ip().is_multicast() {
            return Err(CaptureError::MulticastUnsupported);
        }
        if let Some(name) = &config.interface {
            interface_index(name)?;
        }

        // No address or port reuse: a second listener must fail, not share the packets.
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))
            .and_then(|socket| {
                // Before the bind, so the first packet has its destination too.
                report_destination(&socket, true)?;
                socket.set_read_timeout(Some(POLL_INTERVAL))?;
                Ok(socket)
            })
            .map_err(socket_failed)?;
        socket.bind(&config.bind.into()).map_err(bind_failed)?;
        let local = socket
            .local_addr()
            .map_err(socket_failed)?
            .as_socket_ipv4()
            .expect("an IPv4 socket has an IPv4 address");
        Ok(Self {
            socket: socket.into(),
            local,
            interface: config.interface.clone(),
            buffer: vec![0; MAX_DATAGRAM].into_boxed_slice(),
            interface_names: HashMap::new(),
        })
    }

    /// The bound address, with the real port when the OS chose it.
    pub fn local_addr(&self) -> SocketAddrV4 {
        self.local
    }

    fn capture_point(&mut self, interface: Option<u32>) -> String {
        match interface.and_then(|index| known_name(&mut self.interface_names, index)) {
            Some(name) => format!("direct_udp:{name}"),
            None => "direct_udp".into(),
        }
    }
}

fn known_name(names: &mut HashMap<u32, String>, index: u32) -> Option<&str> {
    match names.entry(index) {
        Entry::Occupied(known) => Some(known.into_mut()),
        Entry::Vacant(unknown) => Some(unknown.insert(interface_name(index)?)),
    }
}

impl Source for UdpSource {
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
        let datagram = match receive_datagram(&self.socket, &mut self.buffer) {
            Ok(datagram) => datagram,
            Err(error) => {
                return match error.kind() {
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted => {
                        Ok(None)
                    }
                    _ => Err(socket_failed(error)),
                };
            }
        };
        // IP_BOUND_IF is no substitute: macOS still delivers loopback packets with it.
        if let (Some(wanted), Some((index, _))) = (&self.interface, datagram.arrival)
            && known_name(&mut self.interface_names, index) != Some(wanted)
        {
            return Ok(None);
        }
        Ok(Some(Arrival {
            payload: self.buffer[..datagram.len].to_vec(),
            captured: None,
            flow: FlowKey {
                capture_point: self.capture_point(datagram.arrival.map(|(index, _)| index)),
                src: datagram.src,
                dst: Destination {
                    address: datagram.arrival.map(|(_, address)| address),
                    port: self.local.port(),
                },
            },
        }))
    }

    /// macOS counts full socket buffers for the whole system, not for one socket.
    fn kernel_drops(&self) -> Option<u64> {
        None
    }
}

struct Datagram {
    len: usize,
    src: SocketAddrV4,
    /// Interface index and destination address, when the OS reported them.
    arrival: Option<(u32, Ipv4Addr)>,
}

fn receive_datagram(socket: &UdpSocket, buffer: &mut [u8]) -> io::Result<Datagram> {
    // u64 keeps the control buffer aligned for its headers.
    let mut control = [0_u64; 16];
    let mut src = MaybeUninit::<libc::sockaddr_in>::zeroed();
    let mut data = libc::iovec {
        iov_base: buffer.as_mut_ptr().cast(),
        iov_len: buffer.len(),
    };
    // SAFETY: msghdr is plain data for which all zeroes is valid.
    let mut message: libc::msghdr = unsafe { zeroed() };
    message.msg_name = src.as_mut_ptr().cast();
    message.msg_namelen = size_of::<libc::sockaddr_in>() as libc::socklen_t;
    message.msg_iov = &raw mut data;
    message.msg_iovlen = 1;
    message.msg_control = control.as_mut_ptr().cast();
    message.msg_controllen = size_of_val(&control) as libc::socklen_t;

    // SAFETY: every pointer in `message` is valid for its stated length.
    let len = unsafe { libc::recvmsg(socket.as_raw_fd(), &raw mut message, 0) };
    let len = usize::try_from(len).map_err(|_| io::Error::last_os_error())?;

    // SAFETY: zero-initialised, then filled by the kernel for this IPv4 socket.
    let src = unsafe { src.assume_init() };
    Ok(Datagram {
        len,
        src: SocketAddrV4::new(ipv4(src.sin_addr), u16::from_be(src.sin_port)),
        arrival: packet_info(&message),
    })
}

fn packet_info(message: &libc::msghdr) -> Option<(u32, Ipv4Addr)> {
    // SAFETY: `message` was filled by recvmsg and its control buffer is still alive. The
    // CMSG functions stay inside msg_controllen, and the read does not assume alignment.
    unsafe {
        let mut header = libc::CMSG_FIRSTHDR(message);
        while !header.is_null() {
            let wanted = libc::CMSG_LEN(size_of::<libc::in_pktinfo>() as u32);
            if (*header).cmsg_level == libc::IPPROTO_IP
                && (*header).cmsg_type == libc::IP_PKTINFO
                && (*header).cmsg_len >= wanted
            {
                let info: libc::in_pktinfo = ptr::read_unaligned(libc::CMSG_DATA(header).cast());
                return Some((info.ipi_ifindex, ipv4(info.ipi_addr)));
            }
            header = libc::CMSG_NXTHDR(message, header);
        }
    }
    None
}

fn report_destination(socket: &impl AsRawFd, enabled: bool) -> io::Result<()> {
    let value = libc::c_int::from(enabled);
    // SAFETY: the option value points to a c_int of the stated size.
    let result = unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            libc::IPPROTO_IP,
            libc::IP_PKTINFO,
            (&raw const value).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub(crate) fn interface_index(name: &str) -> Result<u32, CaptureError> {
    CString::new(name)
        .ok()
        // SAFETY: the name is NUL-terminated and outlives the call.
        .map(|c_name| unsafe { libc::if_nametoindex(c_name.as_ptr()) })
        .filter(|index| *index != 0)
        .ok_or_else(|| CaptureError::InterfaceNotFound { name: name.into() })
}

fn interface_name(index: u32) -> Option<String> {
    let mut name = [0 as libc::c_char; libc::IF_NAMESIZE];
    // SAFETY: the buffer has the IF_NAMESIZE bytes the call requires, and a non-null
    // result means it holds a NUL-terminated name.
    unsafe {
        (!libc::if_indextoname(index, name.as_mut_ptr()).is_null())
            .then(|| CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned())
    }
}

fn ipv4(address: libc::in_addr) -> Ipv4Addr {
    Ipv4Addr::from(u32::from_be(address.s_addr))
}

fn socket_failed(error: io::Error) -> CaptureError {
    CaptureError::SocketFailed {
        os_error: error.raw_os_error(),
    }
}

fn bind_failed(error: io::Error) -> CaptureError {
    CaptureError::BindFailed {
        reason: match error.kind() {
            ErrorKind::AddrInUse => BindFailure::AddressInUse,
            ErrorKind::AddrNotAvailable => BindFailure::AddressNotAvailable,
            ErrorKind::PermissionDenied => BindFailure::PermissionDenied,
            _ => BindFailure::Other,
        },
        os_error: error.raw_os_error(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks the real kernel to stop reporting the destination, then receives a packet.
    #[test]
    fn destination_is_unknown_when_the_os_does_not_report_it() {
        let mut source = UdpSource::bind(&UdpConfig {
            bind: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0),
            interface: None,
        })
        .unwrap();
        report_destination(&source.socket, false).unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender.send_to(b"x", source.local_addr()).unwrap();

        let arrival = (0..50).find_map(|_| source.receive().unwrap()).unwrap();
        assert_eq!(arrival.payload, b"x");
        assert_eq!(arrival.flow.dst.address, None);
        assert_eq!(arrival.flow.dst.port, source.local_addr().port());
        assert_eq!(arrival.flow.capture_point, "direct_udp");
    }
    /// macOS gives an adapter that returns a new index, which the capture has never seen.
    #[test]
    fn the_chosen_interface_is_recognised_by_its_name() {
        let mut source = UdpSource::bind(&UdpConfig {
            bind: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0),
            interface: Some("lo0".into()),
        })
        .unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        let receive = |payload: &[u8], source: &mut UdpSource| {
            sender.send_to(payload, source.local_addr()).unwrap();
            source.receive().unwrap().map(|arrival| arrival.payload)
        };
        assert_eq!(receive(b"lo0", &mut source), Some(b"lo0".to_vec()));

        // The adapter is gone, and what arrives comes through another one.
        let lo0 = interface_index("lo0").unwrap();
        source.interface_names.insert(lo0, "en9".into());
        assert_eq!(receive(b"another", &mut source), None);
        // It is back under an index that is not known yet.
        source.interface_names.clear();
        assert_eq!(receive(b"back", &mut source), Some(b"back".to_vec()));
    }
}
