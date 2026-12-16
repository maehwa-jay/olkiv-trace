//! Passive capture through the libpcap that ships with macOS, and reading of capture files.
//!
//! A capture sees only the frames that reach the chosen interface. An ordinary switch does
//! not deliver traffic between two other hosts, and promiscuous mode does not change that.

use std::ffi::{CStr, CString, c_char, c_int, c_uint};
use std::fs::{self, File};
use std::marker::PhantomData;
use std::net::SocketAddrV4;
use std::os::fd::IntoRawFd;
use std::path::Path;
use std::ptr::{self, NonNull};
use std::time::{Duration, UNIX_EPOCH};

use serde::Serialize;
use trace_core::metrics::{Destination, FlowKey};

use crate::filter::check_words;
use crate::frame::{Datagram, FrameIssue, LinkType, RawFrame, SkippedFrames, parse_frame};
use crate::session::{Arrival, PacketClock, Source};
use crate::udp::interface_index;
use crate::{CaptureError, as_hex};

/// Upper bound on how long a stop request waits on a silent interface.
const READ_TIMEOUT_MS: c_int = 100;
/// The libpcap maximum. No frame on a supported link is larger.
pub(crate) const SNAPLEN: c_int = 262_144;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcapConfig {
    /// BSD name.
    pub interface: String,
    /// BPF expression. Without one, every frame is read and the ones that are not UDP
    /// are counted. `udp` alone does not match VLAN-tagged frames.
    pub filter: Option<String>,
    /// Also ask for frames addressed to other hosts, as on a mirror port.
    pub promiscuous: bool,
}

/// A live capture on one interface.
pub struct PcapSource {
    handle: Handle,
    link: LinkType,
    interface: String,
    skipped: SkippedFrames,
    last: LastFrame,
}

/// A copy of the frame read last, because libpcap reuses its own buffer.
#[derive(Default)]
struct LastFrame {
    /// False when the last read returned no frame.
    present: bool,
    unix_micros: u64,
    wire_len: usize,
    bytes: Vec<u8>,
}

impl PcapSource {
    pub fn open(config: &PcapConfig) -> Result<Self, CaptureError> {
        if let Some(filter) = &config.filter {
            check_words(filter)?;
        }
        // Without permission libpcap reports only that, even for an unknown name.
        interface_index(&config.interface)?;
        let handle = Handle::live(&config.interface, config.promiscuous)?;
        let link = handle.link_type()?;
        if let Some(filter) = &config.filter {
            handle.set_filter(filter)?;
        }
        Ok(Self {
            handle,
            link,
            interface: config.interface.clone(),
            skipped: SkippedFrames::default(),
            last: LastFrame::default(),
        })
    }

    pub fn link_type(&self) -> LinkType {
        self.link
    }
}

impl Source for PcapSource {
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
        self.last.present = false;
        let frame = match self.handle.next_frame() {
            Ok(Next::Frame(frame)) => frame,
            Ok(Next::Timeout) => return Ok(None),
            Ok(Next::End) => {
                return Err(CaptureError::PcapFailed {
                    detail: "the capture ended".into(),
                });
            }
            Err(detail) => {
                // Unplugging an adapter shows up as a read error.
                interface_index(&self.interface)?;
                return Err(CaptureError::PcapFailed { detail });
            }
        };
        self.last.present = true;
        self.last.unix_micros = frame.unix_micros;
        self.last.wire_len = frame.wire_len;
        self.last.bytes.clear();
        self.last.bytes.extend_from_slice(frame.bytes);
        match parse_frame(self.link, frame.bytes, frame.wire_len) {
            Ok(datagram) => Ok(Some(Arrival {
                flow: FlowKey {
                    capture_point: format!("pcap:{}", self.interface),
                    src: datagram.src,
                    dst: Destination {
                        address: Some(*datagram.dst.ip()),
                        port: datagram.dst.port(),
                    },
                },
                payload: datagram.payload.to_vec(),
                captured: Some(UNIX_EPOCH + Duration::from_micros(frame.unix_micros)),
            })),
            Err(issue) => {
                self.skipped.add(issue);
                Ok(None)
            }
        }
    }

    fn kernel_drops(&self) -> Option<u64> {
        self.handle.drops()
    }

    fn skipped_frames(&self) -> Option<SkippedFrames> {
        Some(self.skipped)
    }

    fn frame_link(&self) -> Option<LinkType> {
        Some(self.link)
    }

    fn snaplen(&self) -> Option<u32> {
        Some(SNAPLEN as u32)
    }

    fn clock(&self) -> PacketClock {
        PacketClock::Kernel
    }

    fn last_frame(&self) -> Option<RawFrame<'_>> {
        self.last.present.then_some(RawFrame {
            unix_micros: self.last.unix_micros,
            wire_len: self.last.wire_len,
            bytes: &self.last.bytes,
        })
    }
}

