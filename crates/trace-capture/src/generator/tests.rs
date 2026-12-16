//! Limits and ends with a clock and an outlet of their own, and delivery over real sockets
//! on 127.0.0.1 with the gate of the app. The rules of the path are tested in
//! `tests/generator_path.rs`.

use std::net::UdpSocket;
use std::time::Instant;

use trace_core::freed::decode_d1;
use trace_core::signal::{Axis, Pattern};

use super::*;

const WAIT: Duration = Duration::from_secs(5);
/// Long enough for anything that is still on its way over loopback.
const QUIET: Duration = Duration::from_millis(300);

/// A Mac without a network: it notes what would be sent, and its clock moves only when
/// somebody waits for it.
#[derive(Clone, Default)]
struct FakeGate(Arc<Mutex<World>>);

#[derive(Default)]
struct World {
    now: Duration,
    sent: Vec<(Duration, Vec<u8>)>,
    trouble: Option<RelayError>,
    moved: bool,
    /// The clock jumps by this much while the packet with this number is sent.
    delay: Option<(usize, Duration)>,
    /// The packet with this number fails.
    failure: Option<(usize, i32)>,
    panic: bool,
    /// Waits for the real clock, so that a test can act while the generator runs.
    real_time: bool,
    /// Sockets that are open now.
    open: u32,
}

impl FakeGate {
    fn world(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap()
    }

    fn sent(&self) -> usize {
        self.world().sent.len()
    }
}

impl GeneratorGate for FakeGate {
    fn now(&self) -> Duration {
        self.world().now
    }

    fn wait(&self, time: Duration) {
        assert!(time <= POLL_INTERVAL, "a stop is noticed soon");
        if self.world().real_time {
            thread::sleep(time);
        }
        self.world().now += time;
    }

    fn check(&self, request: &GeneratorRequest) -> Result<GeneratorPath, RelayError> {
        let world = self.world();
        if let Some(error) = &world.trouble {
            return Err(error.clone());
        }
        Ok(GeneratorPath {
            interface: if world.moved { "en9" } else { "en8" }.into(),
            source: request.source.parse().unwrap(),
            destination: format!("{}:{}", request.destination, request.destination_port)
                .parse()
                .unwrap(),
        })
    }

    fn open(&self, path: &GeneratorPath) -> io::Result<Box<dyn Outlet>> {
        self.world().open += 1;
        Ok(Box::new(Note(self.clone(), path.source)))
    }
}

struct Note(FakeGate, Ipv4Addr);

impl Outlet for Note {
    fn local(&self) -> SocketAddrV4 {
        SocketAddrV4::new(self.1, 50_123)
    }

    fn send(&mut self, payload: &[u8]) -> io::Result<()> {
        let mut world = self.0.world();
        if world.panic {
            drop(world);
            panic!("a fault of the test");
        }
        let number = world.sent.len();
        if let Some((at, code)) = world.failure
            && at == number
        {
            return Err(io::Error::from_raw_os_error(code));
        }
        let now = world.now;
        world.sent.push((now, payload.to_vec()));
        if let Some((at, time)) = world.delay
            && at == number
        {
            world.now += time;
        }
        Ok(())
    }
}

impl Drop for Note {
    fn drop(&mut self) {
        self.0.world().open -= 1;
    }
}

fn request(rate: f64, seconds: i64) -> GeneratorRequest {
    GeneratorRequest {
        source: "192.0.2.10".into(),
        destination: "192.0.2.20".into(),
        destination_port: 20_000,
        signal: SignalRequest {
            camera_id: 7,
            pan_deg: -10.0,
            tilt_deg: 0.0,
            roll_deg: 0.0,
            x_mm: 0.0,
            y_mm: 0.0,
            z_mm: 0.0,
            zoom_raw: 0,
            focus_raw: 0,
            pattern: Pattern::Axis {
                axis: Axis::Pan,
                travel: 20.0,
                period_seconds: 4.0,
            },
            rate,
            seconds,
        },
    }
}

fn start(gate: impl GeneratorGate, request: GeneratorRequest) -> Generator {
    let mut desk = GeneratorDesk::new(gate);
    let plan = desk.plan(1, request).unwrap();
    Generator::start(desk.prepare(&plan.token).unwrap()).unwrap()
}

