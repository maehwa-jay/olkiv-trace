//! Sender, app and receiver over real sockets. Every datagram stays on 127.0.0.1.
//!
//! The rules of the app refuse that address in every role, so these tests bring a gate of
//! their own. It opens the same socket as the app. The rules are tested in
//! `tests/relay_path.rs`.

use std::net::UdpSocket;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use trace_net::inventory::InventoryError;

use super::gate::UdpOutlet;
use super::*;
use crate::record::{Disk, SIZE_LIMITS};
use crate::session::{Arrival, DEFAULT_QUEUE_CAPACITY, Packet, Session, SessionState, Source};
use crate::udp::{UdpConfig, UdpSource};
use crate::{BindFailure, CaptureError};

const WAIT: Duration = Duration::from_secs(5);
/// Long enough for anything that is still on its way over loopback.
const QUIET: Duration = Duration::from_millis(300);
const LOCALHOST: Ipv4Addr = Ipv4Addr::LOCALHOST;

/// Allows 127.0.0.1, unlike the app.
#[derive(Clone, Default)]
struct LoopbackGate(Arc<Mutex<World>>);

#[derive(Default)]
struct World {
    now: Duration,
    trouble: Option<RelayError>,
    interface: Option<&'static str>,
    checks: u32,
}

impl LoopbackGate {
    fn world(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap()
    }
}

impl RelayGate for LoopbackGate {
    fn now(&self) -> Duration {
        self.world().now
    }

    fn check(&self, listen: SocketAddrV4, request: &RelayRequest) -> Result<RelayPath, RelayError> {
        let mut world = self.world();
        world.checks += 1;
        if let Some(error) = &world.trouble {
            return Err(error.clone());
        }
        let destination: Ipv4Addr = request.destination.parse().unwrap();
        assert!(destination.is_loopback(), "no test sends anywhere else");
        Ok(RelayPath {
            listen,
            receive_interface: "lo0".into(),
            sender: request.sender.parse().unwrap(),
            interface: world.interface.unwrap_or("lo0").into(),
            source: request.source.parse().unwrap(),
            destination: SocketAddrV4::new(destination, request.destination_port as u16),
        })
    }

    fn open(&self, path: &RelayPath) -> io::Result<Box<dyn Outlet>> {
        let outlet = UdpOutlet::open(&path.interface, path.source, path.destination)?;
        Ok(Box::new(outlet))
    }
}

fn socket() -> (UdpSocket, SocketAddrV4) {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    let address = v4(socket.local_addr().unwrap());
    (socket, address)
}

fn v4(address: std::net::SocketAddr) -> SocketAddrV4 {
    match address {
        std::net::SocketAddr::V4(address) => address,
        std::net::SocketAddr::V6(_) => unreachable!(),
    }
}

/// An independent sender and receiver with the app in the middle.
struct Rig {
    sender: UdpSocket,
    receiver: UdpSocket,
    destination: SocketAddrV4,
    config: UdpConfig,
    session: Session,
    packets: Receiver<Packet>,
    gate: LoopbackGate,
    desk: RelayDesk,
}

impl Rig {
    fn new() -> Self {
        Self::with_queue(DEFAULT_QUEUE_CAPACITY)
    }

    fn with_queue(capacity: NonZeroUsize) -> Self {
        let (sender, _) = socket();
        let (receiver, destination) = socket();
        let mut config = UdpConfig {
            bind: SocketAddrV4::new(LOCALHOST, 0),
            interface: None,
        };
        let source = UdpSource::bind(&config).unwrap();
        config.bind = source.local_addr();
        let (session, packets) = Session::start(source, capacity).unwrap();
        let gate = LoopbackGate::default();
        Self {
            sender,
            receiver,
            destination,
            config,
            session,
            packets,
            desk: RelayDesk::new(gate.clone()),
            gate,
        }
    }

    fn request(&self, sender: Ipv4Addr) -> RelayRequest {
        RelayRequest {
            sender: sender.to_string(),
            source: LOCALHOST.to_string(),
            destination: LOCALHOST.to_string(),
            destination_port: self.destination.port().into(),
        }
    }

    fn plan(&mut self, sender: Ipv4Addr) -> RelayPlan {
        let request = self.request(sender);
        let id = self.session.stats().session_id;
        self.desk.plan(id, &self.config, request).unwrap()
    }

