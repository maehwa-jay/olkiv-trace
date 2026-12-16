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

use crate::frame::{LinkType, RawFrame, SkippedFrames};
use crate::record::Tap;
use crate::relay::{Relay, StopReason};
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

    /// The link type of the frames. `None` when the source never sees frames, so that a
    /// recording of it can only hold payloads.
    fn frame_link(&self) -> Option<LinkType> {
        None
    }

    /// The most bytes of a frame that the source keeps. `None` when it never sees frames.
    fn snaplen(&self) -> Option<u32> {
        None
    }

    /// Who states the time of the packets.
    fn clock(&self) -> PacketClock {
        PacketClock::App
    }

    /// The frame read by the last `receive`, also when it held no usable datagram.
    fn last_frame(&self) -> Option<RawFrame<'_>> {
        None
    }
}

impl Source for Box<dyn Source> {
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
        self.as_mut().receive()
    }

    fn kernel_drops(&self) -> Option<u64> {
        self.as_ref().kernel_drops()
    }

    fn skipped_frames(&self) -> Option<SkippedFrames> {
        self.as_ref().skipped_frames()
    }

    fn frame_link(&self) -> Option<LinkType> {
        self.as_ref().frame_link()
    }

    fn snaplen(&self) -> Option<u32> {
        self.as_ref().snaplen()
    }

    fn clock(&self) -> PacketClock {
        self.as_ref().clock()
    }

    fn last_frame(&self) -> Option<RawFrame<'_>> {
        self.as_ref().last_frame()
    }
}

/// How a source sees the traffic. Fixed while the session lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFacts {
    /// `None` for a source that never sees frames, here and below.
    pub link_type: Option<LinkType>,
    pub snaplen: Option<u32>,
    pub clock: PacketClock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PacketClock {
    /// macOS notes the time when it captures the frame.
    Kernel,
    /// The time when the app read the packet, which is later.
    App,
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
    /// Not listening, but the session can go on, see [`Session::pause`].
    Paused,
    Stopped,
    Failed {
        error: CaptureError,
    },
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
    /// When the last of them was captured, on the wall clock. `None` before the first.
    pub last_received_unix_micros: Option<u64>,
    /// Packets the app discarded because its own queue was full.
    pub queue_drops: u64,
    /// `None` means unknown, not zero.
    pub kernel_drops: Option<u64>,
    /// `None` for a source that never sees frames.
    pub skipped_frames: Option<SkippedFrames>,
}

pub struct Session {
    started: Instant,
    facts: SourceFacts,
    stop: Arc<AtomicBool>,
    stats: Arc<Mutex<SessionStats>>,
    tap: Tap,
    relay: Relay,
    worker: Option<JoinHandle<()>>,
}

impl Session {
    /// The receiver disconnects once the session has ended and the queue is empty.
    pub fn start(
        source: impl Source,
        queue_capacity: NonZeroUsize,
    ) -> Result<(Self, Receiver<Packet>), CaptureError> {
        let tap = Tap::new(source.frame_link());
        let mut session = Self {
            facts: SourceFacts {
                link_type: source.frame_link(),
                snaplen: source.snaplen(),
                clock: source.clock(),
            },
            tap,
            relay: Relay::default(),
            started: Instant::now(),
            stop: Arc::new(AtomicBool::new(false)),
            stats: Arc::new(Mutex::new(SessionStats {
                session_id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
                state: SessionState::Paused,
                received_packets: 0,
                received_bytes: 0,
                last_received_unix_micros: None,
                queue_drops: 0,
                kernel_drops: Some(0),
                skipped_frames: Some(SkippedFrames::default()),
            })),
            worker: None,
        };
        let receiver = session.resume(source, queue_capacity)?;
        Ok((session, receiver))
    }

    /// Releases the source like [`Session::stop`], but [`Session::resume`] can follow. A
    /// session that has failed stays failed. A relay ends for good.
    pub fn pause(&mut self) -> SessionStats {
        self.relay.close(StopReason::AdapterChange);
        self.stop();
        let mut stats = lock(&self.stats);
        if stats.state == SessionState::Stopped {
            stats.state = SessionState::Paused;
        }
        drop(stats);
        self.stats()
    }

