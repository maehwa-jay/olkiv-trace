//! Asks a few TCP ports of one address for a connection. Nothing is sent over one, and
//! each is closed as soon as it is open.

use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::num::NonZeroU32;
use std::os::fd::AsRawFd;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};

use super::{
    MAX_IN_FLIGHT, POLL_INTERVAL, Report, SEND_INTERVAL, ScanState, lock, require_direct,
    socket_failed, unix_micros,
};
use crate::macos;

/// How long a port may take to answer. macOS repeats its request within this time.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

// All ports together stay within the limit for probes in flight.
const _: () = assert!(trace_core::scan::MAX_PORTS <= MAX_IN_FLIGHT);

/// What the check needs from the OS, all of it for one interface.
pub trait Connector: Send + 'static {
    /// A clock that never goes back.
    fn now(&self) -> Duration;
    /// Whether the OS would reach `target` from this interface without a gateway.
    fn is_direct(&mut self, target: Ipv4Addr) -> io::Result<bool>;
    /// Asks for a connection and does not wait for it.
    fn connect(&mut self, target: Ipv4Addr, port: u16) -> io::Result<()>;
    /// Waits at most `wait`, apart from scheduling delay, for connections that opened or
    /// failed, and closes them.
    fn settled(&mut self, wait: Duration) -> io::Result<Vec<(u16, io::Result<()>)>>;
    /// Closes a connection that is still not open.
    fn give_up(&mut self, port: u16);
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TcpRequest {
    /// BSD name.
    pub interface: String,
    /// One IPv4 address.
    pub address: String,
    pub ports: Vec<i64>,
}

