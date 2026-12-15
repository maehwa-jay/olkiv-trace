//! Recording and export. The UDP tests use real sockets on 127.0.0.1, the others fake
//! sources and disks.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::net::UdpSocket;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use trace_capture::CaptureError;
use trace_capture::export::{ExportFormat, Exported, export};
use trace_capture::folder::{FileKind, Folder, RecordingError};
use trace_capture::frame::{LinkType, RawFrame};
use trace_capture::pcap::PcapFile;
use trace_capture::record::{DEFAULT_SIZE_LIMIT, Disk, RecordingState, RecordingStatus, Tap};
use trace_capture::session::{Arrival, DEFAULT_QUEUE_CAPACITY, Packet, Session, Source};
use trace_capture::udp::{UdpConfig, UdpSource};
use trace_core::metrics::{Destination, FlowKey};
use trace_core::storage::StorageError;

/// The vector from `OLKIV_TRACE_Task_16_Addendum.md`.
const CAMERA_7: [u8; 29] = [
    0xD1, 0x07, 0x2D, 0x00, 0x00, 0xE9, 0x40, 0x00, 0x01, 0x20, 0x00, 0x01, 0x34, 0xA0, 0xFF, 0x72,
    0x10, 0x01, 0x77, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1B,
];

struct TempFolder(PathBuf, Folder);

impl TempFolder {
    /// The folder itself does not exist yet.
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("olkiv-trace-record-{}-{number}", std::process::id());
        let root = std::env::temp_dir().join(name);
        fs::create_dir(&root).unwrap();
        let folder = Folder::new(root.join("recordings"));
        Self(root, folder)
    }

    fn path(&self, file: &str) -> PathBuf {
        self.1.path().join(file)
    }

    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.path(file)).unwrap()
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn eventually(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Delivers what the test asks for, either as frames or as payloads.
struct Fake {
    link: Option<LinkType>,
    wanted: Arc<AtomicUsize>,
    delivered: usize,
    payload: Vec<u8>,
    has_frame: bool,
}

impl Source for Fake {
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
        self.has_frame = false;
        if self.delivered == self.wanted.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
            return Ok(None);
        }
        self.delivered += 1;
        self.has_frame = self.link.is_some();
        Ok(Some(Arrival {
            flow: FlowKey {
                capture_point: "fake".into(),
                src: "192.0.2.10:50000".parse().unwrap(),
                dst: Destination {
                    address: None,
                    port: 40000,
                },
            },
            payload: self.payload.clone(),
            captured: None,
        }))
    }

    fn kernel_drops(&self) -> Option<u64> {
        None
    }

    fn frame_link(&self) -> Option<LinkType> {
        self.link
    }

    fn last_frame(&self) -> Option<RawFrame<'_>> {
        self.has_frame.then_some(RawFrame {
            unix_micros: 1_700_000_000_000_001,
            wire_len: self.payload.len() + 5,
            bytes: &self.payload,
        })
    }
}

/// A session whose consumer never stalls, and the number of packets it should deliver.
struct FakeSession {
    session: Session,
    wanted: Arc<AtomicUsize>,
    _packets: Receiver<Packet>,
}

impl FakeSession {
    fn new(link: Option<LinkType>, payload: Vec<u8>) -> Self {
        let wanted = Arc::new(AtomicUsize::new(0));
        let source = Fake {
            link,
            wanted: Arc::clone(&wanted),
            delivered: 0,
            payload,
            has_frame: false,
        };
        // A large queue stands in for a consumer.
        let capacity = NonZeroUsize::new(200_000).unwrap();
        let (session, packets) = Session::start(source, capacity).unwrap();
        Self {
            session,
            wanted,
            _packets: packets,
        }
    }

    fn tap(&self) -> Tap {
        self.session.tap()
    }

    /// Returns when the session has read `count` more packets.
    fn deliver(&self, count: usize) {
        let total = self.wanted.fetch_add(count, Ordering::SeqCst) + count;
        eventually("packets are read", || {
            self.session.stats().received_packets == total as u64
        });
    }
}

