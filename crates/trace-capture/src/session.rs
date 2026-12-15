//! A capture session: one worker thread moves packets from a source to a bounded queue.
//!
//! The worker never waits for the consumer. When the queue is full, the newest packet
//! is dropped and counted, so a stalled consumer cannot stall the capture.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Serialize, Serializer};
use trace_core::freed::{D1Error, D1Frame};
use trace_core::metrics::{FlowKey, StreamTable};

use crate::frame::SkippedFrames;
use crate::{CaptureError, as_hex};

/// With the largest UDP payloads this bounds the queue to about 64 MiB.
pub const DEFAULT_QUEUE_CAPACITY: NonZeroUsize = NonZeroUsize::new(1024).unwrap();

/// Reading the kernel counter is a system call, so it is not done for every packet.
const KERNEL_DROPS_INTERVAL: Duration = Duration::from_millis(100);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Where a session gets its packets. Dropping the source must release its OS handle.
pub trait Source: Send + 'static {
    /// Waits a short, bounded time for one packet, so that a stop request is noticed.
    /// `None` means nothing arrived. An error ends the session.
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError>;

    /// Packets the OS discarded before the source could read them. `None` when the OS
    /// does not report it.
    fn kernel_drops(&self) -> Option<u64>;

    /// Frames read that held no usable UDP datagram. `None` when the source never sees
    /// frames.
    fn skipped_frames(&self) -> Option<SkippedFrames> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub flow: FlowKey,
    pub payload: Vec<u8>,
    /// When the OS captured the packet, if it says so.
    pub captured: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Packet {
    /// Position in the session, from 1. Dropped packets use a number too, so a jump
    /// shows where the queue was full.
    pub seq: u64,
    /// When the OS captured the packet, or else when the app read it, as time since the
    /// session started.
    #[serde(rename = "atMs", serialize_with = "as_millis")]
    pub at: Duration,
    /// The same moment on the wall clock.
    pub unix_micros: u64,
    pub flow: FlowKey,
    #[serde(rename = "payloadHex", serialize_with = "as_hex")]
    pub payload: Vec<u8>,
}

/// A packet with its decoding result. Exactly one of `d1` and `d1_error` is set.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedPacket {
    #[serde(flatten)]
    pub packet: Packet,
    pub d1: Option<D1Frame>,
    pub d1_error: Option<D1Error>,
}

impl Packet {
    /// Decodes the packet and records it in `streams`.
    pub fn observe(self, streams: &mut StreamTable) -> ObservedPacket {
        let decoded = streams.observe(&self.flow, self.at, &self.payload);
        let (d1, d1_error) = match decoded {
            Ok(frame) => (Some(frame), None),
            Err(error) => (None, Some(error)),
        };
        ObservedPacket {
            packet: self,
            d1,
            d1_error,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SessionState {
    Running,
    Stopped,
    Failed { error: CaptureError },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStats {
    pub session_id: u64,
    #[serde(flatten)]
    pub state: SessionState,
    /// Every UDP packet read from the source, including those in `queue_drops`.
    pub received_packets: u64,
    pub received_bytes: u64,
    /// Packets the app discarded because its own queue was full.
    pub queue_drops: u64,
    /// `None` means unknown, not zero.
    pub kernel_drops: Option<u64>,
    /// `None` for a source that never sees frames.
    pub skipped_frames: Option<SkippedFrames>,
}

pub struct Session {
    started: Instant,
    stop: Arc<AtomicBool>,
    stats: Arc<Mutex<SessionStats>>,
    worker: Option<JoinHandle<()>>,
}

impl Session {
    /// The receiver disconnects once the session has ended and the queue is empty.
    pub fn start(
        source: impl Source,
        queue_capacity: NonZeroUsize,
    ) -> Result<(Self, Receiver<Packet>), CaptureError> {
        let (sender, receiver) = sync_channel(queue_capacity.get());
        let started = Instant::now();
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(Mutex::new(SessionStats {
            session_id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            state: SessionState::Running,
            received_packets: 0,
            received_bytes: 0,
            queue_drops: 0,
            kernel_drops: source.kernel_drops(),
            skipped_frames: source.skipped_frames(),
        }));
        let worker = thread::Builder::new()
            .name("trace-capture".into())
            .spawn({
                let (stop, stats) = (Arc::clone(&stop), Arc::clone(&stats));
                move || run(source, started, &stop, &stats, &sender)
            })
            .map_err(|_| CaptureError::WorkerFailed)?;
        let session = Self {
            started,
            stop,
            stats,
            worker: Some(worker),
        };
        Ok((session, receiver))
    }

    /// Now, on the clock of `Packet::at`.
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn stats(&self) -> SessionStats {
        // Read before the state: a worker that ends normally records its state first.
        let ended = self.worker.as_ref().is_none_or(JoinHandle::is_finished);
        let mut stats = lock(&self.stats).clone();
        if ended && stats.state == SessionState::Running {
            stats.state = SessionState::Failed {
                error: CaptureError::WorkerFailed,
            };
        }
        stats
    }

    /// Returns after the worker has ended and the source is released. Packets already
    /// queued stay readable. Stopping again is harmless.
    pub fn stop(&mut self) -> SessionStats {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            // A panic leaves the state at `Running`, which `stats` reports as a failure.
            let _ = worker.join();
        }
        self.stats()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(
    mut source: impl Source,
    started: Instant,
    stop: &AtomicBool,
    stats: &Mutex<SessionStats>,
    queue: &SyncSender<Packet>,
) {
    let mut end = SessionState::Stopped;
    let mut drops_read = Duration::ZERO;
    while !stop.load(Ordering::Relaxed) {
        let arrival = match source.receive() {
            Ok(arrival) => arrival,
            Err(error) => {
                end = SessionState::Failed { error };
                break;
            }
        };
        let at = started.elapsed();
        let now = SystemTime::now();
        let mut stats = lock(stats);
        stats.skipped_frames = source.skipped_frames();
        if at.saturating_sub(drops_read) >= KERNEL_DROPS_INTERVAL {
            drops_read = at;
            stats.kernel_drops = source.kernel_drops().or(stats.kernel_drops);
        }
        let Some(Arrival {
            flow,
            payload,
            captured,
        }) = arrival
        else {
            continue;
        };
        // The OS hands over captured packets in groups, so the time of reading would
        // distort their intervals. A capture time in the future counts as now.
        let age = captured.map_or(Duration::ZERO, |captured| {
            now.duration_since(captured).unwrap_or_default()
        });
        stats.received_packets += 1;
        stats.received_bytes += payload.len() as u64;
        let packet = Packet {
            seq: stats.received_packets,
            at: at.saturating_sub(age),
            unix_micros: unix_micros(captured.unwrap_or(now)),
            flow,
            payload,
        };
        if queue.try_send(packet).is_err() {
            stats.queue_drops += 1;
        }
    }
    let kernel_drops = source.kernel_drops();
    // Release the OS handle before the session can be seen as ended.
    drop(source);
    let mut stats = lock(stats);
    // A source that failed may no longer know; the last known count still holds.
    stats.kernel_drops = kernel_drops.or(stats.kernel_drops);
    stats.state = end;
}

fn lock(stats: &Mutex<SessionStats>) -> MutexGuard<'_, SessionStats> {
    stats
        .lock()
        .expect("no code panics while holding the stats lock")
}

fn unix_micros(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_micros() as u64)
}

fn as_millis<S: Serializer>(at: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_f64(at.as_secs_f64() * 1000.0)
}
