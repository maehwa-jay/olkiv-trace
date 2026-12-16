//! The TCP port check against a simulated device with its own clock, and the real
//! connector over 127.0.0.1.

use std::collections::{HashMap, HashSet};
use std::io::{self, ErrorKind, Read};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use trace_core::scan::{PortError, TargetError};
use trace_net::inventory::*;
use trace_net::scan::*;

const TARGET: Ipv4Addr = Ipv4Addr::new(10, 0, 1, 7);
const SECOND: Duration = Duration::from_secs(1);
const MILLISECOND: Duration = Duration::from_millis(1);

/// What a port does with a request: after this time, it opens or fails with an OS error.
type Answer = (Duration, Option<i32>);

#[derive(Default)]
struct World {
    now: Duration,
    asked: Vec<(Duration, Ipv4Addr, u16)>,
    /// Ports without an entry stay silent.
    answers: HashMap<u16, Answer>,
    /// Ports whose request fails at once.
    unsendable: HashMap<u16, i32>,
    open: Vec<(u16, Option<Answer>)>,
    /// Most connections that waited at the same time.
    most_open: usize,
    given_up: HashSet<u16>,
    stall: Duration,
    routed: bool,
    reroute_after: Option<usize>,
    wait_fails: bool,
    panics: bool,
    real_time: bool,
}

#[derive(Clone, Default)]
struct Device(Arc<Mutex<World>>);

impl Device {
    fn world(&self) -> MutexGuard<'_, World> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn offer(
        &self,
        scanner: &mut Scanner,
        address: &str,
        ports: &[i64],
    ) -> Result<TcpOffer, ScanError> {
        scanner.offer_tcp_with(&request(address, ports), &inventory(), |name| {
            assert_eq!(name, "en90");
            Ok(self.clone())
        })
    }

    /// Offers, approves and completes a check.
    fn check(&self, ports: &[i64]) -> TcpReport {
        let mut scanner = Scanner::default();
        let offer = self.offer(&mut scanner, "10.0.1.7", ports).unwrap();
        scanner.start(&offer.token).unwrap();
        finish(&scanner)
    }
}

impl Connector for Device {
    fn now(&self) -> Duration {
        self.world().now
    }

    fn is_direct(&mut self, target: Ipv4Addr) -> io::Result<bool> {
        assert_eq!(target, TARGET);
        let world = self.world();
        let rerouted = world.reroute_after.is_some_and(|n| world.asked.len() >= n);
        Ok(!rerouted && !world.routed)
    }

    fn connect(&mut self, target: Ipv4Addr, port: u16) -> io::Result<()> {
        let mut world = self.world();
        assert!(!world.panics, "simulated defect");
        let now = world.now;
        world.asked.push((now, target, port));
        if let Some(code) = world.unsendable.get(&port) {
            return Err(io::Error::from_raw_os_error(*code));
        }
        let answer = world.answers.get(&port);
        let answer = answer.map(|(after, code)| (now + *after, *code));
        world.open.push((port, answer));
        world.most_open = world.most_open.max(world.open.len());
        let stall = world.stall;
        world.now += stall;
        Ok(())
    }

    fn settled(&mut self, wait: Duration) -> io::Result<Vec<(u16, io::Result<()>)>> {
        if self.world().real_time {
            thread::sleep(wait);
        }
        let mut world = self.world();
        if world.wait_fails {
            return Err(io::Error::from_raw_os_error(9));
        }
        let until = world.now + wait;
        let first = world.open.iter().filter_map(|(_, answer)| *answer);
        let first = first.map(|(at, _)| at).min().filter(|at| *at <= until);
        world.now = first.map_or(until, |at| world.now.max(at));
        let now = world.now;
        let due = |(_, answer): &mut (u16, Option<Answer>)| answer.is_some_and(|(at, _)| at <= now);
        Ok(world
            .open
            .extract_if(.., due)
            .map(|(port, answer)| match answer.unwrap().1 {
                Some(code) => (port, Err(io::Error::from_raw_os_error(code))),
                None => (port, Ok(())),
            })
            .collect())
    }