    fn begin(&mut self, sender: Ipv4Addr) -> Result<RelayStatus, RelayError> {
        let plan = self.plan(sender);
        let prepared = self.desk.prepare(&plan.token)?;
        self.session.relay().begin(prepared)
    }

    fn send(&self, payload: &[u8]) {
        self.sender.send_to(payload, self.config.bind).unwrap();
    }

    fn status(&self) -> RelayStatus {
        self.session.relay().status().unwrap()
    }

    fn received(&self) -> (Vec<u8>, SocketAddrV4) {
        let mut buffer = vec![0; 65_535];
        let (length, from) = self.receiver.recv_from(&mut buffer).expect("a datagram");
        buffer.truncate(length);
        (buffer, v4(from))
    }

    fn expect_silence(&self) {
        self.receiver.set_read_timeout(Some(QUIET)).unwrap();
        let got = self.receiver.recv_from(&mut [0; 64]);
        assert!(got.is_err(), "the destination received something");
        self.receiver.set_read_timeout(Some(WAIT)).unwrap();
    }

    fn wait(&self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + WAIT;
        while !done(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(1));
        }
    }
}

fn stopped(reason: StopReason) -> RelayState {
    RelayState::Stopped { reason }
}

/// D1, camera 1, 26 zero bytes, and a checksum that is right only for the second one.
fn d1(checksum: u8) -> Vec<u8> {
    let mut payload = vec![0; 29];
    payload[..2].copy_from_slice(&[0xD1, 0x01]);
    payload[28] = checksum;
    payload
}

#[test]
fn datagrams_reach_the_destination_once_and_unchanged() {
    let mut rig = Rig::new();
    let begun = rig.begin(LOCALHOST).unwrap();
    assert_eq!(begun.state, RelayState::Running);
    assert!(begun.source_port != 0 && begun.source_port != rig.config.bind.port());

    // Damaged D1, other data, nothing at all, and more than macOS sends by default.
    let large: Vec<u8> = (0..20_000_u32).map(|number| number as u8).collect();
    socket2::SockRef::from(&rig.sender)
        .set_send_buffer_size(100_000)
        .unwrap();
    let mut payloads = vec![d1(0x6E), d1(0x00), b"not free-d".to_vec(), vec![], large];
    payloads.extend((0..200_u16).map(|number| number.to_be_bytes().to_vec()));
    for payload in &payloads {
        rig.send(payload);
        let (got, from) = rig.received();
        assert_eq!(&got, payload);
        assert_eq!(from, SocketAddrV4::new(LOCALHOST, begun.source_port));
    }
    rig.expect_silence();

    let bytes: usize = payloads.iter().map(Vec::len).sum();
    let expected = RelayStatus {
        sent: payloads.len() as u64,
        sent_bytes: bytes as u64,
        ..begun
    };
    assert_eq!(rig.status(), expected);
    // The same socket feeds the monitor.
    let seen: Vec<_> = rig
        .packets
        .try_iter()
        .map(|packet| packet.payload)
        .collect();
    assert_eq!(seen, payloads);
}

#[test]
fn only_the_allowed_sender_is_handed_on() {
    let mut rig = Rig::new();
    rig.begin(Ipv4Addr::new(192, 168, 1, 3)).unwrap();
    for _ in 0..3 {
        rig.send(b"from somebody else");
    }
    rig.wait("the filter", |rig| rig.status().filtered == 3);
    rig.expect_silence();
    assert_eq!(rig.status().sent, 0);
    assert_eq!(rig.session.stats().received_packets, 3, "still observed");
}

#[test]
fn nothing_is_sent_before_the_confirmed_start() {
    let mut rig = Rig::new();
    rig.send(b"receive only");
    let plan = rig.plan(LOCALHOST);
    rig.send(b"planned");
    let prepared = rig.desk.prepare(&plan.token).unwrap();
    rig.send(b"prepared");
    rig.wait("the capture", |rig| {
        rig.session.stats().received_packets == 3
    });
    rig.expect_silence();
    assert_eq!(rig.session.relay().status(), None);

    rig.session.relay().begin(prepared).unwrap();
    rig.expect_silence();
    rig.send(b"started");
    assert_eq!(rig.received().0, b"started");
}

