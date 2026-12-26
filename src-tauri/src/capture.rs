//! Running captures and the batches they send to the UI.
//!
//! Each session has a pump thread that empties the capture queue at once and reports ten
//! times a second. A UI that stops acknowledging batches gets no more of them, so nothing
//! piles up, while measuring goes on.
//!
//! An adapter change holds the captures on that adapter: their packets are drained, the
//! port or interface is released and opened again afterwards, and the gap is recorded.
//!
//! A recording belongs to its session and ends with it at the latest. What the session
//! knows beyond the packets is stored next to the file then.
//!
//! A relay belongs to its session as well. Only `start_relay` starts one.
//!
//! The test generator belongs to no session, but it is kept here too: one lock decides that
//! a relay and the generator never run together, and everything that ends the relays of an
//! adapter, or all of them, ends the generator as well.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize, Serializer};
use trace_capture::CaptureError;
use trace_capture::folder::{Folder, RecordingError};
use trace_capture::generator::{
    Generator, GeneratorError, GeneratorStatus, PreparedGenerator,
    StopReason as GeneratorStopReason,
};
use trace_capture::pcap::{PcapConfig, PcapSource};
use trace_capture::record::{Recorded, RecordingStatus, Tap};
use trace_capture::relay::{
    PreparedRelay, Relay, RelayError, RelayState, RelayStatus, StopReason as RelayStopReason,
};
use trace_capture::session::{
    DEFAULT_QUEUE_CAPACITY, ObservedPacket, Packet, Session, SessionState, SessionStats, Source,
    SourceFacts,
};
use trace_capture::udp::{UdpConfig, UdpSource};
use trace_core::AppInfo;
use trace_core::metrics::{MetricsConfig, MetricsSnapshot, StreamTable};

use crate::awake;

pub const MAX_SESSIONS: usize = 16;
pub const MAX_BATCH_PACKETS: usize = 500;
/// Counts UDP payload bytes. One packet always fits.
pub const MAX_BATCH_BYTES: usize = 256 * 1024;
/// Batches on their way to the UI at once.
pub const MAX_UNACKED: u64 = 3;
const BATCH_INTERVAL: Duration = Duration::from_millis(100);
/// How soon a held capture notices that it may go on.
const HOLD_POLL_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptureRequest {
    pub source: SourceRequest,
    /// Packets per second, only for the gap estimate.
    pub expected_rate: Option<f64>,
}

/// Address and port are as typed by the user, before validation.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "provider",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SourceRequest {
    DirectUdp {
        address: String,
        port: i64,
        interface: Option<String>,
    },
    Pcap {
        interface: String,
        filter: Option<String>,
        promiscuous: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum SessionError {
    /// Not an IPv4 address.
    InvalidAddress,
    /// Outside 1 to 65535.
    InvalidPort,
    InvalidExpectedRate,
    TooManySessions,
    /// Never started, or stopped already.
    SessionNotFound {
        session_id: u64,
    },
    #[serde(untagged)]
    Capture(CaptureError),
    #[serde(untagged)]
    Recording(RecordingError),
}

impl From<RecordingError> for SessionError {
    fn from(error: RecordingError) -> Self {
        Self::Recording(error)
    }
}

impl From<CaptureError> for SessionError {
    fn from(error: CaptureError) -> Self {
        Self::Capture(error)
    }
}

/// What happened since the previous batch, and the state of the session now.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureBatch {
    /// From 1, without gaps.
    pub batch: u64,
    /// No batch follows this one. It is sent however the session ended.
    pub last: bool,
    /// Now, on the clock of the packets' `atMs`.
    pub elapsed_ms: f64,
    pub source: SourceFacts,
    pub packets: Vec<ObservedPacket>,
    /// Packets since the start that were measured but left out of every batch, because
    /// the batch was full. They are not drops.
    pub omitted_packets: u64,
    /// Every time span since the start in which the app did not listen.
    pub gaps: Vec<CaptureGap>,
    /// The running or the last recording of this session.
    pub recording: Option<RecordingStatus>,
    /// The running or the last relay of this session.
    pub relay: Option<RelayStatus>,
    pub stats: SessionStats,
    pub metrics: MetricsSnapshot,
}

