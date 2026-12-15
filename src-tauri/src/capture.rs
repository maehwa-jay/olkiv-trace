//! Running captures and the batches they send to the UI.
//!
//! Each session has a pump thread that empties the capture queue at once and reports ten
//! times a second. A UI that stops acknowledging batches gets no more of them, so nothing
//! piles up, while measuring goes on.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use trace_capture::CaptureError;
use trace_capture::pcap::{PcapConfig, PcapSource};
use trace_capture::session::{
    DEFAULT_QUEUE_CAPACITY, ObservedPacket, Packet, Session, SessionStats,
};
use trace_capture::udp::{UdpConfig, UdpSource};
use trace_core::metrics::{MetricsConfig, MetricsSnapshot, StreamTable};

pub const MAX_SESSIONS: usize = 16;
pub const MAX_BATCH_PACKETS: usize = 500;
/// Counts UDP payload bytes. One packet always fits.
pub const MAX_BATCH_BYTES: usize = 256 * 1024;
/// Batches on their way to the UI at once.
pub const MAX_UNACKED: u64 = 3;
const BATCH_INTERVAL: Duration = Duration::from_millis(100);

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
    pub packets: Vec<ObservedPacket>,
    /// Packets since the start that were measured but left out of every batch, because
    /// the batch was full. They are not drops.
    pub omitted_packets: u64,
    pub stats: SessionStats,
    pub metrics: MetricsSnapshot,
}

#[derive(Default)]
pub struct Sessions(Mutex<BTreeMap<u64, Running>>);

struct Running {
    control: Arc<Control>,
    pump: JoinHandle<SessionStats>,
}

#[derive(Default)]
struct Control {
    stop: AtomicBool,
    acked: AtomicU64,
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

        // Held until the session is listed, so `stop_all` cannot miss it.
        let mut sessions = self.lock();
        if sessions.len() >= MAX_SESSIONS {
            return Err(SessionError::TooManySessions);
        }
        let (session, packets) = open(request.source)?;
        let id = session.stats().session_id;
        let control = Arc::new(Control::default());
        let pump = thread::Builder::new()
            .name("trace-pump".into())
            .spawn({
                let control = Arc::clone(&control);
                move || pump(session, packets, StreamTable::new(metrics), &control, send)
            })
            .map_err(|_| CaptureError::WorkerFailed)?;
        sessions.insert(id, Running { control, pump });
        Ok(id)
    }

    pub fn ack(&self, session_id: u64, batch: u64) {
        if let Some(running) = self.lock().get(&session_id) {
            running.control.acked.fetch_max(batch, Ordering::Relaxed);
        }
    }

    /// Returns after the last batch was sent and the port or interface is released.
    pub fn stop(&self, session_id: u64) -> Result<SessionStats, SessionError> {
        let running = self
            .lock()
            .remove(&session_id)
            .ok_or(SessionError::SessionNotFound { session_id })?;
        running.control.stop.store(true, Ordering::Relaxed);
        let stats = running.pump.join();
        Ok(stats.map_err(|_| CaptureError::WorkerFailed)?)
    }

    pub fn stop_all(&self) {
        let mut sessions = self.lock();
        for running in sessions.values() {
            running.control.stop.store(true, Ordering::Relaxed);
        }
        while let Some((_, running)) = sessions.pop_first() {
            // A pump that panicked has ended as well.
            let _ = running.pump.join();
        }
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<u64, Running>> {
        self.0
            .lock()
            .expect("no code panics while holding the lock")
    }
}

fn open(source: SourceRequest) -> Result<(Session, Receiver<Packet>), SessionError> {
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
            let source = UdpSource::bind(&UdpConfig {
                bind: SocketAddrV4::new(address, port),
                interface,
            })?;
            Session::start(source, DEFAULT_QUEUE_CAPACITY)?
        }
        SourceRequest::Pcap {
            interface,
            filter,
            promiscuous,
        } => {
            let source = PcapSource::open(&PcapConfig {
                interface,
                filter,
                promiscuous,
            })?;
            Session::start(source, DEFAULT_QUEUE_CAPACITY)?
        }
    })
}

/// Runs until a stop request or the end of the capture.
fn pump(
    mut session: Session,
    packets: Receiver<Packet>,
    mut streams: StreamTable,
    control: &Control,
    send: impl Fn(CaptureBatch),
) -> SessionStats {
    let mut pending = Pending::default();
    let mut due = Instant::now() + BATCH_INTERVAL;
    while !control.stop.load(Ordering::Relaxed) {
        match packets.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(packet) => pending.add(packet.observe(&mut streams)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        let now = Instant::now();
        if now < due {
            continue;
        }
        due = now + BATCH_INTERVAL;
        if pending
            .sent
            .saturating_sub(control.acked.load(Ordering::Relaxed))
            < MAX_UNACKED
        {
            send(pending.take(session.elapsed(), session.stats(), &streams, false));
        }
    }
    let stats = session.stop();
    let ended = session.elapsed();
    for packet in packets {
        pending.add(packet.observe(&mut streams));
    }
    send(pending.take(ended, stats.clone(), &streams, true));
    stats
}

/// The batch being filled.
#[derive(Default)]
struct Pending {
    sent: u64,
    packets: Vec<ObservedPacket>,
    bytes: usize,
    omitted: u64,
}

impl Pending {
    fn add(&mut self, packet: ObservedPacket) {
        let bytes = self.bytes + packet.packet.payload.len();
        if self.packets.len() < MAX_BATCH_PACKETS && bytes <= MAX_BATCH_BYTES {
            self.bytes = bytes;
            self.packets.push(packet);
        } else {
            self.omitted += 1;
        }
    }

    fn take(
        &mut self,
        now: Duration,
        stats: SessionStats,
        streams: &StreamTable,
        last: bool,
    ) -> CaptureBatch {
        self.sent += 1;
        self.bytes = 0;
        CaptureBatch {
            batch: self.sent,
            last,
            elapsed_ms: now.as_secs_f64() * 1000.0,
            packets: std::mem::take(&mut self.packets),
            omitted_packets: self.omitted,
            stats,
            metrics: streams.snapshot(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use trace_capture::session::{Arrival, SessionState, Source};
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
        let mut pending = Pending::default();
        for _ in 0..2 {
            for _ in 0..4 {
                pending.add(packets.recv().unwrap().observe(&mut streams));
            }
            let batch = pending.take(session.elapsed(), session.stats(), &streams, false);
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
        pump(session, packets, streams, &control, move |batch| {
            sender.send(batch).unwrap();
        });
        let batches: Vec<_> = batches.into_iter().collect();
        assert_eq!(batches.len(), 1);
        assert!(batches[0].last);
        assert_eq!(batches[0].packets.len(), 3);
    }
}
