//! Writes a running session to a file.
//!
//! A session that sees frames is recorded as a pcap file with every captured frame. A
//! Direct UDP session never sees frames, so its recording holds the payloads and what the
//! socket reported, in a format of its own.
//!
//! The capture thread hands data to a bounded queue and never waits for the disk. Only
//! whole records reach the file: after a failed write it is cut back to the last one.

use std::fs::File;
use std::io::{self, Write};
use std::num::TryFromIntError;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use trace_core::storage::StorageError;

use crate::folder::{FileKind, Folder, RecordingError, create_private, info_path};
use crate::frame::{LinkType, RawFrame};
use crate::pcap::SNAPLEN;
use crate::session::Packet;

/// What a user may set, in bytes.
pub const SIZE_LIMITS: RangeInclusive<u64> = 1_000_000..=100_000_000_000;
pub const DEFAULT_SIZE_LIMIT: u64 = 1_000_000_000;

const QUEUE_RECORDS: usize = 16_384;
/// Data waiting for the disk.
const QUEUE_BYTES: usize = 32 * 1024 * 1024;
/// Written at once, or earlier after `FLUSH_INTERVAL`.
const BUFFER_BYTES: usize = 256 * 1024;
const FLUSH_INTERVAL: Duration = Duration::from_millis(500);

pub const PAYLOADS_FORMAT: &str = "olkiv-trace-udp-payloads";
pub const PAYLOADS_VERSION: u64 = 1;