fn udp_session() -> (Session, Receiver<Packet>, UdpSocket) {
    let source = UdpSource::bind(&UdpConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        interface: None,
    })
    .unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    sender.connect(source.local_addr()).unwrap();
    let (session, packets) = Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap();
    (session, packets, sender)
}

fn send(session: &Session, sender: &UdpSocket, payloads: &[&[u8]]) {
    let before = session.stats().received_packets;
    for payload in payloads {
        sender.send(payload).unwrap();
    }
    eventually("the packets arrive", || {
        session.stats().received_packets == before + payloads.len() as u64
    });
}

#[test]
fn a_udp_session_is_recorded_as_payloads_and_never_as_frames() {
    let folder = TempFolder::new();
    let (mut session, _packets, sender) = udp_session();
    send(&session, &sender, &[b"before"]);
    let tap = session.tap();
    let started = tap.start(&folder.1, "stage", DEFAULT_SIZE_LIMIT).unwrap();
    assert_eq!(started.kind, FileKind::Payloads);
    assert_eq!(started.file, "stage.jsonl");
    send(&session, &sender, &[&CAMERA_7, b"", b"hi"]);
    let status = tap.stop().unwrap().status;
    send(&session, &sender, &[b"after"]);
    session.stop();

    assert_eq!(status.state, RecordingState::Stopped);
    assert_eq!((status.records, status.missed), (3, 0));
    let text = folder.text("stage.jsonl");
    assert_eq!(status.bytes, text.len() as u64);
    let lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0]["format"], "olkiv-trace-udp-payloads");
    assert_eq!(lines[0]["schemaVersion"], 1);
    let hex: String = CAMERA_7.iter().map(|byte| format!("{byte:02X}")).collect();
    for (line, (seq, payload)) in lines[1..]
        .iter()
        .zip([(2, hex.as_str()), (3, ""), (4, "6869")])
    {
        assert_eq!(line["seq"], seq);
        assert_eq!(line["payloadHex"], payload);
        assert_eq!(
            line["flow"]["src"],
            sender.local_addr().unwrap().to_string()
        );
        // Only what the socket reported: no link, IP or UDP header.
        let keys: Vec<_> = line.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["atMs", "flow", "payloadHex", "seq", "unixMicros"]);
    }

    // Nothing that reads capture files takes it for one, and there is no second file.
    let path = folder.path("stage.jsonl");
    assert!(matches!(
        PcapFile::open(&path).err(),
        Some(CaptureError::FileInvalid { .. })
    ));
    let files: Vec<_> = fs::read_dir(folder.1.path()).unwrap().collect();
    assert_eq!(files.len(), 1);
}

#[test]
fn frames_keep_their_time_bytes_and_size_on_the_wire() {
    let folder = TempFolder::new();
    let fake = FakeSession::new(Some(LinkType::Ethernet), vec![0xAB; 20]);
    let tap = fake.tap();
    tap.start(&folder.1, "frames", DEFAULT_SIZE_LIMIT).unwrap();
    fake.deliver(2);
    let status = tap.stop().unwrap().status;
    assert_eq!((status.kind, status.records), (FileKind::Pcap, 2));

    // Written out by hand from the pcap file format.
    let mut expected = vec![0xD4, 0xC3, 0xB2, 0xA1, 2, 0, 4, 0];
    expected.extend([0; 8]);
    expected.extend([0, 0, 4, 0, 1, 0, 0, 0]);
    for _ in 0..2 {
        // 1_700_000_000 = 0x6553F100, then 1 microsecond, 20 bytes kept of 25.
        expected.extend([0x00, 0xF1, 0x53, 0x65, 1, 0, 0, 0, 20, 0, 0, 0, 25, 0, 0, 0]);
        expected.extend([0xAB; 20]);
    }
    assert_eq!(fs::read(folder.path("frames.pcap")).unwrap(), expected);
}