/// Reads a pcap or pcapng file at the caller's pace, so nothing is dropped.
pub struct PcapFile {
    handle: Handle,
    link: LinkType,
    number: u64,
    ended: bool,
}

/// One frame of a file. Exactly one of `datagram` and `issue` is set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRecord {
    /// Position in the file, from 1.
    pub number: u64,
    /// The time stored in the file.
    pub unix_micros: u64,
    pub captured_len: usize,
    pub wire_len: usize,
    pub datagram: Option<FileDatagram>,
    pub issue: Option<FrameIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDatagram {
    pub src: SocketAddrV4,
    pub dst: SocketAddrV4,
    #[serde(rename = "payloadHex", serialize_with = "as_hex")]
    pub payload: Vec<u8>,
}

impl From<Datagram<'_>> for FileDatagram {
    fn from(datagram: Datagram<'_>) -> Self {
        Self {
            src: datagram.src,
            dst: datagram.dst,
            payload: datagram.payload.to_vec(),
        }
    }
}

impl PcapFile {
    pub fn open(path: &Path) -> Result<Self, CaptureError> {
        let handle = Handle::file(path)?;
        Ok(Self {
            link: handle.link_type()?,
            handle,
            number: 0,
            ended: false,
        })
    }

    pub fn link_type(&self) -> LinkType {
        self.link
    }
}

impl Iterator for PcapFile {
    type Item = Result<FileRecord, CaptureError>;

    /// An error, for example where the file is cut off, is the last item.
    fn next(&mut self) -> Option<Self::Item> {
        if self.ended {
            return None;
        }
        let frame = match self.handle.next_frame() {
            Ok(Next::Frame(frame)) => frame,
            Ok(Next::End | Next::Timeout) => {
                self.ended = true;
                return None;
            }
            Err(detail) => {
                self.ended = true;
                return Some(Err(CaptureError::FileInvalid { detail }));
            }
        };
        self.number += 1;
        let parsed = parse_frame(self.link, frame.bytes, frame.wire_len);
        Some(Ok(FileRecord {
            number: self.number,
            unix_micros: frame.unix_micros,
            captured_len: frame.bytes.len(),
            wire_len: frame.wire_len,
            issue: parsed.err(),
            datagram: parsed.ok().map(FileDatagram::from),
        }))
    }
}

enum Next<'a> {
    Frame(RawFrame<'a>),
    Timeout,
    End,
}

/// An owned `pcap_t`.
pub(crate) struct Handle(NonNull<PcapT>);

// SAFETY: libpcap ties no state to a thread, and the handle is never shared.
unsafe impl Send for Handle {}

impl Handle {
    /// For compiling filters only.
    pub(crate) fn for_compiling(link: LinkType) -> Result<Self, CaptureError> {
        // SAFETY: plain values; null means that memory ran out.
        NonNull::new(unsafe { pcap_open_dead(link.dlt(), SNAPLEN) })
            .map(Self)
            .ok_or_else(|| CaptureError::PcapFailed {
                detail: "out of memory".into(),
            })
    }

