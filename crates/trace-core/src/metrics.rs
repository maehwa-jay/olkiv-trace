//! Per-stream Free-D D1 metrics over a monotonic clock supplied by the caller.
//!
//! D1 carries no sequence number or timecode. These metrics describe when valid
//! packets arrived at one capture point. They cannot say why a packet is absent or
//! how long any packet was in transit.

use std::collections::{BTreeMap, VecDeque};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::freed::{D1Error, D1Frame, decode_d1};

/// Streams tracked at once. Beyond this, the longest-stale stream makes room.
pub const MAX_STREAMS: usize = 64;
/// Arrivals kept per stream. Faster streams get a shorter, still exact, window.
pub const MAX_WINDOW_PACKETS: usize = 4096;

/// How long the last valid frame counts as the present position. After that its values are
/// withheld, so that an old position cannot pass for a live one.
pub const POSE_LIFETIME: Duration = Duration::from_millis(1500);

const RECOVERED_HOLD: Duration = Duration::from_secs(3);
/// An interval counts as long from this multiple of the expected interval.
const LONG_INTERVAL_FACTOR: f64 = 1.5;
/// Spread within the window that still counts as static, to absorb encoder noise.
const STATIC_ANGLE_DEG: f64 = 0.01;
const STATIC_POSITION_MM: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Destination {
    /// `None` when the OS did not report which local address received the packet.
    pub address: Option<Ipv4Addr>,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowKey {
    /// Provider and interface that observed the packet.
    pub capture_point: String,
    pub src: SocketAddrV4,
    pub dst: Destination,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamKey {
    #[serde(flatten)]
    pub flow: FlowKey,
    pub camera_id: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MetricsConfigError {
    InvalidExpectedRate,
    InvalidWindow,
    InvalidStaleAfter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetricsConfig {
    expected_interval: Option<Duration>,
    window: Duration,
    stale_after: Duration,
}

impl MetricsConfig {
    pub const DEFAULT_WINDOW: Duration = Duration::from_secs(2);

    /// `expected_pps` is a packet rate (1 to 10,000), which may differ from the video
    /// frame rate. Without `stale_after`, a stream is stale after the longer of 0.5 s
    /// and five expected intervals, or after 2 s when no rate is expected.
    pub fn new(
        expected_pps: Option<f64>,
        window: Duration,
        stale_after: Option<Duration>,
    ) -> Result<Self, MetricsConfigError> {
        let expected_interval = match expected_pps {
            None => None,
            Some(pps) if (1.0..=10_000.0).contains(&pps) => {
                Some(Duration::from_secs_f64(1.0 / pps))
            }
            Some(_) => return Err(MetricsConfigError::InvalidExpectedRate),
        };
        if !(Duration::from_millis(100)..=Duration::from_secs(10)).contains(&window) {
            return Err(MetricsConfigError::InvalidWindow);
        }
        let stale_after = stale_after.unwrap_or_else(|| match expected_interval {
            Some(interval) => (interval * 5).max(Duration::from_millis(500)),
            None => Duration::from_secs(2),
        });
        if !(Duration::from_millis(10)..=Duration::from_secs(3600)).contains(&stale_after) {
            return Err(MetricsConfigError::InvalidStaleAfter);
        }
        Ok(Self {
            expected_interval,
            window,
            stale_after,
        })
    }
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self::new(None, Self::DEFAULT_WINDOW, None).expect("the defaults are in range")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Activity {
    Active,
    /// Silent for more than half of the stale limit.
    Quiet,
    /// Silent for longer than the stale limit; the last values are no longer current.
    Stale,
    /// Receiving again after being stale, shown for three seconds.
    Recovered,
}

/// Change of position or angle within the window. Zoom and focus are not considered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Movement {
    Unknown,
    Moving,
    /// Normal for a camera at rest; not evidence of a fault.
    Static,
}

/// Comparison of valid arrivals with the rate the user expects. It is an estimate: a
/// late packet, a corrupt packet, a sender pause and a capture drop all look the same.
/// A silence is added when the next valid packet ends it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GapEstimate {
    pub long_intervals: u64,
    /// Expected arrival times inside those intervals with no valid packet.
    pub unfilled_slots: u64,
}

/// Counters run from the first valid packet; window values cover `window_ms`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamSnapshot {
    pub key: StreamKey,
    pub activity: Activity,
    pub movement: Movement,
    pub valid_packets: u64,
    /// Failed packets that claimed this camera ID. The ID itself may be corrupt.
    pub checksum_errors: u64,
    pub recoveries: u64,
    /// Time since the last valid packet.
    pub last_seen_age_ms: f64,
    pub window_ms: f64,
    /// `None` until the stream has been observed for a full window.
    pub pps: Option<f64>,
    /// Standard deviation of the intervals between valid packets. `None` below two
    /// intervals.
    pub interarrival_jitter_ms: Option<f64>,
    /// `None` when no expected rate is set.
    pub gap_estimate: Option<GapEstimate>,
    /// The last valid frame. `None` from [`POSE_LIFETIME`] after it.
    pub pose: Option<D1Frame>,
}

/// What arrives right now, over all streams. "Now" reaches back by [`POSE_LIFETIME`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Signal {
    /// Nothing has arrived since the app began, or went on, to listen.
    Waiting,
    /// Datagrams arrived before, but none does now.
    UdpStopped,
    /// Datagrams arrive, but none of them is valid D1.
    NoValidD1,
    ValidD1,
}

/// Counters since the start. Every observed datagram is in exactly one of them, whether or
/// not its stream is tracked.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reception {
    pub signal: Signal,
    /// Time since the last datagram of any kind. `None` before the first one.
    pub last_packet_age_ms: Option<f64>,
    pub valid_packets: u64,
    pub checksum_errors: u64,
    /// Not D1 by its length or header.
    pub other_packets: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSnapshot {
    pub reception: Reception,
    /// Ordered by key.
    pub streams: Vec<StreamSnapshot>,
    /// Checksum failures whose claimed camera ID matches no stream on that flow.
    pub unattributed_checksum_errors: u64,
    /// Stale streams removed to make room for new ones.
    pub evicted_streams: u64,
    /// Valid packets left out because every tracked stream was still current.
    pub untracked_packets: u64,
}

#[derive(Debug)]
pub struct StreamTable {
    config: MetricsConfig,
    last_packet: Option<Duration>,
    last_valid: Option<Duration>,
    /// Nothing has arrived since [`Self::capture_interrupted`].
    interrupted: bool,
    valid_packets: u64,
    checksum_errors: u64,
    other_packets: u64,
    streams: BTreeMap<StreamKey, Stream>,
    unattributed_checksum_errors: u64,
    evicted_streams: u64,
    untracked_packets: u64,
}

impl StreamTable {
    pub fn new(config: MetricsConfig) -> Self {
        Self {
            config,
            last_packet: None,
            last_valid: None,
            interrupted: false,
            valid_packets: 0,
            checksum_errors: 0,
            other_packets: 0,
            streams: BTreeMap::new(),
            unattributed_checksum_errors: 0,
            evicted_streams: 0,
            untracked_packets: 0,
        }
    }

    /// Decodes one UDP payload and records it. `at` is the arrival on the same
    /// monotonic clock as `snapshot`; a time before the stream's last one is raised to
    /// it. Only a valid packet creates a stream.
    pub fn observe(
        &mut self,
        flow: &FlowKey,
        at: Duration,
        payload: &[u8],
    ) -> Result<D1Frame, D1Error> {
        let decoded = decode_d1(payload);
        self.count(at, &decoded);
        let camera_id = match &decoded {
            Ok(frame) => frame.camera_id,
            // The decoder has already checked the length.
            Err(D1Error::ChecksumMismatch { .. }) => payload[1],
            Err(_) => return decoded,
        };
        let key = StreamKey {
            flow: flow.clone(),
            camera_id,
        };
        match (&decoded, self.streams.get_mut(&key)) {
            (Ok(frame), Some(stream)) => stream.record(&self.config, at, frame),
            (Ok(frame), None) => {
                if self.make_room(at) {
                    self.streams.insert(key, Stream::new(at, frame));
                } else {
                    self.untracked_packets += 1;
                }
            }
            (Err(_), Some(stream)) => stream.checksum_errors += 1,
            (Err(_), None) => self.unattributed_checksum_errors += 1,
        }
        decoded
    }

    /// The app itself did not listen for a while. The silence until the next packet of
    /// each stream says nothing about the sender, so it counts neither as an interval nor
    /// as a recovery, and the window starts again.
    pub fn capture_interrupted(&mut self) {
        self.interrupted = true;
        for stream in self.streams.values_mut() {
            stream.interrupted = true;
        }
    }

    pub fn snapshot(&self, now: Duration) -> MetricsSnapshot {
        MetricsSnapshot {
            reception: Reception {
                signal: self.signal(now),
                last_packet_age_ms: self.last_packet.map(|at| millis(now.saturating_sub(at))),
                valid_packets: self.valid_packets,
                checksum_errors: self.checksum_errors,
                other_packets: self.other_packets,
            },
            streams: self
                .streams
                .iter()
                .map(|(key, stream)| stream.snapshot(key, &self.config, now))
                .collect(),
            unattributed_checksum_errors: self.unattributed_checksum_errors,
            evicted_streams: self.evicted_streams,
            untracked_packets: self.untracked_packets,
        }
    }

    fn count(&mut self, at: Duration, decoded: &Result<D1Frame, D1Error>) {
        self.interrupted = false;
        self.last_packet = self.last_packet.max(Some(at));
        match decoded {
            Ok(_) => {
                self.last_valid = self.last_valid.max(Some(at));
                self.valid_packets += 1;
            }
            Err(D1Error::ChecksumMismatch { .. }) => self.checksum_errors += 1,
            Err(_) => self.other_packets += 1,
        }
    }

    fn signal(&self, now: Duration) -> Signal {
        let current = |at: Option<Duration>| at.is_some_and(|at| is_current(at, now));
        if self.interrupted || self.last_packet.is_none() {
            Signal::Waiting
        } else if !current(self.last_packet) {
            Signal::UdpStopped
        } else if !current(self.last_valid) {
            Signal::NoValidD1
        } else {
            Signal::ValidD1
        }
    }

    fn make_room(&mut self, now: Duration) -> bool {
        if self.streams.len() < MAX_STREAMS {
            return true;
        }
        let oldest = self
            .streams
            .iter()
            .min_by_key(|(_, stream)| stream.last_seen)
            .filter(|(_, stream)| stream.silence(now) > self.config.stale_after)
            .map(|(key, _)| key.clone());
        let Some(key) = oldest else {
            return false;
        };
        self.streams.remove(&key);
        self.evicted_streams += 1;
        true
    }
}

#[derive(Debug)]
struct Sample {
    at: Duration,
    angles_deg: [f64; 3],
    position_mm: [f64; 3],
}

impl Sample {
    fn new(at: Duration, frame: &D1Frame) -> Self {
        Self {
            at,
            angles_deg: [frame.pan_deg, frame.tilt_deg, frame.roll_deg],
            position_mm: [frame.x_mm, frame.y_mm, frame.z_mm],
        }
    }
}

#[derive(Debug)]
struct Stream {
    /// Start of the continuous observation.
    first_seen: Duration,
    last_seen: Duration,
    recovered_at: Option<Duration>,
    /// Time of the newest sample removed because the buffer was full.
    truncated_at: Option<Duration>,
    samples: VecDeque<Sample>,
    last_frame: D1Frame,
    valid_packets: u64,
    checksum_errors: u64,
    recoveries: u64,
    gaps: GapEstimate,
    /// See [`StreamTable::capture_interrupted`].
    interrupted: bool,
}

impl Stream {
    fn new(at: Duration, frame: &D1Frame) -> Self {
        Self {
            first_seen: at,
            last_seen: at,
            recovered_at: None,
            truncated_at: None,
            samples: VecDeque::from([Sample::new(at, frame)]),
            last_frame: frame.clone(),
            valid_packets: 1,
            checksum_errors: 0,
            recoveries: 0,
            gaps: GapEstimate::default(),
            interrupted: false,
        }
    }

    fn silence(&self, now: Duration) -> Duration {
        now.saturating_sub(self.last_seen)
    }

    fn record(&mut self, config: &MetricsConfig, at: Duration, frame: &D1Frame) {
        let at = at.max(self.last_seen);
        if std::mem::take(&mut self.interrupted) {
            self.first_seen = at;
            self.last_seen = at;
            self.recovered_at = None;
            self.truncated_at = None;
            self.samples.clear();
        }
        let interval = self.silence(at);
        if interval > config.stale_after {
            self.recoveries += 1;
            self.recovered_at = Some(at);
        }
        if let Some(expected) = config.expected_interval {
            let ratio = interval.as_secs_f64() / expected.as_secs_f64();
            if ratio >= LONG_INTERVAL_FACTOR {
                self.gaps.long_intervals += 1;
                self.gaps.unfilled_slots += ratio.round() as u64 - 1;
            }
        }
        self.last_seen = at;
        self.valid_packets += 1;
        self.samples.push_back(Sample::new(at, frame));
        self.last_frame = frame.clone();

        if let Some(start) = at.checked_sub(config.window) {
            while self
                .samples
                .front()
                .is_some_and(|oldest| oldest.at <= start)
            {
                self.samples.pop_front();
            }
        }
        if self.samples.len() > MAX_WINDOW_PACKETS {
            self.truncated_at = self.samples.pop_front().map(|oldest| oldest.at);
        }
    }

    fn snapshot(&self, key: &StreamKey, config: &MetricsConfig, now: Duration) -> StreamSnapshot {
        let now = now.max(self.last_seen);
        let observed = now - self.first_seen;

        // The window is half-open, (start, now], so a steady rate counts exactly.
        // `None` means nothing is old enough to leave it yet.
        let start = now.checked_sub(config.window).max(self.truncated_at);
        let samples: Vec<&Sample> = self
            .samples
            .iter()
            .filter(|sample| start.is_none_or(|start| sample.at > start))
            .collect();
        let span = start.map_or(observed, |start| (now - start).min(observed));
        let pps = (observed >= config.window && !span.is_zero())
            .then(|| samples.len() as f64 / span.as_secs_f64());

        let activity = self.activity(config, now);
        StreamSnapshot {
            key: key.clone(),
            activity,
            movement: if activity == Activity::Stale {
                Movement::Unknown
            } else {
                let continuous = now - self.recovered_at.unwrap_or(self.first_seen);
                movement(&samples, continuous >= config.window)
            },
            valid_packets: self.valid_packets,
            checksum_errors: self.checksum_errors,
            recoveries: self.recoveries,
            last_seen_age_ms: millis(self.silence(now)),
            window_ms: millis(span),
            pps,
            interarrival_jitter_ms: jitter_ms(&samples),
            gap_estimate: config.expected_interval.map(|_| self.gaps),
            pose: (!self.interrupted && is_current(self.last_seen, now))
                .then(|| self.last_frame.clone()),
        }
    }

    fn activity(&self, config: &MetricsConfig, now: Duration) -> Activity {
        let silence = self.silence(now);
        if silence > config.stale_after {
            Activity::Stale
        } else if silence > config.stale_after / 2 {
            Activity::Quiet
        } else if self
            .recovered_at
            .is_some_and(|at| now - at < RECOVERED_HOLD)
        {
            Activity::Recovered
        } else {
            Activity::Active
        }
    }
}

/// Whether something from `at` still describes the present.
fn is_current(at: Duration, now: Duration) -> bool {
    now.saturating_sub(at) < POSE_LIFETIME
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn jitter_ms(samples: &[&Sample]) -> Option<f64> {
    let intervals: Vec<f64> = samples
        .windows(2)
        .map(|pair| millis(pair[1].at - pair[0].at))
        .collect();
    if intervals.len() < 2 {
        return None;
    }
    let count = intervals.len() as f64;
    let mean = intervals.iter().sum::<f64>() / count;
    let variance = intervals.iter().map(|ms| (ms - mean).powi(2)).sum::<f64>() / count;
    Some(variance.sqrt())
}

/// Two samples can prove movement. Only a full window without a break can show rest.
fn movement(samples: &[&Sample], full_window: bool) -> Movement {
    let [first, _, ..] = samples else {
        return Movement::Unknown;
    };
    let spread = |offset: &dyn Fn(&Sample) -> f64| {
        let (low, high) = samples.iter().fold((0.0_f64, 0.0_f64), |(low, high), s| {
            let value = offset(s);
            (low.min(value), high.max(value))
        });
        high - low
    };
    let moved = (0..3).any(|axis| {
        spread(&|s| turn(first.angles_deg[axis], s.angles_deg[axis])) > STATIC_ANGLE_DEG
            || spread(&|s| s.position_mm[axis] - first.position_mm[axis]) > STATIC_POSITION_MM
    });
    match (moved, full_window) {
        (true, _) => Movement::Moving,
        (false, true) => Movement::Static,
        (false, false) => Movement::Unknown,
    }
}

/// Shortest rotation in degrees, so noise around +/-180 is not read as a full turn.
fn turn(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}