/// What a session knew when its recording ended. Stored next to the file.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordingInfo<'a> {
    schema_version: u32,
    app: AppInfo,
    source: Option<&'a SourceConfig>,
    recording: &'a RecordingStatus,
    /// `None` when the session ended before it measured anything.
    #[serde(flatten)]
    report: Option<Report>,
}

/// The state of a session since its start, which can be before the recording began.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    elapsed_ms: f64,
    gaps: Vec<CaptureGap>,
    stats: SessionStats,
    metrics: MetricsSnapshot,
    /// The running or the last relay, with its path and counters.
    relay: Option<RelayStatus>,
}

/// A hold for an adapter change, on the clock of the packets' `atMs`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureGap {
    pub from_ms: f64,
    /// `None` until the capture goes on. It stays so when the capture ends instead.
    pub to_ms: Option<f64>,
}

/// Work that an update must not end, see [`Sessions::activity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Activity {
    Capture,
    Relay,
    Signal,
    Change,
}

/// Clones share the same sessions.
#[derive(Default, Clone)]
pub struct Sessions(Arc<Mutex<Table>>);

#[derive(Default)]
struct Table {
    running: BTreeMap<u64, Running>,
    /// The adapter whose settings are being changed.
    held: Option<String>,
    /// The running or the last one since the page was loaded.
    generator: Option<Generator>,
    /// Counts the loads of the page. A plan of an earlier page starts nothing.
    page: u64,
}

impl Table {
    fn generator_runs(&self) -> bool {
        self.generator.as_ref().is_some_and(Generator::is_running)
    }

    fn relay_runs(&self) -> bool {
        let relays = self.running.values().map(|running| &running.relay);
        relays
            .filter_map(Relay::status)
            .any(|relay| relay.state == RelayState::Running)
    }
}

struct Running {
    control: Arc<Control>,
    tap: Tap,
    relay: Relay,
    pump: JoinHandle<SessionStats>,
}

#[derive(Default)]
struct Control {
    /// Always set outside of tests.
    source: Option<SourceConfig>,
    /// Renewed with every batch, at most a tenth of a second old.
    report: Mutex<Option<Report>>,
    stop: AtomicBool,
    acked: AtomicU64,
    hold: Mutex<Hold>,
    held: Condvar,
}

#[derive(Default)]
struct Hold {
    wanted: bool,
    /// The port or interface is released.
    reached: bool,
}

impl Control {
    fn uses(&self, interface: &str) -> bool {
        self.source
            .as_ref()
            .is_some_and(|source| source.uses(interface))
    }

    fn report(&self) -> MutexGuard<'_, Option<Report>> {
        self.report
            .lock()
            .expect("no code panics while holding the lock")
    }

    fn save_info(&self, recorded: &Recorded) {
        let info = RecordingInfo {
            schema_version: 1,
            app: AppInfo::current(),
            source: self.source.as_ref(),
            recording: &recorded.status,
            report: self.report().clone(),
        };
        // The recording is complete without it, and an export says that it is missing.
        if let Err(error) = recorded.save_info(&info) {
            eprintln!("[trace] the session data of a recording was not saved: {error:?}");
        }
    }

    fn hold(&self) -> MutexGuard<'_, Hold> {
        self.hold
            .lock()
            .expect("no code panics while holding the lock")
    }
}