    fn live(interface: &str, promiscuous: bool) -> Result<Self, CaptureError> {
        let name = CString::new(interface).map_err(|_| CaptureError::InterfaceNotFound {
            name: interface.into(),
        })?;
        let mut error = ErrorBuffer::new();
        // SAFETY: the name is NUL-terminated and the buffer has PCAP_ERRBUF_SIZE bytes.
        let handle = NonNull::new(unsafe { pcap_create(name.as_ptr(), error.as_mut_ptr()) })
            .map(Self)
            .ok_or_else(|| CaptureError::PcapFailed {
                detail: error.text(),
            })?;
        // SAFETY: the handle is open and not yet active, so the setters cannot fail.
        let status = unsafe {
            let pcap = handle.0.as_ptr();
            pcap_set_snaplen(pcap, SNAPLEN);
            pcap_set_promisc(pcap, promiscuous.into());
            pcap_set_timeout(pcap, READ_TIMEOUT_MS);
            pcap_activate(pcap)
        };
        match status {
            // Positive values are warnings; the capture runs.
            0.. => Ok(handle),
            PCAP_ERROR_PERM_DENIED | PCAP_ERROR_PROMISC_PERM_DENIED => {
                Err(CaptureError::PermissionDenied)
            }
            PCAP_ERROR_NO_SUCH_DEVICE => Err(CaptureError::InterfaceNotFound {
                name: interface.into(),
            }),
            PCAP_ERROR_IFACE_NOT_UP => Err(CaptureError::InterfaceDown {
                name: interface.into(),
            }),
            _ => Err(CaptureError::PcapFailed {
                detail: handle.error(),
            }),
        }
    }

    fn file(path: &Path) -> Result<Self, CaptureError> {
        let unreadable = |error: std::io::Error| CaptureError::FileUnreadable {
            os_error: error.raw_os_error(),
        };
        // Opening a pipe would wait for a writer.
        if !fs::metadata(path).map_err(unreadable)?.is_file() {
            return Err(CaptureError::FileUnreadable { os_error: None });
        }
        let fd = File::open(path).map_err(unreadable)?.into_raw_fd();
        // SAFETY: the descriptor is open and owned here. fdopen takes it on success.
        let stream = unsafe { libc::fdopen(fd, c"r".as_ptr()) };
        if stream.is_null() {
            let error = std::io::Error::last_os_error();
            // SAFETY: fdopen failed, so the descriptor is still owned here.
            unsafe { libc::close(fd) };
            return Err(unreadable(error));
        }
        let mut error = ErrorBuffer::new();
        // SAFETY: the stream is open and the buffer has PCAP_ERRBUF_SIZE bytes. On success
        // the handle owns the stream, otherwise it is closed here.
        NonNull::new(unsafe { pcap_fopen_offline(stream, error.as_mut_ptr()) })
            .map(Self)
            .ok_or_else(|| {
                unsafe { libc::fclose(stream) };
                CaptureError::FileInvalid {
                    detail: error.text(),
                }
            })
    }

    fn link_type(&self) -> Result<LinkType, CaptureError> {
        // SAFETY: the handle is open and active.
        let dlt = unsafe { pcap_datalink(self.0.as_ptr()) };
        LinkType::from_dlt(dlt).ok_or(CaptureError::UnsupportedLinkType { link_type: dlt })
    }

    pub(crate) fn compile(&self, filter: &str) -> Result<Program, CaptureError> {
        let invalid = |detail| CaptureError::FilterInvalid { detail };
        let text = CString::new(filter).map_err(|_| invalid("NUL character".into()))?;
        let mut program = Program(BpfProgram {
            len: 0,
            instructions: ptr::null_mut(),
        });
        // SAFETY: all pointers are valid for the call. `Program` frees the result.
        let status = unsafe {
            pcap_compile(
                self.0.as_ptr(),
                &raw mut program.0,
                text.as_ptr(),
                1,
                PCAP_NETMASK_UNKNOWN,
            )
        };
        if status == 0 {
            Ok(program)
        } else {
            Err(invalid(self.error()))
        }
    }