#[test]
fn a_stalled_consumer_costs_no_record() {
    let folder = TempFolder::new();
    let wanted = Arc::new(AtomicUsize::new(0));
    let source = Fake {
        link: None,
        wanted: Arc::clone(&wanted),
        delivered: 0,
        payload: vec![7],
        has_frame: false,
    };
    let (session, _packets) = Session::start(source, NonZeroUsize::new(1).unwrap()).unwrap();
    let tap = session.tap();
    tap.start(&folder.1, "all", DEFAULT_SIZE_LIMIT).unwrap();
    wanted.store(10, Ordering::SeqCst);
    eventually("the packets are read", || {
        session.stats().received_packets == 10 && session.stats().queue_drops == 9
    });
    assert_eq!(tap.stop().unwrap().status.records, 10);
}

/// Delivers frames as raw data, without a datagram.
struct Frames {
    link: LinkType,
    frames: Vec<(u64, usize, Vec<u8>)>,
    /// How many have been delivered. Starts once the recording runs.
    next: Arc<AtomicUsize>,
    current: usize,
}

impl Source for Frames {
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
        self.current = self.next.load(Ordering::SeqCst);
        if (1..=self.frames.len()).contains(&self.current) {
            self.next.fetch_add(1, Ordering::SeqCst);
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(None)
    }

    fn kernel_drops(&self) -> Option<u64> {
        None
    }

    fn frame_link(&self) -> Option<LinkType> {
        Some(self.link)
    }

    fn last_frame(&self) -> Option<RawFrame<'_>> {
        let (unix_micros, wire_len, bytes) = self.frames.get(self.current.checked_sub(1)?)?;
        Some(RawFrame {
            unix_micros: *unix_micros,
            wire_len: *wire_len,
            bytes,
        })
    }
}

/// Reads a pcap file without the code under test.
fn pcap_frames(bytes: &[u8]) -> Vec<(u64, usize, Vec<u8>)> {
    let big_endian = bytes[0] == 0xA1;
    let field = |at: usize| {
        let field: [u8; 4] = bytes[at..at + 4].try_into().unwrap();
        let value = if big_endian {
            u32::from_be_bytes(field)
        } else {
            u32::from_le_bytes(field)
        };
        value as usize
    };
    let mut frames = Vec::new();
    let mut at = 24;
    while at < bytes.len() {
        let time = field(at) as u64 * 1_000_000 + field(at + 4) as u64;
        let (kept, wire) = (field(at + 8), field(at + 12));
        at += 16;
        frames.push((time, wire, bytes[at..at + kept].to_vec()));
        at += kept;
    }
    frames
}