#[test]
fn nothing_is_sent_after_the_stop_and_the_ports_are_free() {
    let mut rig = Rig::new();
    let begun = rig.begin(LOCALHOST).unwrap();
    rig.send(b"one");
    rig.received();
    let ended = rig.session.relay().stop(StopReason::Requested).unwrap();
    assert_eq!(ended.state, stopped(StopReason::Requested));
    assert_eq!(ended.sent, 1);
    UdpSocket::bind((LOCALHOST, begun.source_port)).expect("the sending port is free");

    rig.send(b"two");
    rig.wait("the capture", |rig| {
        rig.session.stats().received_packets == 2
    });
    rig.expect_silence();
    assert_eq!(rig.status(), ended, "the counters rest");
    assert_eq!(rig.session.stats().state, SessionState::Running);

    // Again in the same capture, with counters from zero.
    assert_eq!(rig.begin(LOCALHOST).unwrap().sent, 0);
    rig.send(b"three");
    assert_eq!(rig.received().0, b"three");
    rig.session.stop();
    assert_eq!(rig.status().state, stopped(StopReason::CaptureEnded));
    rig.send(b"four");
    rig.expect_silence();
    UdpSource::bind(&rig.config).expect("the receiving port is free");
}

#[test]
fn a_port_in_use_is_neither_shared_nor_taken() {
    let mut rig = Rig::new();
    let (other, address) = socket();
    let config = UdpConfig {
        bind: address,
        interface: None,
    };
    let in_use = |config: &UdpConfig| {
        let error = UdpSource::bind(config).err();
        matches!(
            error,
            Some(CaptureError::BindFailed {
                reason: BindFailure::AddressInUse,
                ..
            })
        )
    };
    assert!(in_use(&config));
    let owners = trace_net::ports::udp_owners(address.port());
    assert_eq!(owners[0].pid, std::process::id());
    rig.sender.send_to(b"mine", address).unwrap();
    assert_eq!(other.recv(&mut [0; 8]).unwrap(), 4, "its owner still works");

    // The relay has no second socket on the port either.
    rig.begin(LOCALHOST).unwrap();
    assert!(in_use(&rig.config));
    rig.send(b"once");
    assert_eq!(rig.received().0, b"once");
    rig.expect_silence();
}

#[test]
fn a_datagram_of_the_relay_does_not_go_round() {
    let mut rig = Rig::new();
    // The rules of the app never allow this destination.
    rig.destination = rig.config.bind;
    rig.begin(LOCALHOST).unwrap();
    rig.send(b"echo");
    rig.wait("the echo", |rig| rig.status().filtered == 1);
    thread::sleep(QUIET);
    let status = rig.status();
    assert_eq!((status.sent, status.filtered), (1, 1));
    assert_eq!(rig.session.stats().received_packets, 2);
}

/// A disk that accepts the header and then hangs until the test is over.
struct StuckDisk {
    header: bool,
    release: Arc<AtomicBool>,
    stuck: Arc<AtomicBool>,
}