    fn set_filter(&self, filter: &str) -> Result<(), CaptureError> {
        let mut program = self.compile(filter)?;
        // SAFETY: the handle is active, and libpcap copies the program.
        if unsafe { pcap_setfilter(self.0.as_ptr(), &raw mut program.0) } == 0 {
            Ok(())
        } else {
            Err(CaptureError::PcapFailed {
                detail: self.error(),
            })
        }
    }

    /// An error is the text from libpcap.
    fn next_frame(&mut self) -> Result<Next<'_>, String> {
        let mut header: *const PacketHeader = ptr::null();
        let mut data: *const u8 = ptr::null();
        // SAFETY: the handle is active and both results are valid places to write to.
        let status = unsafe { pcap_next_ex(self.0.as_ptr(), &raw mut header, &raw mut data) };
        match status {
            1 => {
                // SAFETY: on success both point to libpcap memory that stays valid until
                // the next read, which needs `&mut self`. `data` holds `captured` bytes.
                let (header, bytes) = unsafe {
                    let header = &*header;
                    let bytes = if header.captured == 0 {
                        &[]
                    } else {
                        std::slice::from_raw_parts(data, header.captured as usize)
                    };
                    (header, bytes)
                };
                Ok(Next::Frame(RawFrame {
                    unix_micros: unix_micros(&header.time),
                    wire_len: header.on_wire as usize,
                    bytes,
                }))
            }
            0 => Ok(Next::Timeout),
            PCAP_ERROR_BREAK => Ok(Next::End),
            _ => Err(self.error()),
        }
    }

    /// Frames dropped because the kernel buffer was full.
    fn drops(&self) -> Option<u64> {
        let mut stats = PcapStat::default();
        // SAFETY: the handle is active and `stats` has the layout of `struct pcap_stat`.
        let status = unsafe { pcap_stats(self.0.as_ptr(), &raw mut stats) };
        (status == 0).then(|| u64::from(stats.dropped) + u64::from(stats.interface_dropped))
    }

    fn error(&self) -> String {
        // SAFETY: the handle is open, and its error text is NUL-terminated.
        unsafe { CStr::from_ptr(pcap_geterr(self.0.as_ptr())) }
            .to_string_lossy()
            .into_owned()
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is open and is not used again.
        unsafe { pcap_close(self.0.as_ptr()) };
    }
}

pub(crate) struct Program(BpfProgram);

impl Drop for Program {
    fn drop(&mut self) {
        // SAFETY: either still empty or filled by pcap_compile; both are valid to free.
        unsafe { pcap_freecode(&raw mut self.0) };
    }
}

/// A file may hold any value, so nothing here can overflow.
fn unix_micros(time: &libc::timeval) -> u64 {
    let seconds = u64::try_from(time.tv_sec).unwrap_or(0);
    let micros = u64::try_from(time.tv_usec).unwrap_or(0);
    seconds.saturating_mul(1_000_000).saturating_add(micros)
}

struct ErrorBuffer([c_char; PCAP_ERRBUF_SIZE]);

impl ErrorBuffer {
    fn new() -> Self {
        Self([0; PCAP_ERRBUF_SIZE])
    }

    fn as_mut_ptr(&mut self) -> *mut c_char {
        self.0.as_mut_ptr()
    }