    fn give_up(&mut self, port: u16) {
        let mut world = self.world();
        world.open.retain(|(open, _)| *open != port);
        world.given_up.insert(port);
    }
}

fn finish(scanner: &Scanner) -> TcpReport {
    let deadline = Instant::now() + SECOND * 10;
    while Instant::now() < deadline {
        let report = scanner.tcp_report().unwrap();
        if report.state != ScanState::Running {
            return report;
        }
        thread::sleep(MILLISECOND);
    }
    panic!("the check did not end");
}

fn request(address: &str, ports: &[i64]) -> TcpRequest {
    TcpRequest {
        interface: "en90".into(),
        address: address.into(),
        ports: ports.to_vec(),
    }
}

fn inventory() -> NicInventory {
    NicInventory {
        adapters: vec![Adapter {
            bsd_name: Some("en90".into()),
            present: true,
            hardware_name: None,
            kind: AdapterKind::Ethernet,
            mac: None,
            hardware_mac: None,
            link: LinkState::Up,
            speed_bps: None,
            ipv4: vec![Ipv4Assignment {
                address: [10, 0, 0, 1].into(),
                prefix: Some(16),
            }],
            gateway: None,
            default_route: false,
            fingerprint: None,
            services: Vec::new(),
        }],
    }
}

fn status(report: &TcpReport, port: u16) -> PortStatus {
    let mut found = report.results.iter().filter(|result| result.port == port);
    let status = found.next().unwrap().status;
    assert!(found.next().is_none(), "one result for port {port}");
    status
}