/// What the user is asked to approve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TcpOffer {
    /// Starts exactly this check, once.
    pub token: String,
    pub interface: String,
    pub address: Ipv4Addr,
    pub ports: Vec<u16>,
    pub expires_in_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TcpReport {
    pub scan_id: u64,
    pub interface: String,
    pub address: Ipv4Addr,
    #[serde(flatten)]
    pub state: ScanState,
    pub ports: Vec<u16>,
    /// In the order in which they were settled. Once the check has ended, every port has
    /// one.
    pub results: Vec<PortResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortResult {
    pub port: u16,
    #[serde(flatten)]
    pub status: PortStatus,
    /// Wall clock time of the result.
    pub unix_micros: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum PortStatus {
    /// A connection was accepted. Says nothing about a login or a working service.
    Open,
    /// The address answered that it takes no connection on this port.
    Refused,
    /// No answer in time. A firewall or an unused address looks the same.
    TimedOut,
    /// macOS found no way to the address, for example because it did not answer ARP.
    Unreachable {
        os_error: Option<i32>,
    },
    Failed {
        os_error: Option<i32>,
    },
    /// The check ended before this port had a result.
    NotChecked,
}

impl TcpReport {
    pub(super) fn new(scan_id: u64, interface: String, address: Ipv4Addr, ports: Vec<u16>) -> Self {
        Self {
            scan_id,
            interface,
            address,
            state: ScanState::Running,
            ports,
            results: Vec::new(),
        }
    }
}

impl Report for TcpReport {
    fn state(&mut self) -> &mut ScanState {
        &mut self.state
    }
}

fn status(result: io::Result<()>) -> PortStatus {
    let Err(error) = result else {
        return PortStatus::Open;
    };
    let os_error = error.raw_os_error();
    match os_error {
        Some(libc::ECONNREFUSED) => PortStatus::Refused,
        Some(libc::ETIMEDOUT) => PortStatus::TimedOut,
        Some(libc::EHOSTUNREACH | libc::ENETUNREACH | libc::EHOSTDOWN | libc::ENETDOWN) => {
            PortStatus::Unreachable { os_error }
        }
        _ => PortStatus::Failed { os_error },
    }
}

pub(super) fn run(
    address: Ipv4Addr,
    ports: &[u16],
    mut connector: Box<dyn Connector>,
    cancel: &AtomicBool,
    report: &Mutex<TcpReport>,
) -> ScanState {
    let settle = |port, status| {
        lock(report).results.push(PortResult {
            port,
            status,
            unix_micros: unix_micros(),
        });
    };
    let mut queue = ports.iter().copied().peekable();
    let mut waiting: Vec<(u16, Duration)> = Vec::new();
    let mut next_send = connector.now();

    let end = loop {
        if cancel.load(Ordering::Relaxed) {
            break ScanState::Cancelled;
        }
        let now = connector.now();
        if now >= next_send
            && let Some(&port) = queue.peek()
        {
            // Again for each port, because routes can change after the approval.
            if let Err(error) = require_direct(connector.is_direct(address), address) {
                break ScanState::Failed { error };
            }
            queue.next();
            let asked_at = connector.now();
            let asked = connector.connect(address, port);
            next_send = connector.now() + SEND_INTERVAL;
            match asked {
                Ok(()) => waiting.push((port, asked_at)),
                Err(error) => settle(port, status(Err(error))),
            }
            continue;
        }
        if queue.peek().is_none() && waiting.is_empty() {
            break ScanState::Completed;
        }

        let next = queue.peek().map(|_| next_send);
        let timeouts = waiting
            .iter()
            .map(|(_, asked_at)| *asked_at + CONNECT_TIMEOUT);
        let due = timeouts.chain(next).min().unwrap_or(now);
        let settled = match connector.settled(POLL_INTERVAL.min(due.saturating_sub(now))) {
            Ok(settled) => settled,
            Err(error) => {
                break ScanState::Failed {
                    error: socket_failed(error),
                };
            }
        };
        if settled.is_empty() {
            // Only when no answer is waiting, so a stalled app does not miss one that came
            // in time.
            let now = connector.now();
            let late = |(_, asked_at): &mut (u16, Duration)| {
                now.saturating_sub(*asked_at) >= CONNECT_TIMEOUT
            };
            for (port, _) in waiting.extract_if(.., late) {
                connector.give_up(port);
                settle(port, PortStatus::TimedOut);
            }
        }
        for (port, result) in settled {
            waiting.retain(|(waiting, _)| *waiting != port);
            settle(port, status(result));
        }
    };

    for port in waiting.into_iter().map(|(port, _)| port).chain(queue) {
        connector.give_up(port);
        settle(port, PortStatus::NotChecked);
    }
    // Also after a cancel, so that the next approved job cannot exceed the rate.
    while connector.now() < next_send {
        let left = next_send.saturating_sub(connector.now());
        if connector.settled(left).is_err() {
            break;
        }
    }
    end
}

/// Only [`super::Scanner`] can open one, so no port is asked without an approval.
pub struct TcpConnector {
    interface: NonZeroU32,
    started: Instant,
    open: Vec<(u16, Socket)>,
}

impl TcpConnector {
    pub(super) fn open(interface: &str) -> io::Result<Self> {
        let index = macos::interface_index(interface).and_then(NonZeroU32::new);
        Ok(Self {
            interface: index.ok_or(ErrorKind::NotFound)?,
            started: Instant::now(),
            open: Vec::new(),
        })
    }
}

impl Connector for TcpConnector {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn is_direct(&mut self, target: Ipv4Addr) -> io::Result<bool> {
        macos::is_direct(target, self.interface.get())
    }

    fn connect(&mut self, target: Ipv4Addr, port: u16) -> io::Result<()> {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
        socket.bind_device_by_index_v4(Some(self.interface))?;
        // No router forwards a packet with TTL 1, even if a route changes mid-check.
        socket.set_ttl_v4(1)?;
        socket.set_nonblocking(true)?;
        match socket.connect(&SocketAddrV4::new(target, port).into()) {
            Err(error) if error.raw_os_error() != Some(libc::EINPROGRESS) => Err(error),
            _ => {
                self.open.push((port, socket));
                Ok(())
            }
        }
    }

    fn settled(&mut self, wait: Duration) -> io::Result<Vec<(u16, io::Result<()>)>> {
        let mut polled: Vec<_> = self
            .open
            .iter()
            .map(|(_, socket)| libc::pollfd {
                fd: socket.as_raw_fd(),
                events: libc::POLLOUT,
                revents: 0,
            })
            .collect();
        // Rounded up, so that a short wait is not a busy loop.
        let wait = wait.as_micros().div_ceil(1000) as libc::c_int;
        // SAFETY: the pointer and the count describe `polled`, whose sockets are open.
        let ready = unsafe { libc::poll(polled.as_mut_ptr(), polled.len() as libc::nfds_t, wait) };
        if ready < 0 {
            let error = io::Error::last_os_error();
            return match error.kind() {
                ErrorKind::Interrupted => Ok(Vec::new()),
                _ => Err(error),
            };
        }
        let mut polled = polled.iter();
        let ended = self.open.extract_if(.., |_| {
            polled.next().is_some_and(|socket| socket.revents != 0)
        });
        Ok(ended
            .map(|(port, socket)| (port, connected(&socket)))
            .collect())
    }

    fn give_up(&mut self, port: u16) {
        self.open.retain(|(open, _)| *open != port);
    }
}

fn connected(socket: &Socket) -> io::Result<()> {
    match socket.take_error()? {
        Some(error) => Err(error),
        None => socket.peer_addr().map(drop),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_of_macos_has_its_own_meaning() {
        let of = |code| status(Err(io::Error::from_raw_os_error(code)));
        assert_eq!(status(Ok(())), PortStatus::Open);
        assert_eq!(of(libc::ECONNREFUSED), PortStatus::Refused);
        assert_eq!(of(libc::ETIMEDOUT), PortStatus::TimedOut);
        for code in [
            libc::EHOSTUNREACH,
            libc::ENETUNREACH,
            libc::EHOSTDOWN,
            libc::ENETDOWN,
        ] {
            let os_error = Some(code);
            assert_eq!(of(code), PortStatus::Unreachable { os_error });
        }
        for code in [libc::EPERM, libc::ECONNRESET, libc::EMFILE] {
            let os_error = Some(code);
            assert_eq!(of(code), PortStatus::Failed { os_error });
        }
        let unnamed = status(Err(ErrorKind::Other.into()));
        assert_eq!(unnamed, PortStatus::Failed { os_error: None });
    }
}