impl Sessions {
    pub fn start(
        &self,
        request: CaptureRequest,
        send: impl Fn(CaptureBatch) + Send + 'static,
    ) -> Result<u64, SessionError> {
        let metrics =
            MetricsConfig::new(request.expected_rate, MetricsConfig::DEFAULT_WINDOW, None)
                .map_err(|_| SessionError::InvalidExpectedRate)?;
        let source = SourceConfig::try_from(request.source)?;

        // Held until the session is listed, so `stop_all` cannot miss it.
        let mut table = self.lock();
        if table.running.len() >= MAX_SESSIONS {
            return Err(SessionError::TooManySessions);
        }
        let (session, packets) = Session::start(source.open()?, DEFAULT_QUEUE_CAPACITY)?;
        let id = session.stats().session_id;
        let (tap, relay) = (session.tap(), session.relay());
        let control = Arc::new(Control {
            source: Some(source.clone()),
            ..Control::default()
        });
        let pump = thread::Builder::new()
            .name("trace-pump".into())
            .spawn({
                let control = Arc::clone(&control);
                let streams = StreamTable::new(metrics);
                move || {
                    let open = || source.open();
                    pump(session, packets, streams, &control, open, send)
                }
            })
            .map_err(|_| CaptureError::WorkerFailed)?;
        let running = Running {
            control,
            tap,
            relay,
            pump,
        };
        table.running.insert(id, running);
        Ok(id)
    }

    /// Records a running session from now on.
    pub fn start_recording(
        &self,
        session_id: u64,
        folder: &Folder,
        name: &str,
        max_bytes: u64,
    ) -> Result<RecordingStatus, SessionError> {
        let tap = match self.lock().running.get(&session_id) {
            Some(running) if !running.pump.is_finished() => running.tap.clone(),
            _ => return Err(SessionError::SessionNotFound { session_id }),
        };
        Ok(tap.start(folder, name, max_bytes)?)
    }

    /// Returns once the file is complete. The capture goes on.
    pub fn stop_recording(&self, session_id: u64) -> Result<RecordingStatus, SessionError> {
        let (tap, control) = match self.lock().running.get(&session_id) {
            Some(running) => (running.tap.clone(), Arc::clone(&running.control)),
            None => return Err(SessionError::SessionNotFound { session_id }),
        };
        match tap.stop() {
            Some(recorded) => {
                control.save_info(&recorded);
                Ok(recorded.status)
            }
            // It may have ended on its own in the meantime.
            None => Ok(tap.status().ok_or(RecordingError::NotRecording)?),
        }
    }

    pub fn ack(&self, session_id: u64, batch: u64) {
        if let Some(running) = self.lock().running.get(&session_id) {
            running.control.acked.fetch_max(batch, Ordering::Relaxed);
        }
    }

    /// Returns after the last batch was sent and the port or interface is released.
    pub fn stop(&self, session_id: u64) -> Result<SessionStats, SessionError> {
        let running = self
            .lock()
            .running
            .remove(&session_id)
            .ok_or(SessionError::SessionNotFound { session_id })?;
        running.control.stop.store(true, Ordering::Relaxed);
        let stats = running.pump.join();
        Ok(stats.map_err(|_| CaptureError::WorkerFailed)?)
    }

    /// What the capture with this ID receives on, for a relay.
    pub fn relay_source(&self, session_id: u64) -> Result<UdpConfig, RelayError> {
        let table = self.lock();
        if table.generator_runs() {
            return Err(RelayError::GeneratorRunning);
        }
        let running = table.running.get(&session_id);
        let running = running.filter(|running| !running.pump.is_finished());
        match running.and_then(|running| running.control.source.as_ref()) {
            Some(SourceConfig::Udp(config)) => Ok(config.clone()),
            Some(SourceConfig::Pcap(_)) => Err(RelayError::PassiveCapture),
            None => Err(RelayError::NoCapture),
        }
    }

    /// Sends from now on. The user has confirmed the path.
    pub fn start_relay(&self, prepared: PreparedRelay) -> Result<RelayStatus, RelayError> {
        let table = self.lock();
        if table.generator_runs() {
            return Err(RelayError::GeneratorRunning);
        }
        let path = prepared.path();
        let busy = |held: &String| [&path.interface, &path.receive_interface].contains(&held);
        if table.held.as_ref().is_some_and(busy) {
            return Err(RelayError::AdapterBusy);
        }
        let running = table.running.get(&prepared.capture());
        running.ok_or(RelayError::NoCapture)?.relay.begin(prepared)
    }

    /// Returns after the last datagram was sent. `None` without a session or a relay.
    pub fn stop_relay(&self, session_id: u64) -> Option<RelayStatus> {
        let running = self.lock().running.get(&session_id)?.relay.clone();
        running.stop(RelayStopReason::Requested)
    }