    fn text(&self) -> String {
        // SAFETY: libpcap leaves a NUL-terminated text, and the buffer starts as zeros.
        unsafe { CStr::from_ptr(self.0.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }
}

// The parts of <pcap/pcap.h> used here.

const PCAP_ERRBUF_SIZE: usize = 256;
const PCAP_NETMASK_UNKNOWN: u32 = 0xFFFF_FFFF;
const PCAP_ERROR_BREAK: c_int = -2;
const PCAP_ERROR_NO_SUCH_DEVICE: c_int = -5;
const PCAP_ERROR_PERM_DENIED: c_int = -8;
const PCAP_ERROR_IFACE_NOT_UP: c_int = -9;
const PCAP_ERROR_PROMISC_PERM_DENIED: c_int = -11;

#[repr(C)]
struct PcapT {
    _opaque: [u8; 0],
    _not_send_or_sync: PhantomData<*mut u8>,
}

/// Apple appends a comment field. Only libpcap allocates this, so it is left out.
#[repr(C)]
struct PacketHeader {
    time: libc::timeval,
    captured: u32,
    on_wire: u32,
}

#[repr(C)]
#[derive(Default)]
struct PcapStat {
    received: c_uint,
    dropped: c_uint,
    interface_dropped: c_uint,
}

#[repr(C)]
struct BpfProgram {
    len: c_uint,
    instructions: *mut libc::c_void,
}

#[link(name = "pcap")]
unsafe extern "C" {
    fn pcap_create(source: *const c_char, error: *mut c_char) -> *mut PcapT;
    fn pcap_open_dead(link_type: c_int, snaplen: c_int) -> *mut PcapT;
    fn pcap_fopen_offline(stream: *mut libc::FILE, error: *mut c_char) -> *mut PcapT;
    fn pcap_set_snaplen(pcap: *mut PcapT, snaplen: c_int) -> c_int;
    fn pcap_set_promisc(pcap: *mut PcapT, promiscuous: c_int) -> c_int;
    fn pcap_set_timeout(pcap: *mut PcapT, milliseconds: c_int) -> c_int;
    fn pcap_activate(pcap: *mut PcapT) -> c_int;
    fn pcap_datalink(pcap: *mut PcapT) -> c_int;
    fn pcap_compile(
        pcap: *mut PcapT,
        program: *mut BpfProgram,
        filter: *const c_char,
        optimize: c_int,
        netmask: u32,
    ) -> c_int;
    fn pcap_setfilter(pcap: *mut PcapT, program: *mut BpfProgram) -> c_int;
    fn pcap_freecode(program: *mut BpfProgram);
    fn pcap_next_ex(
        pcap: *mut PcapT,
        header: *mut *const PacketHeader,
        data: *mut *const u8,
    ) -> c_int;
    fn pcap_stats(pcap: *mut PcapT, stats: *mut PcapStat) -> c_int;
    fn pcap_geterr(pcap: *mut PcapT) -> *const c_char;
    fn pcap_close(pcap: *mut PcapT);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::folder::Folder;
    use crate::record::{DEFAULT_SIZE_LIMIT, RecordingState};
    use crate::session::{DEFAULT_QUEUE_CAPACITY, Session, SourceFacts};

    /// The live source, reading a fixture because a live capture needs root here.
    fn live_source(fixture: &str) -> PcapSource {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let handle = Handle::file(&fixtures.join(fixture)).unwrap();
        PcapSource {
            link: handle.link_type().unwrap(),
            handle,
            interface: "lo0".into(),
            skipped: SkippedFrames::default(),
            last: LastFrame::default(),
        }
    }

    /// Reads nothing until the recording runs.
    struct Waiting(PcapSource, Arc<AtomicBool>);

    impl Source for Waiting {
        fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
            if !self.1.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
                return Ok(None);
            }
            self.0.receive()
        }

        fn kernel_drops(&self) -> Option<u64> {
            None
        }

        fn frame_link(&self) -> Option<LinkType> {
            self.0.frame_link()
        }

        fn last_frame(&self) -> Option<RawFrame<'_>> {
            self.0.last_frame()
        }
    }

    /// Boxed, as the app uses every source.
    #[test]
    fn a_session_tells_how_its_source_sees_the_traffic() {
        for (fixture, link) in [
            ("ethernet.pcap", LinkType::Ethernet),
            ("loopback.pcap", LinkType::Loopback),
            ("raw_ip.pcap", LinkType::RawIp),
        ] {
            let source: Box<dyn Source> = Box::new(live_source(fixture));
            let (session, _packets) = Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap();
            let expected = SourceFacts {
                link_type: Some(link),
                snaplen: Some(262_144),
                clock: PacketClock::Kernel,
            };
            assert_eq!(session.facts(), expected, "{fixture}");
        }
    }

    /// Time, size on the wire and bytes of every frame.
    fn frames(path: &Path) -> Vec<(u64, usize, Vec<u8>)> {
        let mut handle = Handle::file(path).unwrap();
        let mut frames = Vec::new();
        while let Ok(Next::Frame(frame)) = handle.next_frame() {
            frames.push((frame.unix_micros, frame.wire_len, frame.bytes.to_vec()));
        }
        frames
    }

    #[test]
    fn a_recording_holds_every_captured_frame_unchanged() {
        let dir = std::env::temp_dir().join(format!("olkiv-trace-pcap-{}", std::process::id()));
        let folder = Folder::new(dir.clone());
        for fixture in [
            "ethernet.pcap",
            "vlan.pcap",
            "issues.pcap",
            "loopback.pcap",
            "loop_big_endian.pcap",
            "raw_ip.pcap",
        ] {
            let original = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(fixture);
            let ready = Arc::new(AtomicBool::new(false));
            let source = Waiting(live_source(fixture), Arc::clone(&ready));
            let (mut session, packets) = Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap();
            let name = fixture.strip_suffix(".pcap").unwrap();
            let tap = session.tap();
            tap.start(&folder, name, DEFAULT_SIZE_LIMIT).unwrap();
            ready.store(true, Ordering::SeqCst);
            // The session fails at the end of the fixture, which closes the queue.
            assert!(packets.iter().count() > 0);
            session.stop();
            let recorded = tap.stop().unwrap().status;
            assert_eq!(recorded.state, RecordingState::Stopped);
            assert_eq!((recorded.file.as_str(), recorded.missed), (fixture, 0));

            let copy = dir.join(fixture);
            assert_eq!(recorded.bytes, fs::metadata(&copy).unwrap().len());
            let expected = frames(&original);
            assert_eq!(frames(&copy), expected, "{fixture}");
            assert_eq!(recorded.records, expected.len() as u64);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_live_source_delivers_datagrams_and_counts_the_rest() {
        let mut source = live_source("issues.pcap");
        source.handle.set_filter("not arp").unwrap();
        let mut arrivals = Vec::new();
        let end = loop {
            match source.receive() {
                Ok(arrival) => arrivals.extend(arrival),
                Err(error) => break error,
            }
        };
        assert!(matches!(end, CaptureError::PcapFailed { .. }));
        assert_eq!(source.last_frame(), None, "no frame is recorded twice");
        assert_eq!(arrivals.len(), 1);
        assert_eq!(arrivals[0].payload, b"ok");
        assert_eq!(arrivals[0].flow.capture_point, "pcap:lo0");
        assert_eq!(arrivals[0].flow.src, "192.0.2.10:50000".parse().unwrap());
        assert_eq!(
            arrivals[0].flow.dst,
            Destination {
                address: Some("192.0.2.20".parse().unwrap()),
                port: 40001
            }
        );
        assert_eq!(
            arrivals[0].captured,
            Some(UNIX_EPOCH + Duration::from_micros(1_700_000_000_000_000))
        );
        // The filter removed the ARP frame, so only TCP is left as another protocol.
        assert_eq!(
            source.skipped_frames(),
            Some(SkippedFrames {
                fragmented: 2,
                truncated: 2,
                malformed: 4,
                ipv6: 1,
                other_protocol: 1,
            })
        );
        // A file has no kernel counter, which is unknown and not zero.
        assert_eq!(source.kernel_drops(), None);
    }

    #[test]
    fn times_from_a_file_cannot_overflow() {
        let time = |tv_sec, tv_usec| unix_micros(&libc::timeval { tv_sec, tv_usec });
        assert_eq!(time(1, 5), 1_000_005);
        assert_eq!(time(-1, -1), 0);
        assert_eq!(time(i64::MAX, i32::MAX), u64::MAX);
    }
}