    /// Starts and stops recordings of this session, from any thread. A recording goes on
    /// through a pause. The owner of the session ends it.
    pub fn tap(&self) -> Tap {
        self.tap.clone()
    }

    /// Starts and stops the relay of this session, from any thread. It ends with the
    /// session and at a pause, and [`Session::resume`] does not start it again.
    pub fn relay(&self) -> Relay {
        self.relay.clone()
    }

    /// Goes on with another source. Counters, packet numbers and the clock continue; the
    /// receiver is a new one. Does nothing but fail unless the session is paused, or when
    /// the frames of the source would not fit into the same capture file.
    pub fn resume(
        &mut self,
        source: impl Source,
        queue_capacity: NonZeroUsize,
    ) -> Result<Receiver<Packet>, CaptureError> {
        let before = {
            let mut stats = lock(&self.stats);
            if stats.state != SessionState::Paused || source.frame_link() != self.tap.link() {
                return Err(CaptureError::WorkerFailed);
            }
            let before = Counted {
                kernel_drops: stats.kernel_drops,
                skipped_frames: stats.skipped_frames,
            };
            stats.state = SessionState::Running;
            stats.kernel_drops = before.kernel_drops(&source);
            stats.skipped_frames = before.skipped_frames(&source);
            before
        };
        self.stop.store(false, Ordering::Relaxed);
        let (sender, receiver) = sync_channel(queue_capacity.get());
        let (started, stop, stats) = (
            self.started,
            Arc::clone(&self.stop),
            Arc::clone(&self.stats),
        );
        let taps = (self.relay.clone(), self.tap.clone());
        self.relay.open();
        let worker = thread::Builder::new()
            .name("trace-capture".into())
            .spawn(move || run(source, &before, started, &stop, &stats, &taps, &sender))
            .map_err(|_| CaptureError::WorkerFailed)?;
        self.worker = Some(worker);
        Ok(receiver)
    }

    /// Ends a paused session that cannot go on.
    pub fn fail(&mut self, error: CaptureError) -> SessionStats {
        self.stop();
        lock(&self.stats).state = SessionState::Failed { error };
        self.stats()
    }

    pub fn facts(&self) -> SourceFacts {
        self.facts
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
        // The worker has done this already, unless it panicked or never ran.
        self.relay.close(StopReason::CaptureEnded);
        let mut stats = lock(&self.stats);
        if stats.state == SessionState::Paused {
            stats.state = SessionState::Stopped;
        }
        drop(stats);
        self.stats()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What earlier sources of the session had counted. Each source starts at zero.
struct Counted {
    kernel_drops: Option<u64>,
    skipped_frames: Option<SkippedFrames>,
}

impl Counted {
    /// Unknown as soon as one source does not know.
    fn kernel_drops(&self, source: &impl Source) -> Option<u64> {
        Some(self.kernel_drops? + source.kernel_drops()?)
    }

    fn skipped_frames(&self, source: &impl Source) -> Option<SkippedFrames> {
        Some(self.skipped_frames?.plus(source.skipped_frames()?))
    }
}

fn run(
    mut source: impl Source,
    before: &Counted,
    started: Instant,
    stop: &AtomicBool,
    stats: &Mutex<SessionStats>,
    (relay, tap): &(Relay, Tap),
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
        // First, so that nothing below can delay it.
        if let Some(Arrival { flow, payload, .. }) = &arrival {
            relay.offer(flow.src, payload);
        }
        let at = started.elapsed();
        let now = SystemTime::now();
        if let Some(frame) = source.last_frame() {
            tap.offer_frame(frame);
        }
        let mut stats = lock(stats);
        stats.skipped_frames = before.skipped_frames(&source);
        if at.saturating_sub(drops_read) >= KERNEL_DROPS_INTERVAL {
            drops_read = at;
            stats.kernel_drops = before.kernel_drops(&source).or(stats.kernel_drops);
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
        stats.last_received_unix_micros = Some(packet.unix_micros);
        tap.offer_packet(&packet);
        if queue.try_send(packet).is_err() {
            stats.queue_drops += 1;
        }
    }
    relay.close(StopReason::CaptureEnded);
    let kernel_drops = before.kernel_drops(&source);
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

pub(crate) fn unix_micros(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_micros() as u64)
}

fn as_millis<S: Serializer>(at: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_f64(at.as_secs_f64() * 1000.0)
}