    /// The load of the page that a plan for the generator belongs to, unless a relay runs.
    pub fn generator_page(&self) -> Result<u64, GeneratorError> {
        let table = self.lock();
        match table.relay_runs() {
            true => Err(GeneratorError::RelayRunning),
            false => Ok(table.page),
        }
    }

    /// Sends from now on. The user has confirmed the destination.
    pub fn start_generator(
        &self,
        prepared: PreparedGenerator,
    ) -> Result<GeneratorStatus, GeneratorError> {
        let mut table = self.lock();
        if prepared.page() != table.page {
            return Err(RelayError::PlanRequired.into());
        }
        if table.generator_runs() {
            return Err(RelayError::AlreadyRunning.into());
        }
        if table.relay_runs() {
            return Err(GeneratorError::RelayRunning);
        }
        if table.held.as_ref() == Some(&prepared.path().interface) {
            return Err(RelayError::AdapterBusy.into());
        }
        let generator = table
            .generator
            .insert(Generator::start(prepared.holding(awake::begin))?);
        Ok(generator.status())
    }

    /// Returns after the last packet was sent. `None` when none has run.
    pub fn stop_generator(&self) -> Option<GeneratorStatus> {
        let mut table = self.lock();
        let generator = table.generator.as_mut()?;
        Some(generator.stop(GeneratorStopReason::Requested))
    }

    pub fn generator_status(&self) -> Option<GeneratorStatus> {
        self.lock().generator.as_ref().map(Generator::status)
    }

    /// Ends every relay and the generator if they use this address of the Mac, before the
    /// address goes. One that starts after this is ended by `hold`.
    pub fn stop_senders_on(&self, address: Ipv4Addr) {
        let mut table = self.lock();
        for Running { relay, .. } in table.running.values() {
            if relay.uses_address(address) {
                relay.stop(RelayStopReason::AdapterChange);
            }
        }
        if let Some(generator) = &mut table.generator
            && generator.uses_address(address)
        {
            generator.stop(GeneratorStopReason::AdapterChange);
        }
    }

    /// Returns once every capture that can receive through the adapter has released it,
    /// and every relay that uses it has ended for good, and so has the generator.
    pub fn hold(&self, interface: &str) {
        let mut table = self.lock();
        table.held = Some(interface.into());
        for Running { relay, .. } in table.running.values() {
            if relay.uses_interface(interface) {
                relay.stop(RelayStopReason::AdapterChange);
            }
        }
        if let Some(generator) = &mut table.generator
            && generator.uses_interface(interface)
        {
            generator.stop(GeneratorStopReason::AdapterChange);
        }
        let affected = || {
            table
                .running
                .values()
                .filter(|running| running.control.uses(interface))
        };
        for running in affected() {
            *running.control.hold() = Hold {
                wanted: true,
                reached: false,
            };
        }
        for running in affected() {
            let mut hold = running.control.hold();
            // A pump that has ended released its source as well.
            while !hold.reached && !running.pump.is_finished() {
                let waited = running.control.held.wait_timeout(hold, BATCH_INTERVAL);
                hold = waited.expect("no code panics while holding the lock").0;
            }
        }
    }

    /// Lets every held capture go on. One that cannot open its port or interface again
    /// fails with the reason. No relay and no generator starts again.
    pub fn resume(&self) {
        let mut table = self.lock();
        table.held = None;
        for running in table.running.values() {
            running.control.hold().wanted = false;
        }
    }

    /// What runs now and would be cut short by quitting the app. A change of settings
    /// first, then the senders, then a capture that carries none of them.
    pub fn activity(&self) -> Option<Activity> {
        let table = self.lock();
        if table.held.is_some() {
            Some(Activity::Change)
        } else if table.generator_runs() {
            Some(Activity::Signal)
        } else if table.relay_runs() {
            Some(Activity::Relay)
        } else if !table.running.is_empty() {
            Some(Activity::Capture)
        } else {
            None
        }
    }