/// The status once the generator has ended on its own.
fn ended(generator: &mut Generator) -> GeneratorStatus {
    let deadline = Instant::now() + WAIT;
    while generator.is_running() {
        assert!(Instant::now() < deadline, "{:?}", generator.status());
        thread::sleep(Duration::from_millis(1));
    }
    let status = generator.status();
    assert!(status.ended_unix_micros.unwrap() >= status.started_unix_micros);
    // A later stop changes nothing.
    assert_eq!(generator.stop(StopReason::Requested), status);
    status
}

fn stopped(reason: StopReason) -> GeneratorState {
    GeneratorState::Stopped { reason }
}

#[test]
fn nothing_is_sent_without_a_confirmation_that_is_valid_once() {
    let gate = FakeGate::default();
    let mut desk = GeneratorDesk::new(gate.clone());
    let refused = |desk: &mut GeneratorDesk, token: &str| desk.prepare(token).err().unwrap();
    let required = GeneratorError::Path(RelayError::PlanRequired);
    assert_eq!(refused(&mut desk, ""), required);

    let first = desk.plan(1, request(50.0, 60)).unwrap();
    assert_eq!(first.expires_in_seconds, 60);
    let second = desk.plan(1, request(50.0, 60)).unwrap();
    assert_eq!(refused(&mut desk, &first.token), required, "replaced");
    assert_eq!(refused(&mut desk, "guess"), required);
    // A wrong token does not use up the right one.
    let prepared = desk.prepare(&second.token).unwrap();
    assert_eq!(prepared.page(), 1);
    assert_eq!(refused(&mut desk, &second.token), required, "used");
    drop(prepared);

    // A refused request leaves no older plan behind.
    let older = desk.plan(1, request(50.0, 60)).unwrap();
    let invalid = desk.plan(1, request(121.0, 60)).unwrap_err();
    assert_eq!(invalid, GeneratorError::Signal(SignalError::InvalidRate));
    assert_eq!(refused(&mut desk, &older.token), required);

    let late = desk.plan(1, request(50.0, 60)).unwrap();
    gate.world().now += PLAN_LIFETIME;
    assert_eq!(
        refused(&mut desk, &late.token),
        RelayError::PlanExpired.into()
    );

    let moved = desk.plan(1, request(50.0, 60)).unwrap();
    gate.world().moved = true;
    assert_eq!(
        refused(&mut desk, &moved.token),
        RelayError::PathChanged.into()
    );
    let lost = desk.plan(1, request(50.0, 60)).unwrap();
    gate.world().trouble = Some(RelayError::NotDirect);
    assert_eq!(
        refused(&mut desk, &lost.token),
        RelayError::NotDirect.into()
    );

    assert_eq!((gate.sent(), gate.world().open), (0, 0));
}

#[test]
fn every_packet_goes_out_at_its_turn_and_the_time_limit_ends_it() {
    for (rate, seconds, packets) in [
        (50.0, 600, 30_000),
        (59.94, 600, 35_964),
        (60.0, 600, 36_000),
        (120.0, 600, 72_000),
        (1.0, 3, 3),
    ] {
        let gate = FakeGate::default();
        let request = request(rate, seconds);
        let signal = TestSignal::try_from(&request.signal).unwrap();
        let status = ended(&mut start(gate.clone(), request));
        assert_eq!(status.state, stopped(StopReason::Completed));
        assert_eq!(
            (status.sent, status.send_errors, status.skipped),
            (packets, 0, 0),
            "{rate}"
        );
        let world = gate.world();
        assert_eq!(world.sent.len() as u64, packets);
        for (number, (at, payload)) in world.sent.iter().enumerate() {
            assert_eq!(*at, signal.due(number as u64));
            assert_eq!(payload[..], signal.packet(number as u64));
        }
        assert!(world.sent.last().unwrap().0 < Duration::from_secs(seconds as u64));
        assert_eq!(world.open, 0);
    }
}

#[test]
fn a_slow_mac_skips_packets_instead_of_sending_a_burst() {
    let gate = FakeGate::default();
    // Packet 10 is due at 200 ms and takes 110 ms, so those due at 220 to 280 ms are over.
    // The one of 300 ms still has its turn.
    gate.world().delay = Some((10, Duration::from_millis(110)));
    let status = ended(&mut start(gate.clone(), request(50.0, 2)));
    assert_eq!(status.state, stopped(StopReason::Completed));
    assert_eq!((status.sent, status.skipped), (96, 4));
    let world = gate.world();
    let times: Vec<_> = world.sent.iter().map(|(at, _)| at.as_millis()).collect();
    assert_eq!(times[9..14], [180, 200, 310, 320, 340]);
    // The pattern goes on with the time, not with the count.
    let signal = TestSignal::try_from(&request(50.0, 2).signal).unwrap();
    assert_eq!(world.sent[11].1, signal.packet(15));
}