/// The first line of a payload recording. Every other line is a [`Packet`].
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PayloadsHeader {
    pub format: String,
    pub schema_version: u64,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecordingState {
    Recording,
    Stopped,
    /// The next record would have exceeded the size limit.
    SizeLimitReached,
    /// The file holds what was written before.
    Failed {
        error: StorageError,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStatus {
    pub file: String,
    pub kind: FileKind,
    #[serde(flatten)]
    pub state: RecordingState,
    /// Records in the file: frames for pcap, otherwise UDP packets.
    pub records: u64,
    pub bytes: u64,
    pub max_bytes: u64,
    /// Offered while recording, but not in the file, because the disk was too slow or a
    /// write failed. A record refused by the size limit ends the recording and counts too.
    pub missed: u64,
}

/// Where a recording is written. Tests put a failing disk here.
pub trait Disk: Write + Send + 'static {
    fn cut_to(&mut self, len: u64) -> io::Result<()>;
    fn sync(&mut self) -> io::Result<()>;
}

impl Disk for File {
    fn cut_to(&mut self, len: u64) -> io::Result<()> {
        self.set_len(len)
    }

    fn sync(&mut self) -> io::Result<()> {
        self.sync_all()
    }
}

/// The connection between a session and its recording. Clones share the same recording.
#[derive(Clone)]
pub struct Tap {
    link: Option<LinkType>,
    slot: Arc<Mutex<Slot>>,
}

#[derive(Default)]
struct Slot {
    active: Option<Recorder>,
    last: Option<Arc<Shared>>,
}

struct Recorder {
    queue: SyncSender<Item>,
    shared: Arc<Shared>,
    writer: JoinHandle<()>,
}

struct Shared {
    status: Mutex<RecordingStatus>,
    /// Records that did not fit in the queue. `status.missed` has only those that the
    /// writer gave up.
    refused: AtomicU64,
    queued_bytes: AtomicUsize,
    path: Option<PathBuf>,
}

enum Item {
    Frame {
        unix_micros: u64,
        wire_len: usize,
        bytes: Vec<u8>,
    },
    Packet(Packet),
}

impl Item {
    fn size(&self) -> usize {
        size_of::<Self>()
            + match self {
                Self::Frame { bytes, .. } => bytes.len(),
                Self::Packet(packet) => packet.payload.len(),
            }
    }
}

impl Tap {
    /// `link` is the link type of the frames, or `None` when there are none.
    pub(crate) fn new(link: Option<LinkType>) -> Self {
        Self {
            link,
            slot: Arc::default(),
        }
    }

    pub(crate) fn link(&self) -> Option<LinkType> {
        self.link
    }

    fn kind(&self) -> FileKind {
        match self.link {
            Some(_) => FileKind::Pcap,
            None => FileKind::Payloads,
        }
    }

    /// Records from now on into a new file. The extension follows from the session.
    pub fn start(
        &self,
        folder: &Folder,
        name: &str,
        max_bytes: u64,
    ) -> Result<RecordingStatus, RecordingError> {
        let mut slot = self.lock();
        refuse_second(&slot)?;
        if !SIZE_LIMITS.contains(&max_bytes) {
            return Err(RecordingError::InvalidSizeLimit);
        }
        let (file_name, path, file) = folder.create(name, self.kind())?;
        // Held by the writer until the file is complete. Nobody else knows the new file,
        // so this fails only on a disk without locks, where recording still works.
        let _ = file.try_lock();
        let started = self.begin(
            &mut slot,
            Box::new(file),
            file_name,
            Some(path.clone()),
            max_bytes,
        );
        if started.is_err() {
            // Only the header could be in it.
            let _ = std::fs::remove_file(path);
        }
        started
    }

    /// Records to any disk, without a file that could be found or exported.
    pub fn start_on(
        &self,
        disk: impl Disk,
        max_bytes: u64,
    ) -> Result<RecordingStatus, RecordingError> {
        let mut slot = self.lock();
        refuse_second(&slot)?;
        self.begin(&mut slot, Box::new(disk), String::new(), None, max_bytes)
    }

    fn begin(
        &self,
        slot: &mut Slot,
        mut disk: Box<dyn Disk>,
        file: String,
        path: Option<PathBuf>,
        max_bytes: u64,
    ) -> Result<RecordingStatus, RecordingError> {
        let header = match self.link {
            Some(link) => pcap_header(link),
            None => payloads_header(),
        };
        disk.write_all(&header)?;
        let status = RecordingStatus {
            file,
            kind: self.kind(),
            state: RecordingState::Recording,
            records: 0,
            bytes: header.len() as u64,
            max_bytes,
            missed: 0,
        };
        let shared = Arc::new(Shared {
            status: Mutex::new(status.clone()),
            refused: AtomicU64::new(0),
            queued_bytes: AtomicUsize::new(0),
            path,
        });
        let (queue, items) = sync_channel(QUEUE_RECORDS);
        let writer = thread::Builder::new().name("trace-record".into()).spawn({
            let shared = Arc::clone(&shared);
            move || write(disk, &items, &shared)
        })?;
        slot.last = Some(Arc::clone(&shared));
        slot.active = Some(Recorder {
            queue,
            shared,
            writer,
        });
        Ok(status)
    }

    /// The running or the last recording of this session.
    pub fn status(&self) -> Option<RecordingStatus> {
        let last = self.lock().last.clone();
        last.map(|shared| shared.status())
    }

    /// Whether a recording has ended on its own and waits for [`Tap::stop`].
    pub fn ended(&self) -> bool {
        let slot = self.lock();
        let active = slot.active.as_ref();
        active.is_some_and(|recorder| recorder.writer.is_finished())
    }

    /// Returns after everything queued is in the file. `None` when no recording waits for
    /// an end, so of two callers only one gets the result.
    pub fn stop(&self) -> Option<Recorded> {
        // The capture thread must not wait for the disk, so the lock is released first.
        let Recorder {
            queue,
            shared,
            writer,
        } = self.lock().active.take()?;
        drop(queue);
        if writer.join().is_err() {
            let mut status = shared.lock();
            if status.state == RecordingState::Recording {
                status.state = RecordingState::Failed {
                    error: StorageError::StorageFailed { os_error: None },
                };
            }
        }
        Some(Recorded {
            status: shared.status(),
            path: shared.path.clone(),
        })
    }

    /// For frames that a source with frames has read. The data is copied.
    pub(crate) fn offer_frame(&self, frame: RawFrame<'_>) {
        if self.link.is_some() {
            self.offer(|| Item::Frame {
                unix_micros: frame.unix_micros,
                wire_len: frame.wire_len,
                bytes: frame.bytes.to_vec(),
            });
        }
    }

    /// Ignored when the session has frames, which hold the same data.
    pub(crate) fn offer_packet(&self, packet: &Packet) {
        if self.link.is_none() {
            self.offer(|| Item::Packet(packet.clone()));
        }
    }

    fn offer(&self, item: impl FnOnce() -> Item) {
        let slot = self.lock();
        let Some(Recorder { queue, shared, .. }) = &slot.active else {
            return;
        };
        // Held until the item is queued, so that the writer misses none when it ends.
        let status = shared.lock();
        if status.state != RecordingState::Recording {
            return;
        }
        let item = item();
        let size = item.size();
        let queued = shared.queued_bytes.fetch_add(size, Ordering::Relaxed);
        if queued + size > QUEUE_BYTES || queue.try_send(item).is_err() {
            shared.queued_bytes.fetch_sub(size, Ordering::Relaxed);
            shared.refused.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot
            .lock()
            .expect("no code panics while holding the lock")
    }
}

fn refuse_second(slot: &Slot) -> Result<(), RecordingError> {
    match slot.active {
        Some(_) => Err(RecordingError::AlreadyRecording),
        None => Ok(()),
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, RecordingStatus> {
        self.status
            .lock()
            .expect("no code panics while holding the lock")
    }

    fn status(&self) -> RecordingStatus {
        let mut status = self.lock().clone();
        status.missed += self.refused.load(Ordering::Relaxed);
        status
    }
}

/// A recording that has ended.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub status: RecordingStatus,
    path: Option<PathBuf>,
}

impl Recorded {
    /// Stores what the recording itself cannot hold, such as drop counters, next to it.
    /// An export includes it. Without it, the recording is still complete.
    pub fn save_info(&self, info: &impl Serialize) -> Result<(), RecordingError> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let bytes = serde_json::to_vec(info).map_err(io::Error::from)?;
        let path = info_path(path);
        let written = create_private(&path).and_then(|mut file| file.write_all(&bytes));
        if written.is_err() {
            let _ = std::fs::remove_file(path);
        }
        Ok(written?)
    }
}

/// Runs until the queue is closed and empty, or the recording cannot go on.
fn write(mut disk: Box<dyn Disk>, items: &Receiver<Item>, shared: &Shared) {
    let mut buffer = Vec::with_capacity(BUFFER_BYTES);
    let mut buffered = 0;
    let mut flush_at = Instant::now() + FLUSH_INTERVAL;
    let mut end = RecordingState::Stopped;
    let max_bytes = shared.lock().max_bytes;
    loop {
        let wait = flush_at.saturating_duration_since(Instant::now());
        let closed = match items.recv_timeout(wait) {
            Ok(item) => {
                shared
                    .queued_bytes
                    .fetch_sub(item.size(), Ordering::Relaxed);
                let whole = buffer.len();
                append(&mut buffer, &item);
                if shared.lock().bytes + buffer.len() as u64 > max_bytes {
                    buffer.truncate(whole);
                    end = RecordingState::SizeLimitReached;
                    shared.refused.fetch_add(1, Ordering::Relaxed);
                } else {
                    buffered += 1;
                }
                false
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => true,
        };
        let ending = closed || end != RecordingState::Stopped;
        if ending || buffer.len() >= BUFFER_BYTES || Instant::now() >= flush_at {
            if let Err(error) = flush(&mut *disk, &mut buffer, &mut buffered, shared) {
                shared.refused.fetch_add(buffered, Ordering::Relaxed);
                end = RecordingState::Failed {
                    error: error.into(),
                };
            }
            flush_at = Instant::now() + FLUSH_INTERVAL;
        }
        if closed || end != RecordingState::Stopped {
            break;
        }
    }
    if let (Err(error), false) = (disk.sync(), matches!(end, RecordingState::Failed { .. })) {
        end = RecordingState::Failed {
            error: error.into(),
        };
    }
    // Releases the lock on the file before the recording can be seen as ended.
    drop(disk);
    let mut status = shared.lock();
    status.state = end;
    // Nothing is queued any more once the state has changed.
    shared
        .refused
        .fetch_add(items.try_iter().count() as u64, Ordering::Relaxed);
}

fn flush(
    disk: &mut dyn Disk,
    buffer: &mut Vec<u8>,
    buffered: &mut u64,
    shared: &Shared,
) -> io::Result<()> {
    if buffer.is_empty() {
        return Ok(());
    }
    let before = shared.lock().bytes;
    if let Err(error) = disk.write_all(buffer) {
        // Part of the buffer may be in the file. The first error is the one to report.
        let _ = disk.cut_to(before);
        return Err(error);
    }
    let mut status = shared.lock();
    status.bytes += buffer.len() as u64;
    status.records += std::mem::take(buffered);
    buffer.clear();
    Ok(())
}

fn append(buffer: &mut Vec<u8>, item: &Item) {
    match item {
        Item::Frame {
            unix_micros,
            wire_len,
            bytes,
        } => {
            let field = |value: Result<u32, TryFromIntError>| value.unwrap_or(u32::MAX);
            for value in [
                field((unix_micros / 1_000_000).try_into()),
                (unix_micros % 1_000_000) as u32,
                field(bytes.len().try_into()),
                field((*wire_len).try_into()),
            ] {
                buffer.extend(value.to_le_bytes());
            }
            buffer.extend(bytes);
        }
        Item::Packet(packet) => {
            serde_json::to_writer(&mut *buffer, packet).expect("a packet always serializes");
            buffer.push(b'\n');
        }
    }
}

/// Classic pcap, little-endian, with times in microseconds.
fn pcap_header(link: LinkType) -> Vec<u8> {
    let mut header = Vec::with_capacity(24);
    header.extend(0xA1B2_C3D4_u32.to_le_bytes());
    header.extend(2_u16.to_le_bytes());
    header.extend(4_u16.to_le_bytes());
    // Time zone and accuracy, always zero.
    header.extend([0; 8]);
    header.extend(SNAPLEN.to_le_bytes());
    header.extend(link.file_value().to_le_bytes());
    header
}

fn payloads_header() -> Vec<u8> {
    let header = PayloadsHeader {
        format: PAYLOADS_FORMAT.into(),
        schema_version: PAYLOADS_VERSION,
        note: "UDP payloads from a socket. Network frames were not seen and are not included."
            .into(),
    };
    let mut line = serde_json::to_vec(&header).expect("plain data always serializes");
    line.push(b'\n');
    line
}