    /// Ends everything, because the page that knew of it is gone.
    pub fn stop_all(&self) {
        let mut table = self.lock();
        table.page += 1;
        // Its drop waits for the last packet.
        table.generator = None;
        for running in table.running.values() {
            running.control.stop.store(true, Ordering::Relaxed);
        }
        while let Some((_, running)) = table.running.pop_first() {
            // A pump that panicked has ended as well.
            let _ = running.pump.join();
        }
    }

    fn lock(&self) -> MutexGuard<'_, Table> {
        self.0
            .lock()
            .expect("no code panics while holding the lock")
    }
}

/// What to open, also again after an adapter change.
#[derive(Debug, Clone)]
enum SourceConfig {
    Udp(UdpConfig),
    Pcap(PcapConfig),
}

impl Serialize for SourceConfig {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(tag = "provider", rename_all = "SCREAMING_SNAKE_CASE")]
        enum Fields<'a> {
            DirectUdp {
                address: Ipv4Addr,
                port: u16,
                interface: Option<&'a str>,
            },
            Pcap {
                interface: &'a str,
                filter: Option<&'a str>,
                promiscuous: bool,
            },
        }
        match self {
            Self::Udp(UdpConfig { bind, interface }) => Fields::DirectUdp {
                address: *bind.ip(),
                port: bind.port(),
                interface: interface.as_deref(),
            },
            Self::Pcap(PcapConfig {
                interface,
                filter,
                promiscuous,
            }) => Fields::Pcap {
                interface,
                filter: filter.as_deref(),
                promiscuous: *promiscuous,
            },
        }
        .serialize(serializer)
    }
}

impl TryFrom<SourceRequest> for SourceConfig {
    type Error = SessionError;

    fn try_from(source: SourceRequest) -> Result<Self, SessionError> {
        Ok(match source {
            SourceRequest::DirectUdp {
                address,
                port,
                interface,
            } => {
                let address: Ipv4Addr = address
                    .trim()
                    .parse()
                    .map_err(|_| SessionError::InvalidAddress)?;
                let port = u16::try_from(port)
                    .ok()
                    .filter(|port| *port != 0)
                    .ok_or(SessionError::InvalidPort)?;
                Self::Udp(UdpConfig {
                    bind: SocketAddrV4::new(address, port),
                    interface,
                })
            }
            SourceRequest::Pcap {
                interface,
                filter,
                promiscuous,
            } => Self::Pcap(PcapConfig {
                interface,
                filter,
                promiscuous,
            }),
        })
    }
}

impl SourceConfig {
    fn open(&self) -> Result<Box<dyn Source>, CaptureError> {
        Ok(match self {
            Self::Udp(config) => Box::new(UdpSource::bind(config)?),
            Self::Pcap(config) => Box::new(PcapSource::open(config)?),
        })
    }

    /// Whether packets can arrive through the adapter. A capture that names no interface
    /// listens on all of them, except on a loopback address.
    fn uses(&self, adapter: &str) -> bool {
        match self {
            Self::Udp(UdpConfig { bind, interface }) => match interface {
                Some(interface) => interface == adapter,
                None => !bind.ip().is_loopback(),
            },
            Self::Pcap(config) => config.interface == adapter,
        }
    }
}