/// Everything `tcpdump` prints about a file, with each byte from the link header on.
fn tcpdump(path: &Path) -> String {
    let output = Command::new("/usr/sbin/tcpdump")
        .args(["-nn", "-tt", "-v", "-xx", "-r"])
        .arg(path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn tcpdump_reads_the_same_from_a_recording_as_from_the_original() {
    let folder = TempFolder::new();
    for (fixture, link) in [
        ("ethernet", LinkType::Ethernet),
        ("vlan", LinkType::Ethernet),
        ("issues", LinkType::Ethernet),
        ("loopback", LinkType::Loopback),
        ("loop_big_endian", LinkType::Loopback),
        ("raw_ip", LinkType::RawIp),
    ] {
        let original =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{fixture}.pcap"));
        let frames = pcap_frames(&fs::read(&original).unwrap());
        let count = frames.len();
        assert!(count > 0);
        let next = Arc::new(AtomicUsize::new(0));
        let source = Frames {
            link,
            frames,
            next: Arc::clone(&next),
            current: 0,
        };
        let (mut session, _packets) = Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap();
        let tap = session.tap();
        tap.start(&folder.1, fixture, DEFAULT_SIZE_LIMIT).unwrap();
        next.store(1, Ordering::SeqCst);
        eventually("the frames are read", || {
            next.load(Ordering::SeqCst) == count + 1
        });
        session.stop();
        let recorded = tap.stop().unwrap().status;
        assert_eq!((recorded.records, recorded.missed), (count as u64, 0));
        // The link type, which tcpdump also accepts in other forms.
        let copy = fs::read(folder.path(&recorded.file)).unwrap();
        let original_bytes = fs::read(&original).unwrap();
        if original_bytes[0] == 0xD4 {
            assert_eq!(copy, original_bytes, "{fixture}");
        }
        let theirs = tcpdump(&original);
        assert!(theirs.contains("0x0000:"));
        let ours = tcpdump(&folder.path(&recorded.file));
        assert_eq!(ours, theirs, "{fixture}");
    }
}

#[test]
fn the_size_limit_ends_a_recording_with_whole_records() {
    const LIMIT: u64 = 1_000_000;
    for link in [None, Some(LinkType::Ethernet)] {
        let folder = TempFolder::new();
        let fake = FakeSession::new(link, vec![7; 1_000]);
        let tap = fake.tap();
        tap.start(&folder.1, "small", LIMIT).unwrap();
        fake.deliver(1_500);
        eventually("the recording ends by itself", || tap.ended());
        let status = tap.status().unwrap();
        assert_eq!(status.state, RecordingState::SizeLimitReached);
        assert!(status.missed >= 1);
        // The capture goes on and adds nothing.
        fake.deliver(10);
        assert_eq!(tap.status().unwrap(), status);

        let file = folder.path(&status.file);
        let len = fs::metadata(&file).unwrap().len();
        assert_eq!(len, status.bytes);
        assert!(len <= LIMIT && len > LIMIT - 3_000, "{len}");
        assert_eq!(tap.stop().unwrap().status, status);

        let exported = export(&folder.1, &status.file, ExportFormat::Json).unwrap();
        assert!(!exported.summary.incomplete, "the last record is whole");
        let skipped = exported
            .summary
            .skipped_frames
            .map_or(0, |skipped| skipped.other_protocol);
        assert_eq!(exported.summary.packets + skipped, status.records);

        // A second recording of the same session is possible now.
        tap.start(&folder.1, "next", LIMIT).unwrap();
        assert_eq!(tap.status().unwrap().state, RecordingState::Recording);
    }
}

/// Keeps `room` bytes. Like a real disk, it may write part of the data before it fails.
#[derive(Clone)]
struct SmallDisk {
    data: Arc<Mutex<Vec<u8>>>,
    room: usize,
    error: ErrorKind,
}

impl Write for SmallDisk {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut data = self.data.lock().unwrap();
        let fits = bytes.len().min(self.room - data.len());
        if fits == 0 {
            return Err(self.error.into());
        }
        data.extend(&bytes[..fits]);
        Ok(fits)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Disk for SmallDisk {
    fn cut_to(&mut self, len: u64) -> io::Result<()> {
        self.data.lock().unwrap().truncate(len as usize);
        Ok(())
    }

    fn sync(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_write_error_ends_the_recording_but_not_the_capture() {
    for (error, reported) in [
        (ErrorKind::StorageFull, StorageError::StorageFull),
        (
            ErrorKind::PermissionDenied,
            StorageError::StorageFailed { os_error: None },
        ),
    ] {
        let fake = FakeSession::new(None, vec![7; 1_000]);
        let disk = SmallDisk {
            data: Arc::default(),
            room: 600_000,
            error,
        };
        let tap = fake.tap();
        tap.start_on(disk.clone(), DEFAULT_SIZE_LIMIT).unwrap();
        // Everything is offered before the disk can fail.
        let wait = disk.data.lock().unwrap();
        fake.deliver(1_000);
        drop(wait);
        eventually("the recording ends by itself", || tap.ended());
        let status = tap.status().unwrap();
        assert_eq!(status.state, RecordingState::Failed { error: reported });
        assert!(status.records > 0);
        // Every packet is either in the file or counted.
        assert_eq!(status.records + status.missed, 1_000);

        let data = disk.data.lock().unwrap().clone();
        assert_eq!(data.len() as u64, status.bytes);
        assert!(data.ends_with(b"}\n"), "cut back to the last whole record");
        let lines = data.iter().filter(|byte| **byte == b'\n').count() as u64;
        assert_eq!(lines, status.records + 1);

        fake.deliver(50);
        assert_eq!(fake.session.stats().received_packets, 1_050);
        assert_eq!(tap.stop().unwrap().status, status);
        assert!(tap.stop().is_none());
    }

    // Already the header does not fit.
    let fake = FakeSession::new(None, vec![7]);
    let disk = SmallDisk {
        data: Arc::default(),
        room: 10,
        error: ErrorKind::StorageFull,
    };
    let full = RecordingError::Storage(StorageError::StorageFull);
    let tap = fake.tap();
    assert_eq!(tap.start_on(disk, DEFAULT_SIZE_LIMIT), Err(full));
    assert_eq!(tap.status(), None);
}

/// Every write waits until the test lets it go on.
struct StuckDisk(Arc<Mutex<()>>);

impl Write for StuckDisk {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let _wait = self.0.lock().unwrap();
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
fn a_stuck_disk_stalls_neither_the_capture_nor_the_memory() {
    const PACKETS: usize = 3_000;
    let gate = Arc::new(Mutex::new(()));
    let fake = FakeSession::new(None, vec![7; 60_000]);
    let tap = fake.tap();
    tap.start_on(StuckDisk(Arc::clone(&gate)), DEFAULT_SIZE_LIMIT)
        .unwrap();
    let stuck = gate.lock().unwrap();
    fake.deliver(PACKETS);
    let missed = tap.status().unwrap().missed;
    // 32 MiB hold 559 of these payloads. A few more are with the writer.
    assert!(missed > 2_300, "{missed}");
    assert!(missed < 2_600, "{missed}");
    drop(stuck);
    let status: RecordingStatus = tap.stop().unwrap().status;
    assert_eq!(status.state, RecordingState::Stopped);
    assert_eq!(status.records + status.missed, PACKETS as u64);
}

#[test]
fn one_recording_at_a_time_and_only_under_a_free_plain_name() {
    let folder = TempFolder::new();
    let fake = FakeSession::new(None, vec![7]);
    let tap = fake.tap();
    let start = |name: &str| tap.start(&folder.1, name, DEFAULT_SIZE_LIMIT);
    for name in [
        "",
        " ",
        ".",
        "..",
        ".hidden",
        "../up",
        "/tmp/absolute",
        "a/b",
        "a\\b",
        "a:b",
        "a\0b",
        "a\nb",
        " a",
        "a ",
        &"가".repeat(67),
    ] {
        assert_eq!(start(name), Err(RecordingError::InvalidName), "{name:?}");
    }
    assert!(!folder.1.path().exists(), "nothing was created");
    for limit in [0, 999_999, 100_000_000_001, u64::MAX] {
        let refused = tap.start(&folder.1, "a", limit);
        assert_eq!(refused, Err(RecordingError::InvalidSizeLimit));
    }

    start("스테이지 A.1").unwrap();
    assert_eq!(start("b"), Err(RecordingError::AlreadyRecording));
    let active = folder.1.list().unwrap();
    assert_eq!(active.len(), 1);
    assert!(active[0].active);
    let json = ExportFormat::Json;
    assert_eq!(
        export(&folder.1, &active[0].file, json),
        Err(RecordingError::StillRecording)
    );
    tap.stop().unwrap();
    assert!(!folder.1.list().unwrap()[0].active);

    let before = folder.text("스테이지 A.1.jsonl");
    let taken = RecordingError::NameTaken {
        file: "스테이지 A.1.jsonl".into(),
    };
    assert_eq!(start("스테이지 A.1"), Err(taken));
    assert_eq!(folder.text("스테이지 A.1.jsonl"), before);
    // A link is a taken name too, and its target stays untouched.
    let outside = folder.0.join("outside");
    fs::write(&outside, "mine").unwrap();
    std::os::unix::fs::symlink(&outside, folder.path("link.jsonl")).unwrap();
    assert!(matches!(
        start("link"),
        Err(RecordingError::NameTaken { .. })
    ));
    assert_eq!(fs::read(&outside).unwrap(), b"mine");
    // The files hold customer traffic.
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(folder.path("스테이지 A.1.jsonl"))
        .unwrap()
        .permissions();
    assert_eq!(mode.mode() & 0o777, 0o600);
}

#[test]
fn only_recordings_of_the_folder_are_exported_and_listed() {
    let folder = TempFolder::new();
    assert_eq!(folder.1.list(), Ok(vec![]));
    fs::create_dir(folder.1.path()).unwrap();
    fs::write(folder.0.join("outside.jsonl"), "x").unwrap();
    std::os::unix::fs::symlink(folder.0.join("outside.jsonl"), folder.path("link.jsonl")).unwrap();
    fs::create_dir(folder.path("dir.pcap")).unwrap();
    fs::write(folder.path("notes.txt"), "x").unwrap();
    fs::write(folder.path("a.jsonl.info"), "{}").unwrap();
    fs::write(folder.path("a.csv"), "x").unwrap();
    fs::write(folder.path("bad.jsonl"), "{}\n").unwrap();
    fs::write(folder.path("bad.pcap"), "no capture file").unwrap();
    let mut listed: Vec<_> = folder
        .1
        .list()
        .unwrap()
        .into_iter()
        .map(|entry| (entry.file, entry.kind, entry.bytes))
        .collect();
    listed.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        listed,
        [
            ("a.csv".into(), FileKind::Csv, 1),
            ("bad.jsonl".into(), FileKind::Payloads, 3),
            ("bad.pcap".into(), FileKind::Pcap, 15),
        ]
    );

    use RecordingError::{InvalidName, RecordingInvalid, RecordingNotFound};
    for (file, error) in [
        ("../outside.jsonl", InvalidName),
        ("/etc/hosts.jsonl", InvalidName),
        ("", InvalidName),
        ("notes.txt", InvalidName),
        ("a.jsonl.info", InvalidName),
        ("link.jsonl", RecordingNotFound),
        ("dir.pcap", RecordingNotFound),
        ("missing.pcap", RecordingNotFound),
        ("a.csv", RecordingNotFound),
        ("bad.jsonl", RecordingInvalid),
        ("bad.pcap", RecordingInvalid),
    ] {
        let exported = export(&folder.1, file, ExportFormat::Csv);
        assert_eq!(exported, Err(error), "{file}");
    }
    let files = fs::read_dir(folder.1.path()).unwrap().count();
    assert_eq!(files, 7, "a refused export leaves no file");
}

fn fixture(folder: &TempFolder, name: &str) {
    fs::create_dir_all(folder.1.path()).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    fs::copy(path.join(name), folder.path(name)).unwrap();
}

const PAYLOADS_HEADER: &str =
    r#"{"format":"olkiv-trace-udp-payloads","schemaVersion":1,"note":""}"#;

#[test]
fn csv_has_the_decoded_values_and_no_formula() {
    let folder = TempFolder::new();
    fs::create_dir(folder.1.path()).unwrap();
    let hex: String = CAMERA_7.iter().map(|byte| format!("{byte:02X}")).collect();
    // A recording from elsewhere may hold any text.
    let line = |seq: u64, point: &str, payload: &str| {
        json!({
            "seq": seq,
            "atMs": 1.5,
            "unixMicros": 1_700_000_000_000_001_u64,
            "flow": {
                "capturePoint": point,
                "src": "2.0.0.20:50000",
                "dst": { "address": null, "port": 45127 },
            },
            "payloadHex": payload,
        })
    };
    let text = format!(
        "{PAYLOADS_HEADER}\n{}\n{}\n",
        line(1, "direct_udp:en7", &hex),
        line(2, "=HYPERLINK(\"http://x\",\"y\")", "1E10"),
    );
    fs::write(folder.path("a.jsonl"), text).unwrap();
    let exported = export(&folder.1, "a.jsonl", ExportFormat::Csv).unwrap();
    assert_eq!(exported.file, "a.csv");
    assert_eq!(exported.summary.packets, 2);
    let csv = folder.text("a.csv");
    let lines: Vec<_> = csv.split("\r\n").collect();
    assert_eq!(
        lines,
        [
            "number,time_utc,unix_micros,capture_point,source,source_port,destination,\
             destination_port,length,result,camera_id,pan_deg,tilt_deg,roll_deg,x_mm,y_mm,z_mm,\
             zoom_raw,focus_raw,payload_hex",
            &format!(
                "1,2023-11-14T22:13:20.000001Z,1700000000000001,direct_udp:en7,2.0.0.20,50000,\
                 unknown,45127,29,VALID_D1,7,90,-45.5,2.25,1234.5,-567.75,1500.125,0,0,0x{hex}"
            ),
            "2,2023-11-14T22:13:20.000001Z,1700000000000001,\
             \"'=HYPERLINK(\"\"http://x\"\",\"\"y\"\")\",2.0.0.20,50000,unknown,45127,2,\
             INVALID_LENGTH,,,,,,,,,,0x1E10",
            "",
        ]
    );
    // A second export does not replace the first one.
    let again = export(&folder.1, "a.jsonl", ExportFormat::Csv).unwrap();
    assert_eq!(again.file, "a-2.csv");
    assert_eq!(folder.text("a-2.csv"), csv);
}

#[test]
fn json_names_what_was_left_out_and_holds_the_session_data() {
    let folder = TempFolder::new();
    fixture(&folder, "issues.pcap");
    let read = |file: &str| serde_json::from_str::<Value>(&folder.text(file)).unwrap();
    let exported = export(&folder.1, "issues.pcap", ExportFormat::Json).unwrap();
    let json = read(&exported.file);
    assert_eq!(json["format"], "olkiv-trace-export");
    assert_eq!(json["recording"], "issues.pcap");
    assert_eq!(json["session"], Value::Null);
    assert_eq!(json["packets"].as_array().unwrap().len(), 1);
    assert_eq!(json["packets"][0]["number"], 1);
    assert_eq!(json["packets"][0]["payloadHex"], "6F6B");
    assert_eq!(json["packets"][0]["flow"]["dst"]["address"], "192.0.2.20");
    assert_eq!(
        json["packets"][0]["d1Error"],
        json!({ "code": "INVALID_LENGTH", "actual": 2 })
    );
    assert_eq!(
        json["summary"],
        json!({
            "packets": 1,
            "skippedFrames": {
                "fragmented": 2, "truncated": 2, "malformed": 4, "ipv6": 1, "otherProtocol": 2,
            },
            "incomplete": false,
        })
    );

    // An empty recording with session data. Old data under the same name is not reused.
    fs::write(folder.path("b.jsonl.info"), r#"{"old":true}"#).unwrap();
    let fake = FakeSession::new(None, vec![7]);
    let tap = fake.tap();
    tap.start(&folder.1, "b", DEFAULT_SIZE_LIMIT).unwrap();
    let recorded = tap.stop().unwrap();
    export(&folder.1, "b.jsonl", ExportFormat::Json).unwrap();
    assert_eq!(read("b.json")["session"], Value::Null);
    recorded.save_info(&json!({ "queueDrops": 3 })).unwrap();
    export(&folder.1, "b.jsonl", ExportFormat::Json).unwrap();
    assert_eq!(read("b-2.json")["session"], json!({ "queueDrops": 3 }));
    assert_eq!(read("b-2.json")["packets"], json!([]));
    assert_eq!(read("b-2.json")["summary"]["skippedFrames"], Value::Null);
}

#[test]
fn a_recording_cut_off_anywhere_is_exported_up_to_there() {
    let folder = TempFolder::new();
    fixture(&folder, "ethernet.pcap");
    let (session, _packets, sender) = udp_session();
    let tap = session.tap();
    tap.start(&folder.1, "udp", DEFAULT_SIZE_LIMIT).unwrap();
    send(&session, &sender, &[&CAMERA_7, b"hi"]);
    tap.stop().unwrap();
    for (name, header) in [
        ("ethernet.pcap", 24),
        (
            "udp.jsonl",
            folder.text("udp.jsonl").find('\n').unwrap() + 1,
        ),
    ] {
        let whole = fs::read(folder.path(name)).unwrap();
        let total = export(&folder.1, name, ExportFormat::Csv).unwrap().summary;
        assert!(!total.incomplete);
        let cut_name = format!("cut-{name}");
        for len in (0..whole.len()).step_by(7).chain([header, header + 1]) {
            fs::write(folder.path(&cut_name), &whole[..len]).unwrap();
            let exported = export(&folder.1, &cut_name, ExportFormat::Csv);
            if len < header {
                assert_eq!(exported, Err(RecordingError::RecordingInvalid), "{len}");
                continue;
            }
            let Exported { file, summary } = exported.unwrap();
            assert!(summary.packets < total.packets);
            let rows = folder.text(&file).lines().count() as u64 - 1;
            assert_eq!(rows, summary.packets);
            if len == header {
                assert!(!summary.incomplete);
            }
            if len == header + 1 {
                assert!(summary.incomplete);
            }
            fs::remove_file(folder.path(&file)).unwrap();
        }
    }
}

#[test]
fn a_paused_session_goes_on_in_the_same_recording() {
    let folder = TempFolder::new();
    let mut fake = FakeSession::new(Some(LinkType::Ethernet), vec![1; 20]);
    let tap = fake.tap();
    tap.start(&folder.1, "gap", DEFAULT_SIZE_LIMIT).unwrap();
    fake.deliver(2);
    let source = |link| Fake {
        link,
        wanted: Arc::new(AtomicUsize::new(3)),
        delivered: 0,
        payload: vec![2; 20],
        has_frame: false,
    };
    fake.session.pause();
    // Frames of another kind would make the file unreadable.
    let other = source(Some(LinkType::RawIp));
    assert!(fake.session.resume(other, DEFAULT_QUEUE_CAPACITY).is_err());
    let same = source(Some(LinkType::Ethernet));
    let _packets = fake.session.resume(same, DEFAULT_QUEUE_CAPACITY).unwrap();
    eventually("the second source is read", || {
        fake.session.stats().received_packets == 5
    });
    let status = tap.stop().unwrap().status;
    assert_eq!((status.records, status.missed), (5, 0));
    let read = PcapFile::open(&folder.path("gap.pcap")).unwrap();
    assert_eq!(read.map(Result::unwrap).count(), 5);
}

#[test]
fn csv_repeats_the_session_data_and_no_text_of_it_becomes_a_formula() {
    let folder = TempFolder::new();
    fs::create_dir(folder.1.path()).unwrap();
    let packet = json!({
        "seq": 1,
        "unixMicros": 0,
        "flow": {
            "capturePoint": "a",
            "src": "2.0.0.20:1",
            "dst": { "address": null, "port": 2 },
        },
        "payloadHex": "00",
    });
    let text = format!("{PAYLOADS_HEADER}\n{packet}\n{packet}\n");
    fs::write(folder.path("a.jsonl"), text).unwrap();
    let info = json!({
        "stats": { "receivedPackets": 5, "queueDrops": -1 },
        "relay": {
            "state": "=1+1",
            "path": { "sender": "a,b", "destination": ["2.0.0.5"] },
            "sent": 3,
        },
    });
    fs::write(folder.path("a.jsonl.info"), info.to_string()).unwrap();
    export(&folder.1, "a.jsonl", ExportFormat::Csv).unwrap();
    let csv = folder.text("a.csv");
    let lines: Vec<_> = csv.split("\r\n").collect();
    assert!(lines[0].ends_with(
        ",payload_hex,session_received,session_queue_drops,session_valid_d1,\
         session_checksum_errors,session_other_udp,relay_state,relay_sender,relay_listen,\
         relay_source,relay_source_port,relay_destination,relay_local_tx,relay_send_errors,\
         relay_filtered_senders,relay_queue_drops"
    ));
    for row in &lines[1..3] {
        assert!(
            row.ends_with(",0x00,5,'-1,,,,'=1+1,\"a,b\",,,,,3,,,"),
            "{row}"
        );
    }
}