#[test]
fn a_mac_that_slept_does_not_go_on_by_itself() {
    for (time, reason) in [
        (Duration::from_millis(2020), StopReason::Interrupted),
        (Duration::from_secs(3600), StopReason::Interrupted),
        (Duration::from_millis(2019), StopReason::Completed),
    ] {
        let gate = FakeGate::default();
        gate.world().delay = Some((10, time));
        let status = ended(&mut start(gate.clone(), request(50.0, 30)));
        assert_eq!(status.state, stopped(reason.clone()), "{time:?}");
        if reason == StopReason::Interrupted {
            assert_eq!((status.sent, gate.sent()), (11, 11));
        }
    }
}

#[test]
fn the_first_refusal_of_macos_ends_it() {
    let gate = FakeGate::default();
    gate.world().failure = Some((3, 65));
    let status = ended(&mut start(gate.clone(), request(50.0, 60)));
    let os_error = Some(65);
    assert_eq!(status.state, stopped(StopReason::SendFailed { os_error }));
    assert_eq!((status.sent, status.send_errors), (3, 1));
    assert_eq!((gate.sent(), gate.world().open), (3, 0));
}

#[test]
fn a_lost_path_ends_it_and_its_return_does_not_start_it() {
    let lost = RelayError::AddressNotLocal {
        address: Ipv4Addr::new(192, 0, 2, 10),
    };
    let changed = RelayError::PathChanged;
    for error in [lost, changed] {
        let gate = FakeGate::default();
        gate.world().real_time = true;
        let mut generator = start(gate.clone(), request(60.0, 600));
        while gate.sent() < 3 {
            thread::yield_now();
        }
        match &error {
            RelayError::PathChanged => gate.world().moved = true,
            lost => gate.world().trouble = Some(lost.clone()),
        }
        let status = ended(&mut generator);
        assert_eq!(status.state, stopped(StopReason::PathLost { error }));
        let sent = gate.sent();
        assert_eq!(status.sent, sent as u64);
        (gate.world().moved, gate.world().trouble) = (false, None);
        thread::sleep(QUIET);
        assert_eq!((gate.sent(), gate.world().open), (sent, 0));
        assert!(!generator.is_running());
    }
}

#[test]
fn a_state_that_cannot_be_read_ends_it_after_a_second() {
    let gate = FakeGate::default();
    gate.world().real_time = true;
    let mut generator = start(gate.clone(), request(60.0, 600));
    let error = RelayError::RouteUnavailable { os_error: Some(13) };
    let begun = Instant::now();
    gate.world().trouble = Some(error.clone());
    thread::sleep(WATCH_INTERVAL * 5 / 2);
    assert!(generator.is_running(), "one failed read proves nothing");
    let status = ended(&mut generator);
    assert_eq!(status.state, stopped(StopReason::PathLost { error }));
    assert!(begun.elapsed() >= WATCH_INTERVAL * 3);
}

#[test]
fn nothing_is_sent_after_a_stop_and_the_first_reason_stays() {
    for reason in [
        StopReason::Requested,
        StopReason::PageClosed,
        StopReason::AdapterChange,
    ] {
        let gate = FakeGate::default();
        gate.world().real_time = true;
        let mut generator = start(gate.clone(), request(120.0, 600));
        assert!(generator.uses_interface("en8") && !generator.uses_interface("en9"));
        assert!(generator.uses_address([192, 0, 2, 10].into()));
        assert!(!generator.uses_address([192, 0, 2, 20].into()));
        while gate.sent() < 3 {
            thread::yield_now();
        }
        let status = generator.stop(reason.clone());
        let sent = gate.sent();
        assert_eq!(status.state, stopped(reason));
        assert_eq!((status.sent, gate.world().open), (sent as u64, 0));
        assert_eq!(generator.stop(StopReason::Completed), status);
        assert!(!generator.uses_interface("en8"));
        thread::sleep(Duration::from_millis(50));
        assert_eq!(gate.sent(), sent);
    }

    let gate = FakeGate::default();
    gate.world().real_time = true;
    drop(start(gate.clone(), request(120.0, 600)));
    let sent = gate.sent();
    thread::sleep(Duration::from_millis(50));
    assert_eq!((gate.sent(), gate.world().open), (sent, 0));
}