#[test]
fn the_five_results_are_told_apart() {
    let device = Device::default();
    device.world().answers.extend([
        (1, (MILLISECOND * 3, None)),
        (2, (MILLISECOND * 3, Some(libc::ECONNREFUSED))),
        (4, (MILLISECOND * 3, Some(libc::EHOSTUNREACH))),
        (5, (MILLISECOND * 3, Some(libc::ECONNRESET))),
        // macOS itself may give up as well.
        (6, (MILLISECOND * 3, Some(libc::ETIMEDOUT))),
    ]);
    device.world().unsendable.insert(7, libc::EHOSTDOWN);
    let report = device.check(&[1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(report.state, ScanState::Completed);
    assert_eq!(report.results.len(), 7);
    let unreachable = |code| PortStatus::Unreachable {
        os_error: Some(code),
    };
    let failed = PortStatus::Failed {
        os_error: Some(libc::ECONNRESET),
    };
    for (port, expected) in [
        (1, PortStatus::Open),
        (2, PortStatus::Refused),
        (3, PortStatus::TimedOut),
        (4, unreachable(libc::EHOSTUNREACH)),
        (5, failed),
        (6, PortStatus::TimedOut),
        (7, unreachable(libc::EHOSTDOWN)),
    ] {
        assert_eq!(status(&report, port), expected, "port {port}");
    }
    let world = device.world();
    assert_eq!(world.given_up, HashSet::from([3]));
    assert!(world.open.is_empty(), "every connection is closed");
}

#[test]
fn eight_silent_ports_are_asked_once_each_at_the_limited_rate() {
    let device = Device::default();
    let report = device.check(&[8, 7, 6, 5, 4, 3, 2, 1]);
    assert_eq!(report.results.len(), 8);
    let timed_out = |result: &PortResult| result.status == PortStatus::TimedOut;
    assert!(report.results.iter().all(timed_out));
    let world = device.world();
    let expected: Vec<_> = (0..8u16)
        .map(|index| (MILLISECOND * 50 * u32::from(index), TARGET, 8 - index))
        .collect();
    assert_eq!(world.asked, expected);
    assert_eq!(world.most_open, MAX_IN_FLIGHT);
    // The screen names this time.
    assert_eq!(CONNECT_TIMEOUT, SECOND * 2);
    assert_eq!(world.now, MILLISECOND * 350 + CONNECT_TIMEOUT);
}

#[test]
fn an_answer_counts_up_to_the_timeout_and_after_a_standstill() {
    let device = Device::default();
    device.world().answers.extend([
        (1, (CONNECT_TIMEOUT - MILLISECOND, None)),
        (2, (CONNECT_TIMEOUT + MILLISECOND * 100, None)),
    ]);
    let report = device.check(&[1, 2]);
    assert_eq!(status(&report, 1), PortStatus::Open);
    assert_eq!(status(&report, 2), PortStatus::TimedOut);

    let device = Device::default();
    device.world().answers.insert(1, (MILLISECOND, None));
    device.world().stall = SECOND * 5;
    assert_eq!(status(&device.check(&[1]), 1), PortStatus::Open);
}

#[test]
fn cancel_ends_the_check_and_every_port_has_a_result() {
    let device = Device::default();
    device.world().real_time = true;
    let mut scanner = Scanner::default();
    let ports = [1, 2, 3, 4, 5, 6, 7, 8];
    let offer = device.offer(&mut scanner, "10.0.1.7", &ports).unwrap();
    scanner.start(&offer.token).unwrap();
    while device.world().asked.len() < 2 {
        thread::sleep(MILLISECOND);
    }
    assert_eq!(scanner.cancel(), None, "this was not a scan");
    let asked = device.world().asked.len();
    assert!((2..8).contains(&asked), "{asked}");
    let report = scanner.tcp_report().unwrap();
    assert_eq!(report.state, ScanState::Cancelled);
    assert_eq!(report.results.len(), 8);
    for port in 1..=8 {
        assert_eq!(status(&report, port), PortStatus::NotChecked);
    }
    assert!(device.world().open.is_empty());
    let last = device.world().asked.last().unwrap().0;
    assert!(device.world().now >= last + MILLISECOND * 50);
    thread::sleep(MILLISECOND * 120);
    assert_eq!(device.world().asked.len(), asked);
}

#[test]
fn nothing_is_asked_without_a_valid_approval() {
    let device = Device::default();
    let mut scanner = Scanner::default();
    let first = device.offer(&mut scanner, "10.0.1.7", &[80, 22]).unwrap();
    assert_eq!((first.address, &first.ports[..]), (TARGET, &[80, 22][..]));
    assert_eq!(first.expires_in_seconds, 60);
    let second = device.offer(&mut scanner, "10.0.1.7", &[80]).unwrap();
    let replaced = scanner.start(&first.token);
    assert_eq!(replaced, Err(ScanError::ApprovalRequired));
    device.world().now += APPROVAL_LIFETIME;
    let expired = scanner.start(&second.token);
    assert_eq!(expired, Err(ScanError::ApprovalExpired));
    let third = device.offer(&mut scanner, "10.0.1.7", &[80]).unwrap();
    device.offer(&mut scanner, "10.0.1.7", &[]).unwrap_err();
    let withdrawn = scanner.start(&third.token);
    assert_eq!(withdrawn, Err(ScanError::ApprovalRequired));
    assert!(device.world().asked.is_empty());
    assert_eq!(scanner.tcp_report(), None);

    device.world().real_time = true;
    let fourth = device.offer(&mut scanner, "10.0.1.7", &[81]).unwrap();
    scanner.start(&fourth.token).unwrap();
    let fifth = device.offer(&mut scanner, "10.0.1.7", &[82]).unwrap();
    let busy = scanner.start(&fifth.token);
    assert_eq!(busy, Err(ScanError::AlreadyRunning));
    scanner.cancel();
    let reused = scanner.start(&fourth.token);
    assert_eq!(reused, Err(ScanError::ApprovalRequired));
    assert!(device.world().asked.iter().all(|(_, _, port)| *port == 81));
}

#[test]
fn only_valid_ports_of_one_address_on_the_link_are_accepted() {
    let device = Device::default();
    let mut scanner = Scanner::default();
    for (ports, reason) in [
        (&[][..], PortError::NoPorts),
        (&[0], PortError::InvalidPort { port: 0 }),
        (&[80, 80], PortError::DuplicatePort { port: 80 }),
        (
            &[1, 2, 3, 4, 5, 6, 7, 8, 9],
            PortError::TooManyPorts { limit: 8 },
        ),
    ] {
        let refused = device.offer(&mut scanner, "10.0.1.7", ports);
        assert_eq!(refused, Err(ScanError::InvalidPorts { reason }));
    }
    for (address, reason) in [
        ("10.1.0.1", TargetError::OffLink),
        ("10.0.1.0/30", TargetError::InvalidRange),
        ("10.0.0.1", TargetError::NothingToProbe),
    ] {
        let refused = device.offer(&mut scanner, address, &[80]);
        assert_eq!(refused, Err(ScanError::InvalidTargets { reason }));
    }
    device.world().routed = true;
    let refused = device.offer(&mut scanner, "10.0.1.7", &[80]);
    assert_eq!(refused, Err(ScanError::NotDirect { address: TARGET }));
    assert!(device.world().asked.is_empty());
}

#[test]
fn a_changed_route_or_a_defect_stops_the_check() {
    let device = Device::default();
    device.world().reroute_after = Some(2);
    let report = device.check(&[1, 2, 3]);
    let error = ScanError::NotDirect { address: TARGET };
    assert_eq!(report.state, ScanState::Failed { error });
    assert_eq!(device.world().asked.len(), 2);
    for port in [1, 2, 3] {
        assert_eq!(status(&report, port), PortStatus::NotChecked);
    }

    let device = Device::default();
    device.world().wait_fails = true;
    let error = ScanError::SocketFailed { os_error: Some(9) };
    assert_eq!(device.check(&[1]).state, ScanState::Failed { error });

    let device = Device::default();
    device.world().panics = true;
    let error = ScanError::WorkerFailed;
    assert_eq!(device.check(&[1]).state, ScanState::Failed { error });
}

#[test]
fn reports_have_a_stable_json_form() {
    let device = Device::default();
    let opens = (MILLISECOND, None);
    let fails = (MILLISECOND, Some(libc::EHOSTUNREACH));
    device.world().answers.extend([(80, opens), (81, fails)]);
    let mut report = device.check(&[80, 81]);
    report.scan_id = 5;
    for result in &mut report.results {
        result.unix_micros = 9;
    }
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        json!({
            "scanId": 5, "interface": "en90", "address": "10.0.1.7", "state": "COMPLETED",
            "ports": [80, 81],
            "results": [
                {"port": 80, "status": "OPEN", "unixMicros": 9},
                {"port": 81, "status": "UNREACHABLE", "osError": 65, "unixMicros": 9},
            ],
        })
    );
}

#[test]
fn a_real_listener_is_open_and_gets_no_byte_and_a_closed_port_refuses() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let open = listener.local_addr().unwrap().port();
    let closed = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let server = thread::spawn(move || {
        let (mut client, from) = listener.accept().unwrap();
        client.set_read_timeout(Some(SECOND * 5)).unwrap();
        let mut received = Vec::new();
        // Ends only when the other side has closed the connection.
        client.read_to_end(&mut received).unwrap();
        listener.set_nonblocking(true).unwrap();
        let second = listener.accept().map(drop).map_err(|error| error.kind());
        (received, from, second)
    });

    let mut scanner = Scanner::default();
    let request = TcpRequest {
        interface: "lo0".into(),
        address: "127.0.0.1".into(),
        ports: vec![open.into(), closed.into()],
    };
    let offer = scanner.offer_tcp(&request).unwrap();
    scanner.start(&offer.token).unwrap();
    let report = finish(&scanner);
    assert_eq!(report.state, ScanState::Completed);
    assert_eq!(status(&report, open), PortStatus::Open);
    assert_eq!(status(&report, closed), PortStatus::Refused);

    let (received, from, second) = server.join().unwrap();
    assert!(received.is_empty(), "{received:?}");
    assert!(from.ip().is_loopback());
    assert_eq!(second, Err(ErrorKind::WouldBlock), "one connection only");
}