/// Runs until a stop request or the end of the capture.
fn pump(
    mut session: Session,
    mut packets: Receiver<Packet>,
    mut streams: StreamTable,
    control: &Control,
    open: impl Fn() -> Result<Box<dyn Source>, CaptureError>,
    send: impl Fn(CaptureBatch),
) -> SessionStats {
    let (tap, relay) = (session.tap(), session.relay());
    let mut pending = Pending::new(session.facts());
    let mut due = Instant::now() + BATCH_INTERVAL;
    while !control.stop.load(Ordering::Relaxed) {
        let wait = due.saturating_duration_since(Instant::now());
        if pending.is_held() {
            let mut hold = control.hold();
            if hold.wanted {
                // Another hold can follow before this one was seen to end.
                if !std::mem::replace(&mut hold.reached, true) {
                    control.held.notify_all();
                }
                drop(hold);
                thread::sleep(wait.min(HOLD_POLL_INTERVAL));
            } else {
                drop(hold);
                match open().and_then(|source| session.resume(source, DEFAULT_QUEUE_CAPACITY)) {
                    Ok(receiver) => packets = receiver,
                    Err(error) => {
                        session.fail(error);
                        break;
                    }
                }
                streams.capture_interrupted();
                pending.end_gap(session.elapsed());
            }
        } else if control.hold().wanted {
            let paused = session.pause();
            // The worker has ended, so this stops at the last packet it queued.
            for packet in packets.try_iter() {
                pending.add(packet.observe(&mut streams));
            }
            if paused.state != SessionState::Paused {
                break;
            }
            pending.begin_gap(session.elapsed());
            control.hold().reached = true;
            control.held.notify_all();
        } else {
            match packets.recv_timeout(wait) {
                Ok(packet) => pending.add(packet.observe(&mut streams)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let now = Instant::now();
        if now < due {
            continue;
        }
        due = now + BATCH_INTERVAL;
        *control.report() =
            Some(pending.report(session.elapsed(), session.stats(), &streams, relay.status()));
        // A full disk or the size limit has ended the recording.
        if tap.ended()
            && let Some(recorded) = tap.stop()
        {
            control.save_info(&recorded);
        }
        if pending
            .sent
            .saturating_sub(control.acked.load(Ordering::Relaxed))
            < MAX_UNACKED
        {
            let (now, stats) = (session.elapsed(), session.stats());
            let outputs = (tap.status(), relay.status());
            send(pending.take(now, stats, &streams, outputs, false));
        }
    }
    let stats = session.stop();
    let ended = session.elapsed();
    for packet in packets {
        pending.add(packet.observe(&mut streams));
    }
    *control.report() = Some(pending.report(ended, stats.clone(), &streams, relay.status()));
    if let Some(recorded) = tap.stop() {
        control.save_info(&recorded);
    }
    let outputs = (tap.status(), relay.status());
    send(pending.take(ended, stats.clone(), &streams, outputs, true));
    stats
}

/// The batch being filled.
struct Pending {
    source: SourceFacts,
    sent: u64,
    packets: Vec<ObservedPacket>,
    bytes: usize,
    omitted: u64,
    /// The last one is open while the capture is held.
    gaps: Vec<CaptureGap>,
}

impl Pending {
    fn new(source: SourceFacts) -> Self {
        Self {
            source,
            sent: 0,
            packets: Vec::new(),
            bytes: 0,
            omitted: 0,
            gaps: Vec::new(),
        }
    }

    fn add(&mut self, packet: ObservedPacket) {
        let bytes = self.bytes + packet.packet.payload.len();
        if self.packets.len() < MAX_BATCH_PACKETS && bytes <= MAX_BATCH_BYTES {
            self.bytes = bytes;
            self.packets.push(packet);
        } else {
            self.omitted += 1;
        }
    }

    fn is_held(&self) -> bool {
        self.gaps.last().is_some_and(|gap| gap.to_ms.is_none())
    }

    fn begin_gap(&mut self, now: Duration) {
        self.gaps.push(CaptureGap {
            from_ms: millis(now),
            to_ms: None,
        });
    }

    fn end_gap(&mut self, now: Duration) {
        if let Some(gap) = self.gaps.last_mut() {
            gap.to_ms = Some(millis(now));
        }
    }

    fn report(
        &self,
        now: Duration,
        stats: SessionStats,
        streams: &StreamTable,
        relay: Option<RelayStatus>,
    ) -> Report {
        Report {
            elapsed_ms: millis(now),
            gaps: self.gaps.clone(),
            stats,
            metrics: streams.snapshot(now),
            relay,
        }
    }

    fn take(
        &mut self,
        now: Duration,
        stats: SessionStats,
        streams: &StreamTable,
        (recording, relay): (Option<RecordingStatus>, Option<RelayStatus>),
        last: bool,
    ) -> CaptureBatch {
        self.sent += 1;
        self.bytes = 0;
        CaptureBatch {
            batch: self.sent,
            last,
            elapsed_ms: millis(now),
            source: self.source,
            packets: std::mem::take(&mut self.packets),
            omitted_packets: self.omitted,
            gaps: self.gaps.clone(),
            recording,
            relay,
            stats,
            metrics: streams.snapshot(now),
        }
    }
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use trace_capture::session::Arrival;
    use trace_core::metrics::{Destination, FlowKey};

    use super::*;

    fn arrival(payload_len: usize) -> Arrival {
        Arrival {
            flow: FlowKey {
                capture_point: "mock".into(),
                src: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1),
                dst: Destination {
                    address: None,
                    port: 2,
                },
            },
            payload: vec![0; payload_len],
            captured: None,
        }
    }

    /// Delivers the payload sizes, then fails like an unplugged adapter.
    struct Unplugged(Vec<usize>);

    impl Source for Unplugged {
        fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
            match self.0.pop() {
                Some(len) => Ok(Some(arrival(len))),
                None => Err(CaptureError::InterfaceNotFound { name: "en9".into() }),
            }
        }

        fn kernel_drops(&self) -> Option<u64> {
            None
        }
    }

    /// For captures that are not held, so they open nothing again.
    fn never() -> Result<Box<dyn Source>, CaptureError> {
        unreachable!()
    }

    /// Runs a pump without a stop request and returns its batches and result.
    fn run(source: Unplugged) -> (Vec<CaptureBatch>, SessionStats) {
        let (session, packets) = Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap();
        let (sender, batches) = channel();
        let streams = StreamTable::new(MetricsConfig::default());
        let stats = pump(
            session,
            packets,
            streams,
            &Control::default(),
            never,
            move |batch| {
                sender.send(batch).unwrap();
            },
        );
        (batches.into_iter().collect(), stats)
    }

    #[test]
    fn a_capture_that_fails_sends_its_packets_and_the_reason() {
        let (batches, stats) = run(Unplugged(vec![5, 5, 5]));
        let failed = SessionState::Failed {
            error: CaptureError::InterfaceNotFound { name: "en9".into() },
        };
        assert_eq!(stats.state, failed);
        let last = batches.last().unwrap();
        assert!(last.last);
        assert_eq!(last.stats, stats);
        let packets: usize = batches.iter().map(|batch| batch.packets.len()).sum();
        assert_eq!(packets, 3);
    }

    #[test]
    fn an_adapter_unplugged_while_recording_leaves_a_complete_file() {
        /// Delivers one packet for each message, and is unplugged with the sender.
        struct Cable(Receiver<()>);
        impl Source for Cable {
            fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
                let unplugged = |_| CaptureError::InterfaceNotFound { name: "en9".into() };
                self.0.recv().map(|()| Some(arrival(5))).map_err(unplugged)
            }

            fn kernel_drops(&self) -> Option<u64> {
                None
            }
        }
        let dir = std::env::temp_dir().join(format!("olkiv-trace-unplug-{}", std::process::id()));
        let (plugged, cable) = channel();
        let (session, packets) = Session::start(Cable(cable), DEFAULT_QUEUE_CAPACITY).unwrap();
        let folder = Folder::new(dir.clone());
        session
            .tap()
            .start(&folder, "unplugged", 1_000_000)
            .unwrap();
        for _ in 0..3 {
            plugged.send(()).unwrap();
        }
        drop(plugged);

        let (sender, batches) = channel();
        let streams = StreamTable::new(MetricsConfig::default());
        pump(
            session,
            packets,
            streams,
            &Control::default(),
            never,
            move |batch| {
                sender.send(batch).unwrap();
            },
        );
        let last = batches.into_iter().last().unwrap();
        assert!(last.last);
        let recording = serde_json::to_value(last.recording.unwrap()).unwrap();
        let lines = std::fs::read_to_string(dir.join("unplugged.jsonl")).unwrap();
        let info = std::fs::read(dir.join("unplugged.jsonl.info")).unwrap();
        std::fs::remove_dir_all(dir).unwrap();

        assert_eq!(
            (&recording["state"], &recording["records"]),
            (&"STOPPED".into(), &3.into())
        );
        let packets = lines
            .lines()
            .filter(|line| line.contains("payloadHex"))
            .count();
        assert_eq!(packets, 3);
        assert!(lines.ends_with('\n'));
        let info: serde_json::Value = serde_json::from_slice(&info).unwrap();
        assert_eq!(info["stats"]["state"], "FAILED");
        assert_eq!(info["stats"]["error"]["code"], "INTERFACE_NOT_FOUND");
    }

    #[test]
    fn a_batch_is_also_limited_by_its_payload_bytes() {
        const LARGE: usize = 60_000;
        let (batches, _) = run(Unplugged(vec![LARGE; 10]));
        for batch in &batches {
            let bytes: usize = batch.packets.iter().map(|p| p.packet.payload.len()).sum();
            assert!(bytes <= MAX_BATCH_BYTES);
        }
        let shown: usize = batches.iter().map(|batch| batch.packets.len()).sum();
        assert_eq!(shown as u64 + batches.last().unwrap().omitted_packets, 10);
        assert!(batches.last().unwrap().omitted_packets > 0);
    }

    #[test]
    fn each_batch_has_the_full_byte_limit() {
        const LARGE: usize = MAX_BATCH_BYTES / 4;
        let (session, packets) =
            Session::start(Unplugged(vec![LARGE; 8]), DEFAULT_QUEUE_CAPACITY).unwrap();
        let mut streams = StreamTable::new(MetricsConfig::default());
        let mut pending = Pending::new(session.facts());
        for _ in 0..2 {
            for _ in 0..4 {
                pending.add(packets.recv().unwrap().observe(&mut streams));
            }
            let batch = pending.take(
                session.elapsed(),
                session.stats(),
                &streams,
                (None, None),
                false,
            );
            assert_eq!((batch.packets.len(), batch.omitted_packets), (4, 0));
        }
    }

    #[test]
    fn packets_still_queued_at_the_stop_are_in_the_last_batch() {
        let (mut session, packets) =
            Session::start(Unplugged(vec![5; 3]), DEFAULT_QUEUE_CAPACITY).unwrap();
        while session.stats().state == SessionState::Running {
            thread::yield_now();
        }
        session.stop();
        let control = Control::default();
        control.stop.store(true, Ordering::Relaxed);
        let (sender, batches) = channel();
        let streams = StreamTable::new(MetricsConfig::default());
        pump(session, packets, streams, &control, never, move |batch| {
            sender.send(batch).unwrap();
        });
        let batches: Vec<_> = batches.into_iter().collect();
        assert_eq!(batches.len(), 1);
        assert!(batches[0].last);
        assert_eq!(batches[0].packets.len(), 3);
    }

    /// Built by hand, because macOS opens a passive capture only with more rights.
    #[test]
    fn a_passive_capture_feeds_no_relay() {
        let sessions = Sessions::default();
        let (release, held) = channel::<()>();
        let (session, _packets) =
            Session::start(Unplugged(vec![]), DEFAULT_QUEUE_CAPACITY).unwrap();
        let control = Arc::new(Control {
            source: Some(SourceConfig::Pcap(PcapConfig {
                interface: "en9".into(),
                filter: None,
                promiscuous: false,
            })),
            ..Control::default()
        });
        let (tap, relay) = (session.tap(), session.relay());
        let pump = thread::spawn(move || {
            let _ = held.recv();
            session.stats()
        });
        let running = Running {
            control,
            tap,
            relay,
            pump,
        };
        sessions.lock().running.insert(1, running);
        assert_eq!(sessions.relay_source(1), Err(RelayError::PassiveCapture));
        assert_eq!(sessions.relay_source(2), Err(RelayError::NoCapture));
        drop(release);
        // A capture that has failed keeps its place until the UI stops it.
        let ended = || sessions.lock().running[&1].pump.is_finished();
        while !ended() {
            thread::yield_now();
        }
        assert_eq!(sessions.relay_source(1), Err(RelayError::NoCapture));
        sessions.stop_all();
    }
}