impl io::Write for StuckDisk {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if !std::mem::replace(&mut self.header, false) {
            self.stuck.store(true, Ordering::Relaxed);
            while !self.release.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(1));
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Disk for StuckDisk {
    fn cut_to(&mut self, _: u64) -> io::Result<()> {
        Ok(())
    }

    fn sync(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_stalled_ui_and_a_stalled_disk_delay_no_send() {
    // Nobody reads the packets, as with a UI that hangs.
    let mut rig = Rig::with_queue(NonZeroUsize::MIN);
    let release = Arc::new(AtomicBool::new(false));
    let stuck = Arc::new(AtomicBool::new(false));
    let disk = StuckDisk {
        header: true,
        release: Arc::clone(&release),
        stuck: Arc::clone(&stuck),
    };
    let tap = rig.session.tap();
    tap.start_on(disk, *SIZE_LIMITS.end()).unwrap();
    rig.begin(LOCALHOST).unwrap();
    rig.send(b"for the disk");
    rig.received();
    rig.wait("the disk to hang", |_| stuck.load(Ordering::Relaxed));

    let mut slowest = Duration::ZERO;
    for number in 0..300_u16 {
        let sent = Instant::now();
        rig.send(&number.to_be_bytes());
        assert_eq!(rig.received().0, number.to_be_bytes());
        slowest = slowest.max(sent.elapsed());
    }
    let still_stuck = !release.swap(true, Ordering::Relaxed);
    assert!(still_stuck);
    assert!(slowest < Duration::from_millis(250), "{slowest:?}");
    let stats = rig.session.stats();
    assert_eq!(stats.received_packets, 301);
    assert_eq!(stats.queue_drops, 300, "the UI really was behind");
    assert_eq!((rig.status().sent, rig.status().queue_drops), (301, 0));
}

/// Waits for the test before each send, then fails with the given error or succeeds.
struct SlowOutlet(Receiver<Option<i32>>);

impl Outlet for SlowOutlet {
    fn local(&self) -> SocketAddrV4 {
        SocketAddrV4::new(LOCALHOST, 1)
    }

    fn send(&mut self, _: &[u8]) -> io::Result<()> {
        match self.0.recv() {
            Ok(Some(code)) => Err(io::Error::from_raw_os_error(code)),
            _ => Ok(()),
        }
    }
}

#[test]
fn a_slow_send_is_bounded_and_every_datagram_is_counted() {
    const SENT: u64 = QUEUE_DATAGRAMS as u64 + 50;
    let mut rig = Rig::new();
    let plan = rig.plan(LOCALHOST);
    let mut prepared = rig.desk.prepare(&plan.token).unwrap();
    let (results, outcomes) = channel();
    prepared.outlet = Box::new(SlowOutlet(outcomes));
    let relay = rig.session.relay();
    relay.begin(prepared).unwrap();
    for number in 1..=SENT {
        rig.send(b"12345");
        rig.wait("the capture", |rig| {
            rig.session.stats().received_packets == number
        });
    }
    // One is being sent, the queue is full, and the capture went on.
    let dropped = rig.status().queue_drops;
    assert!((49..=50).contains(&dropped), "{dropped}");

    results.send(Some(libc::EHOSTUNREACH)).unwrap();
    results.send(None).unwrap();
    rig.wait("two sends", |rig| {
        rig.status().sent + rig.status().send_errors == 2
    });
    // An error alone ends nothing: the destination may only be off.
    let status = rig.status();
    assert_eq!(status.state, RelayState::Running);
    assert_eq!(
        (status.sent, status.sent_bytes, status.send_errors),
        (1, 5, 1)
    );
    assert_eq!(status.last_send_error, Some(libc::EHOSTUNREACH));

    let stopping = thread::spawn({
        let relay = relay.clone();
        move || relay.stop(StopReason::Requested).unwrap()
    });
    rig.wait("the stop", |rig| rig.status().state != RelayState::Running);
    drop(results);
    let ended = stopping.join().unwrap();
    assert_eq!(ended.sent, 2, "only the one that was on its way");
    let counted = ended.sent + ended.send_errors + ended.filtered + ended.queue_drops;
    assert_eq!(counted, SENT);
}

#[test]
fn a_held_capture_goes_on_without_the_relay() {
    let mut rig = Rig::new();
    rig.begin(LOCALHOST).unwrap();
    rig.session.pause();
    assert_eq!(rig.status().state, stopped(StopReason::AdapterChange));
    // Also nothing that would begin to send on its own once the capture goes on.
    assert_eq!(rig.begin(LOCALHOST), Err(RelayError::NoCapture));

    let source = UdpSource::bind(&rig.config).unwrap();
    rig.packets = rig.session.resume(source, DEFAULT_QUEUE_CAPACITY).unwrap();
    rig.send(b"after the change");
    rig.packets.recv_timeout(WAIT).unwrap();
    rig.expect_silence();
    assert_eq!(rig.status().state, stopped(StopReason::AdapterChange));
    rig.begin(LOCALHOST).unwrap();
    rig.send(b"started again");
    assert_eq!(rig.received().0, b"started again");
}

#[test]
fn a_failed_or_dropped_capture_ends_its_relay() {
    struct Unplugged(Arc<AtomicBool>);
    impl Source for Unplugged {
        fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
            thread::sleep(Duration::from_millis(1));
            match self.0.load(Ordering::Relaxed) {
                true => Err(CaptureError::SocketFailed { os_error: None }),
                false => Ok(None),
            }
        }

        fn kernel_drops(&self) -> Option<u64> {
            None
        }
    }
    let mut rig = Rig::new();
    let failed = Arc::new(AtomicBool::new(false));
    let source = Unplugged(Arc::clone(&failed));
    rig.session = Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap().0;
    rig.begin(LOCALHOST).unwrap();
    failed.store(true, Ordering::Relaxed);
    let ended = stopped(StopReason::CaptureEnded);
    rig.wait("the failure", |rig| rig.status().state == ended);
    assert_eq!(rig.begin(LOCALHOST), Err(RelayError::NoCapture));

    let mut rig = Rig::new();
    rig.begin(LOCALHOST).unwrap();
    let relay = rig.session.relay();
    drop(rig.session);
    assert_eq!(relay.status().unwrap().state, ended);
}

#[test]
fn a_lost_path_ends_the_relay_for_good() {
    let address = LOCALHOST;
    let losses = [
        RelayError::AddressNotLocal { address },
        RelayError::LinkDown {
            interface: "lo0".into(),
        },
        RelayError::NotDirect,
    ];
    for error in losses {
        let mut rig = Rig::new();
        let begun = rig.begin(LOCALHOST).unwrap();
        rig.gate.world().trouble = Some(error.clone());
        let lost = stopped(StopReason::PathLost { error });
        rig.wait("the watch", |rig| rig.status().state == lost);
        let ended = rig.status();
        rig.send(b"after the loss");
        rig.expect_silence();
        assert_eq!(rig.status(), ended, "the counters rest");
        rig.session.relay().stop(StopReason::Requested);
        assert_eq!(rig.status().state, lost, "the first reason stays");
        UdpSocket::bind((LOCALHOST, begun.source_port)).expect("the socket is released");

        // The address is back, but only the user starts again.
        rig.gate.world().trouble = None;
        rig.send(b"after the return");
        rig.expect_silence();
        assert_eq!(rig.status().state, lost);
        rig.begin(LOCALHOST).unwrap();
    }

    let mut rig = Rig::new();
    rig.begin(LOCALHOST).unwrap();
    rig.gate.world().interface = Some("en9");
    let error = RelayError::PathChanged;
    let changed = stopped(StopReason::PathLost { error });
    rig.wait("the watch", |rig| rig.status().state == changed);
}

#[test]
fn an_unreadable_state_ends_the_relay_only_when_it_lasts() {
    let mut rig = Rig::new();
    rig.begin(LOCALHOST).unwrap();
    let error = RelayError::AdaptersUnavailable {
        reason: InventoryError::NetworkStateUnavailable,
    };
    let checks = |rig: &Rig| rig.gate.world().checks;
    let before = checks(&rig);
    rig.gate.world().trouble = Some(error.clone());
    rig.wait("a failed check", |rig| checks(rig) > before);
    // More failures than the limit, but never in a row.
    for _ in 0..=UNREADABLE_LIMIT {
        for trouble in [None, Some(error.clone())] {
            let before = checks(&rig);
            rig.gate.world().trouble = trouble;
            rig.wait("the next check", |rig| checks(rig) > before);
        }
        assert_eq!(rig.status().state, RelayState::Running);
    }
    rig.gate.world().trouble = None;
    let after = checks(&rig);
    rig.wait("good checks", |rig| checks(rig) > after + 1);
    assert_eq!(rig.status().state, RelayState::Running);

    rig.gate.world().trouble = Some(error.clone());
    let lost = stopped(StopReason::PathLost { error });
    rig.wait("the watch", |rig| rig.status().state == lost);
}

#[test]
fn a_plan_works_once_for_a_minute_and_is_checked_again() {
    let mut rig = Rig::new();
    let prepare = |rig: &mut Rig, plan: &RelayPlan| rig.desk.prepare(&plan.token).map(drop);
    let required = Err(RelayError::PlanRequired);
    let replaced = rig.plan(LOCALHOST);
    let plan = rig.plan(LOCALHOST);
    assert_eq!(prepare(&mut rig, &replaced), required);
    assert_eq!(prepare(&mut rig, &plan), Ok(()));
    assert_eq!(prepare(&mut rig, &plan), required);

    let plan = rig.plan(LOCALHOST);
    rig.gate.world().now = PLAN_LIFETIME;
    assert_eq!(prepare(&mut rig, &plan), Err(RelayError::PlanExpired));
    assert_eq!(prepare(&mut rig, &plan), required);

    let plan = rig.plan(LOCALHOST);
    rig.gate.world().interface = Some("en9");
    assert_eq!(prepare(&mut rig, &plan), Err(RelayError::PathChanged));
    let plan = rig.plan(LOCALHOST);
    rig.gate.world().trouble = Some(RelayError::NotDirect);
    assert_eq!(prepare(&mut rig, &plan), Err(RelayError::NotDirect));
}

#[test]
fn a_second_relay_is_refused_while_one_runs() {
    let mut rig = Rig::new();
    let first = rig.begin(LOCALHOST).unwrap();
    assert_eq!(rig.begin(LOCALHOST), Err(RelayError::AlreadyRunning));
    assert_eq!(rig.status(), first);
}

#[test]
fn a_running_relay_uses_both_its_addresses_and_adapters() {
    let mut rig = Rig::new();
    let plan = rig.plan(LOCALHOST);
    let mut prepared = rig.desk.prepare(&plan.token).unwrap();
    let source = Ipv4Addr::new(2, 0, 0, 53);
    prepared.path.source = source;
    prepared.path.interface = "en8".into();
    let relay = rig.session.relay();
    relay.begin(prepared).unwrap();
    let uses = || {
        (
            [LOCALHOST, source].map(|address| relay.uses_address(address)),
            ["lo0", "en8"].map(|interface| relay.uses_interface(interface)),
        )
    };
    assert_eq!(uses(), ([true; 2], [true; 2]));
    assert!(!relay.uses_address(Ipv4Addr::new(2, 0, 0, 5)) && !relay.uses_interface("en0"));
    relay.stop(StopReason::Requested);
    assert_eq!(uses(), ([false; 2], [false; 2]));
}

#[test]
fn the_gate_of_the_app_refuses_loopback_in_every_role() {
    let field = |text: &str, default: &str, on: bool| if on { text } else { default }.to_owned();
    for port in [1, 20_000] {
        for roles in 1..16_u8 {
            let has = |role: u8| roles & (1 << role) != 0;
            let listen: Ipv4Addr = field("127.0.0.1", "192.0.2.77", has(0)).parse().unwrap();
            let request = RelayRequest {
                sender: field("127.0.0.1", "192.0.2.3", has(1)),
                source: field("127.0.0.1", "192.0.2.53", has(2)),
                destination: field("127.0.0.1", "192.0.2.5", has(3)),
                destination_port: port,
            };
            let result = MacGate::default().check(SocketAddrV4::new(listen, 20_000), &request);
            assert!(result.is_err(), "{request:?}");
        }
    }
    // Where only this Mac could tell, it does.
    let request = RelayRequest {
        sender: "192.0.2.3".into(),
        source: "127.0.0.1".into(),
        destination: "192.0.2.5".into(),
        destination_port: 20_000,
    };
    let listen = SocketAddrV4::new(LOCALHOST, 20_000);
    assert!(matches!(
        MacGate::default().check(listen, &request),
        Err(RelayError::AdapterUnsuitable { interface, .. }) if interface == "lo0"
    ));
}

/// Sends at a steady rate, against the clock of the start so that no delay adds up.
fn send_steadily(sender: &UdpSocket, to: SocketAddrV4, rate: f64, count: u32) {
    let start = Instant::now();
    for number in 0..count {
        let due = start + Duration::from_secs_f64(f64::from(number) / rate);
        thread::sleep(due.saturating_duration_since(Instant::now()));
        sender.send_to(&numbered(number), to).unwrap();
    }
}

/// 29 bytes with a D1 header, different for each number.
fn numbered(number: u32) -> Vec<u8> {
    let mut payload = vec![0; 29];
    payload[0] = 0xD1;
    payload[2..6].copy_from_slice(&number.to_be_bytes());
    let sum = payload
        .iter()
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
    payload[28] = 0x40_u8.wrapping_sub(sum);
    payload
}

/// Every counter of the relay, which must add up to what the session received.
fn counted(status: &RelayStatus) -> u64 {
    status.sent + status.send_errors + status.filtered + status.queue_drops
}

/// Five seconds for each rate, or as long as `TRACE_SOAK_SECONDS` says. The numbers are
/// printed for the evidence.
#[test]
fn steady_input_at_each_frame_rate_is_handed_on_completely() {
    let seconds = std::env::var("TRACE_SOAK_SECONDS")
        .map_or(5, |text| text.parse().expect("a number of seconds"));
    let runs = [50.0, 59.94, 60.0].map(|rate: f64| {
        thread::spawn(move || {
            let mut rig = Rig::new();
            rig.begin(LOCALHOST).unwrap();
            let count = (rate * f64::from(seconds)).round() as u32;
            let receiver = rig.receiver.try_clone().unwrap();
            let arrivals = thread::spawn(move || {
                let mut buffer = [0; 64];
                (0..count)
                    .map(|number| {
                        let length = receiver.recv(&mut buffer).expect("a datagram");
                        assert_eq!(buffer[..length], numbered(number), "in order, unchanged");
                        Instant::now()
                    })
                    .collect::<Vec<_>>()
            });
            // The monitor reads along, as in the app.
            let packets = std::mem::replace(&mut rig.packets, channel().1);
            let monitor = thread::spawn(move || packets.iter().count());

            send_steadily(&rig.sender, rig.config.bind, rate, count);
            let arrivals = arrivals.join().unwrap();
            rig.expect_silence();
            let status = rig.status();
            assert_eq!(status.state, RelayState::Running);
            assert_eq!(
                (status.sent, counted(&status)),
                (count.into(), count.into())
            );
            let stats = rig.session.stop();
            assert_eq!(
                (stats.received_packets, stats.queue_drops),
                (count.into(), 0)
            );
            assert_eq!(monitor.join().unwrap(), count as usize);

            let span = arrivals[arrivals.len() - 1] - arrivals[0];
            let measured = f64::from(count - 1) / span.as_secs_f64();
            assert!((measured - rate).abs() < rate * 0.02, "{rate}: {measured}");
            let gaps = arrivals.windows(2).map(|pair| pair[1] - pair[0]);
            println!(
                "{rate:5} Hz for {seconds} s: sent {count}, relayed {}, received {}, drops {}, \
                 send errors {}, measured {measured:.3} Hz, longest interval {:.1} ms",
                status.sent,
                arrivals.len(),
                status.queue_drops,
                status.send_errors,
                gaps.max().unwrap().as_secs_f64() * 1000.0,
            );
        })
    });
    for run in runs {
        run.join().unwrap();
    }
}

#[test]
fn under_steady_input_faults_end_the_relay_and_only_a_new_start_resumes_it() {
    const RATE: f64 = 60.0;
    const COUNT: u32 = 240;
    let mut rig = Rig::new();
    rig.begin(LOCALHOST).unwrap();
    let (sender, to) = (rig.sender.try_clone().unwrap(), rig.config.bind);
    let sending = thread::spawn(move || send_steadily(&sender, to, RATE, COUNT));
    rig.wait("some sends", |rig| rig.status().sent >= 30);

    let error = RelayError::LinkDown {
        interface: "lo0".into(),
    };
    rig.gate.world().trouble = Some(error.clone());
    let lost = stopped(StopReason::PathLost { error });
    rig.wait("the watch", |rig| rig.status().state == lost);
    let ended = rig.status();
    assert_eq!(
        counted(&ended),
        ended.sent,
        "nothing was lost before the fault"
    );

    // The capture goes on through the fault, and the return of the path sends nothing.
    rig.gate.world().trouble = None;
    let before = rig.session.stats().received_packets;
    rig.wait("more input", |rig| {
        rig.session.stats().received_packets >= before + 30
    });
    assert_eq!(rig.status(), ended);

    rig.begin(LOCALHOST).unwrap();
    sending.join().unwrap();
    rig.wait("the last datagram", |rig| {
        rig.session.stats().received_packets == u64::from(COUNT)
    });
    let status = rig.session.relay().stop(StopReason::Requested).unwrap();
    assert!(status.sent > 0);
    assert_eq!(counted(&status), status.sent + status.queue_drops);
    let stats = rig.session.stats();
    assert_eq!((stats.state, stats.queue_drops), (SessionState::Running, 0));

    // The destination got exactly what both relays say they sent, each once and in order.
    rig.receiver.set_read_timeout(Some(QUIET)).unwrap();
    let mut got = Vec::new();
    let mut buffer = [0; 64];
    while let Ok(length) = rig.receiver.recv(&mut buffer) {
        assert_eq!(length, 29);
        got.push(u32::from_be_bytes(buffer[2..6].try_into().unwrap()));
    }
    assert_eq!(got.len() as u64, ended.sent + status.sent);
    assert!(got.is_sorted_by(|a, b| a < b));
}