#[test]
fn a_fault_in_the_sending_thread_is_reported() {
    let gate = FakeGate::default();
    gate.world().panic = true;
    let mut generator = start(gate.clone(), request(50.0, 60));
    let deadline = Instant::now() + WAIT;
    while generator.is_running() {
        assert!(Instant::now() < deadline);
        thread::yield_now();
    }
    let status = generator.stop(StopReason::Requested);
    assert_eq!(status.state, stopped(StopReason::WorkerFailed));
    assert_eq!((status.sent, gate.world().open), (0, 0));
}

/// With the gate, the socket and the clock of the app.
#[test]
fn a_real_receiver_gets_exactly_the_planned_packets() {
    let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
    receiver.set_read_timeout(Some(WAIT)).unwrap();
    let mut request = request(120.0, 1);
    (request.source, request.destination) = ("127.0.0.1".into(), "127.0.0.1".into());
    request.destination_port = receiver.local_addr().unwrap().port().into();
    let signal = TestSignal::try_from(&request.signal).unwrap();

    let mut desk = GeneratorDesk::new(MacGate::default());
    let plan = desk.plan(1, request.clone()).unwrap();
    assert_eq!(plan.path.interface, "lo0");
    receiver.set_read_timeout(Some(QUIET)).unwrap();
    let prepared = desk.prepare(&plan.token).unwrap();
    assert!(receiver.recv_from(&mut [0; 64]).is_err(), "not started");
    receiver.set_read_timeout(Some(WAIT)).unwrap();

    let begun = Instant::now();
    let mut generator = Generator::start(prepared).unwrap();
    let mut got = Vec::new();
    while generator.is_running() || got.len() < generator.status().sent as usize {
        let mut buffer = [0; 64];
        let (length, from) = receiver.recv_from(&mut buffer).unwrap();
        assert_eq!(from.ip(), Ipv4Addr::LOCALHOST);
        assert_eq!(from.port(), generator.status().source_port);
        got.push(buffer[..length].to_vec());
        if got.len() == signal.packets() as usize {
            break;
        }
    }
    let status = ended(&mut generator);
    assert_eq!(status.state, stopped(StopReason::Completed));
    assert!(begun.elapsed() >= signal.due(signal.packets() - 1));
    assert_eq!(status.sent + status.skipped, 120);
    assert_eq!(got.len() as u64, status.sent);
    let planned: Vec<_> = (0..120).map(|number| signal.packet(number)).collect();
    // In order, so a skipped packet is only left out.
    let mut rest = planned.iter();
    for payload in &got {
        assert!(rest.any(|packet| packet[..] == payload[..]));
        assert_eq!(decode_d1(payload).unwrap().camera_id, 7);
    }
    receiver.set_read_timeout(Some(QUIET)).unwrap();
    assert!(receiver.recv_from(&mut [0; 64]).is_err(), "nothing follows");
    UdpSocket::bind(("127.0.0.1", status.source_port)).expect("the sending port is free");
}

#[test]
fn what_is_held_lasts_from_the_first_packet_until_the_signal_has_ended() {
    struct Held(FakeGate, Arc<Mutex<Vec<(&'static str, usize)>>>);
    impl Drop for Held {
        fn drop(&mut self) {
            self.1.lock().unwrap().push(("end", self.0.sent()));
        }
    }

    for failure in [None, Some((3, libc::ENETDOWN))] {
        let gate = FakeGate::default();
        gate.world().failure = failure;
        let notes = Arc::new(Mutex::new(Vec::new()));
        let mut desk = GeneratorDesk::new(gate.clone());
        let plan = desk.plan(1, request(10.0, 1)).unwrap();
        let prepared = desk.prepare(&plan.token).unwrap().holding({
            let held = Held(gate.clone(), Arc::clone(&notes));
            move || {
                held.1.lock().unwrap().push(("begin", held.0.sent()));
                Box::new(held)
            }
        });
        assert!(notes.lock().unwrap().is_empty(), "not started");
        let status = ended(&mut Generator::start(prepared).unwrap());
        let sent = if failure.is_some() { 3 } else { 10 };
        assert_eq!(status.sent, sent);
        assert_eq!(
            *notes.lock().unwrap(),
            [("begin", 0), ("end", sent as usize)]
        );
    }
}
