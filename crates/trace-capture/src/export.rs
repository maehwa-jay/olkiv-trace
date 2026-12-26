//! Turns a finished recording into CSV or JSON. The recording itself is only read.
//!
//! Packets are decoded again from the recorded bytes, one at a time, so the size of a
//! recording does not matter for the memory.
//!
//! A diagnosis is saved to the same folder, with the observations that it rests on.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use trace_core::AppInfo;
use trace_core::diagnosis::{Diagnosis, Observations, Stage, diagnose};
use trace_core::events::EventLog;
use trace_core::freed::{D1Error, D1Frame, decode_d1};
use trace_core::metrics::{Destination, FlowKey};
use trace_core::storage::StorageError;

use crate::folder::{FileKind, Folder, RecordingError, info_path, is_locked};
use crate::frame::SkippedFrames;
use crate::pcap::PcapFile;
use crate::record::{PAYLOADS_FORMAT, PAYLOADS_VERSION, PayloadsHeader};
use crate::session::unix_micros;
use crate::{CaptureError, as_hex};

pub const EXPORT_FORMAT: &str = "olkiv-trace-export";
pub const EXPORT_VERSION: u64 = 1;
pub const DIAGNOSIS_FORMAT: &str = "olkiv-trace-diagnosis";
/// 2 adds the event log. Version 1 is still read.
pub const DIAGNOSIS_VERSION: u64 = 2;

/// The largest UDP payload in hex, with room for the other fields.
const MAX_LINE_BYTES: u64 = 2 * 65_535 + 1_024;
const MAX_INFO_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExportFormat {
    Csv,
    Json,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    /// Name of the new file in the same folder.
    pub file: String,
    #[serde(flatten)]
    pub summary: ExportSummary,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary {
    pub packets: u64,
    /// Frames of the recording without a usable UDP datagram. They are not exported.
    /// `None` for a recording without frames.
    pub skipped_frames: Option<SkippedFrames>,
    /// The recording is damaged or cut off, for example by a crash. The export ends there.
    pub incomplete: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportedPacket {
    /// Number of the frame in the file, or of the packet in its session.
    number: u64,
    time_utc: String,
    unix_micros: u64,
    flow: FlowKey,
    #[serde(rename = "payloadHex", serialize_with = "as_hex")]
    payload: Vec<u8>,
    d1: Option<D1Frame>,
    d1_error: Option<D1Error>,
}

/// Writes `<name>.csv` or `<name>.json` next to the recording, with a number in the name
/// when that is taken. A failed export leaves no file.
pub fn export(
    folder: &Folder,
    recording: &str,
    format: ExportFormat,
) -> Result<Exported, RecordingError> {
    let (_, kind, path) = folder.find(recording)?;
    if !kind.is_recording() {
        return Err(RecordingError::RecordingNotFound);
    }
    if is_locked(&path) {
        return Err(RecordingError::StillRecording);
    }
    let mut packets = Packets::open(&path, kind)?;
    let target_kind = match format {
        ExportFormat::Csv => FileKind::Csv,
        ExportFormat::Json => FileKind::Json,
    };
    let stem = recording
        .rsplit_once('.')
        .map_or(recording, |(stem, _)| stem);
    let (file, target, output) = create_free(folder, stem, target_kind)?;
    let mut output = BufWriter::new(output);
    let written = match format {
        ExportFormat::Csv => write_csv(&mut output, &mut packets, &path),
        ExportFormat::Json => write_json(&mut output, &mut packets, recording, &path),
    }
    .and_then(|()| output.flush())
    .and_then(|()| output.get_ref().sync_all());
    if let Err(error) = written {
        let _ = fs::remove_file(target);
        return Err(error.into());
    }
    Ok(Exported {
        file,
        summary: packets.summary,
    })
}

/// Judges the observations and writes them with the result to `<name>.json`, with a number in
/// the name when that is taken. Returns the name of the file. A failure leaves no file.
pub fn save_diagnosis(
    folder: &Folder,
    name: &str,
    observations: &Observations,
    events: &EventLog,
) -> Result<String, RecordingError> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Saved<'a> {
        format: &'static str,
        schema_version: u64,
        app: AppInfo,
        time_utc: String,
        unix_micros: u64,
        observations: &'a Observations,
        diagnosis: Diagnosis,
        events: &'a EventLog,
    }
    events.check().map_err(|_| RecordingError::InvalidEvents)?;
    let unix_micros = unix_micros(SystemTime::now());
    let saved = Saved {
        format: DIAGNOSIS_FORMAT,
        schema_version: DIAGNOSIS_VERSION,
        app: AppInfo::current(),
        time_utc: time_utc(unix_micros),
        unix_micros,
        observations,
        diagnosis: diagnose(observations),
        events,
    };
    save_value(folder, name, &saved)
}

/// The largest saved diagnosis that is read. A saved one is a few kilobytes.
pub const MAX_DIAGNOSIS_BYTES: u64 = 4 * 1024 * 1024;

/// A diagnosis as it was saved. It is not judged again by the present rules.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDiagnosis {
    pub file: String,
    pub schema_version: u64,
    /// Version of the TRACE that saved it.
    pub app_version: String,
    pub time_utc: String,
    pub unix_micros: u64,
    pub observations: Observations,
    pub diagnosis: Diagnosis,
    /// `None` in a file of version 1, which had no event log.
    pub events: Option<EventLog>,
}

/// Reads a diagnosis that TRACE saved in the folder. Changes nothing.
pub fn read_diagnosis(folder: &Folder, file: &str) -> Result<SavedDiagnosis, RecordingError> {
    #[derive(Deserialize)]
    struct StoredApp {
        version: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Stored {
        app: StoredApp,
        time_utc: String,
        unix_micros: u64,
        observations: Observations,
        diagnosis: Diagnosis,
        #[serde(default)]
        events: Option<EventLog>,
    }

    let (file, kind, path) = folder.find(file)?;
    if kind != FileKind::Json {
        return Err(RecordingError::NotADiagnosis);
    }
    let mut bytes = Vec::new();
    File::open(&path)?
        .take(MAX_DIAGNOSIS_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_DIAGNOSIS_BYTES {
        return Err(RecordingError::FileTooLarge {
            max_bytes: MAX_DIAGNOSIS_BYTES,
        });
    }
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        return Err(if crate::folder::starts_as_diagnosis(&path) {
            RecordingError::DiagnosisDamaged
        } else {
            RecordingError::NotADiagnosis
        });
    };
    if value.get("format").and_then(Value::as_str) != Some(DIAGNOSIS_FORMAT) {
        return Err(RecordingError::NotADiagnosis);
    }
    let schema_version = match value.get("schemaVersion").and_then(Value::as_u64) {
        Some(version @ 1..=DIAGNOSIS_VERSION) => version,
        Some(found) => return Err(RecordingError::UnsupportedDiagnosis { found }),
        None => return Err(RecordingError::DiagnosisDamaged),
    };
    let stored: Stored =
        serde_json::from_value(value).map_err(|_| RecordingError::DiagnosisDamaged)?;
    // The display relies on these, so a file that breaks them is not shown.
    let well_formed = stored
        .diagnosis
        .stages
        .iter()
        .zip(Stage::ALL)
        .all(|(report, stage)| report.stage == stage && !report.evidence.is_empty());
    let events_valid = match &stored.events {
        None => schema_version == 1,
        Some(events) => schema_version >= 2 && events.check().is_ok(),
    };
    if !well_formed || !events_valid {
        return Err(RecordingError::DiagnosisDamaged);
    }
    Ok(SavedDiagnosis {
        file,
        schema_version,
        app_version: stored.app.version,
        time_utc: stored.time_utc,
        unix_micros: stored.unix_micros,
        observations: stored.observations,
        diagnosis: stored.diagnosis,
        events: stored.events,
    })
}

/// [`save_json`] for a value that holds only what JSON can express.
pub fn save_value(
    folder: &Folder,
    name: &str,
    value: &impl Serialize,
) -> Result<String, RecordingError> {
    let mut json = serde_json::to_vec_pretty(value).expect("the value fits into JSON");
    json.push(b'\n');
    save_json(folder, name, &json)
}

/// Writes a finished document to `<name>.json`, with a number in the name when that is taken.
/// Returns the name of the file. A failure leaves no file.
pub fn save_json(folder: &Folder, name: &str, json: &[u8]) -> Result<String, RecordingError> {
    let (file, target, mut output) = create_free(folder, name, FileKind::Json)?;
    if let Err(error) = output.write_all(json).and_then(|()| output.sync_all()) {
        let _ = fs::remove_file(target);
        return Err(error.into());
    }
    Ok(file)
}

fn create_free(
    folder: &Folder,
    stem: &str,
    kind: FileKind,
) -> Result<(String, std::path::PathBuf, File), RecordingError> {
    let mut number = 1;
    loop {
        let name = match number {
            1 => stem.to_owned(),
            _ => format!("{stem}-{number}"),
        };
        match folder.create(&name, kind) {
            Err(RecordingError::NameTaken { .. }) => number += 1,
            created => return created,
        }
    }
}

enum Reader {
    Frames(PcapFile),
    Payloads(BufReader<File>),
}

struct Packets {
    reader: Reader,
    summary: ExportSummary,
}

impl Packets {
    fn open(path: &Path, kind: FileKind) -> Result<Self, RecordingError> {
        let mut summary = ExportSummary::default();
        let reader = if kind == FileKind::Pcap {
            summary.skipped_frames = Some(SkippedFrames::default());
            Reader::Frames(PcapFile::open(path).map_err(|error| match error {
                CaptureError::FileUnreadable { os_error } => {
                    RecordingError::Storage(StorageError::StorageFailed { os_error })
                }
                _ => RecordingError::RecordingInvalid,
            })?)
        } else {
            let mut lines = BufReader::new(File::open(path)?);
            let header = read_line(&mut lines)?
                .and_then(|line| serde_json::from_slice::<PayloadsHeader>(&line).ok());
            match header {
                Some(PayloadsHeader {
                    format,
                    schema_version: PAYLOADS_VERSION,
                    ..
                }) if format == PAYLOADS_FORMAT => {}
                _ => return Err(RecordingError::RecordingInvalid),
            }
            Reader::Payloads(lines)
        };
        Ok(Self { reader, summary })
    }

    /// `None` at the end, and where the recording is damaged.
    fn next(&mut self) -> io::Result<Option<ExportedPacket>> {
        let (number, unix_micros, flow, payload) = match &mut self.reader {
            Reader::Frames(frames) => loop {
                let record = match frames.next() {
                    None => return Ok(None),
                    Some(Err(_)) => {
                        self.summary.incomplete = true;
                        return Ok(None);
                    }
                    Some(Ok(record)) => record,
                };
                if let (Some(issue), Some(skipped)) =
                    (record.issue, &mut self.summary.skipped_frames)
                {
                    skipped.add(issue);
                }
                if let Some(datagram) = record.datagram {
                    let flow = FlowKey {
                        // The file does not name the interface.
                        capture_point: "pcap".into(),
                        src: datagram.src,
                        dst: Destination {
                            address: Some(*datagram.dst.ip()),
                            port: datagram.dst.port(),
                        },
                    };
                    break (record.number, record.unix_micros, flow, datagram.payload);
                }
            },
            Reader::Payloads(lines) => {
                if lines.fill_buf()?.is_empty() {
                    return Ok(None);
                }
                match read_line(lines)?.and_then(|line| parse_packet(&line)) {
                    Some(packet) => packet,
                    None => {
                        self.summary.incomplete = true;
                        return Ok(None);
                    }
                }
            }
        };
        self.summary.packets += 1;
        let decoded = decode_d1(&payload);
        Ok(Some(ExportedPacket {
            number,
            time_utc: time_utc(unix_micros),
            unix_micros,
            flow,
            d1: decoded.as_ref().ok().cloned(),
            d1_error: decoded.err(),
            payload,
        }))
    }
}

/// `None` when no complete line of a possible length follows.
fn read_line(lines: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    lines.take(MAX_LINE_BYTES).read_until(b'\n', &mut line)?;
    Ok((line.pop() == Some(b'\n')).then_some(line))
}

fn parse_packet(line: &[u8]) -> Option<(u64, u64, FlowKey, Vec<u8>)> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Line {
        seq: u64,
        unix_micros: u64,
        flow: FlowKey,
        payload_hex: String,
    }
    let line: Line = serde_json::from_slice(line).ok()?;
    let (pairs, []) = line.payload_hex.as_bytes().as_chunks::<2>() else {
        return None;
    };
    let digit = |byte: u8| char::from(byte).to_digit(16).map(|digit| digit as u8);
    let payload = pairs
        .iter()
        .map(|[high, low]| Some(digit(*high)? << 4 | digit(*low)?))
        .collect::<Option<_>>()?;
    Some((line.seq, line.unix_micros, line.flow, payload))
}

const CSV_HEADER: &str = "number,time_utc,unix_micros,capture_point,source,source_port,\
destination,destination_port,length,result,camera_id,pan_deg,tilt_deg,roll_deg,x_mm,y_mm,z_mm,\
zoom_raw,focus_raw,payload_hex";

/// Columns about the whole session and its relay, and where the session data has them. A
/// CSV file has only one table, so every row repeats them. They are left out when the
/// recording has no session data. An empty cell means unknown, or that no relay ran.
const CSV_SESSION: [(&str, &str); 15] = [
    ("session_received", "/stats/receivedPackets"),
    ("session_queue_drops", "/stats/queueDrops"),
    ("session_valid_d1", "/metrics/reception/validPackets"),
    (
        "session_checksum_errors",
        "/metrics/reception/checksumErrors",
    ),
    ("session_other_udp", "/metrics/reception/otherPackets"),
    ("relay_state", "/relay/state"),
    ("relay_sender", "/relay/path/sender"),
    ("relay_listen", "/relay/path/listen"),
    ("relay_source", "/relay/path/source"),
    ("relay_source_port", "/relay/sourcePort"),
    ("relay_destination", "/relay/path/destination"),
    // Accepted by macOS for sending. Never a receipt of the destination.
    ("relay_local_tx", "/relay/sent"),
    ("relay_send_errors", "/relay/sendErrors"),
    ("relay_filtered_senders", "/relay/filtered"),
    ("relay_queue_drops", "/relay/queueDrops"),
];

/// The ends of the heading and of every row.
fn csv_session(info: &Value) -> (String, String) {
    let (mut names, mut cells) = (String::new(), String::new());
    if info.is_null() {
        return (names, cells);
    }
    for (name, pointer) in CSV_SESSION {
        let cell = match info.pointer(pointer) {
            Some(Value::String(text)) => csv_text(text),
            Some(Value::Number(number)) => csv_text(&number.to_string()),
            _ => String::new(),
        };
        let _ = write!(names, ",{name}");
        let _ = write!(cells, ",{cell}");
    }
    (names, cells)
}

fn write_csv(output: &mut impl Write, packets: &mut Packets, path: &Path) -> io::Result<()> {
    let (session_names, session_cells) = csv_session(&read_info(path));
    write!(output, "{CSV_HEADER}{session_names}\r\n")?;
    while let Some(packet) = packets.next()? {
        let FlowKey {
            capture_point,
            src,
            dst,
        } = &packet.flow;
        write!(
            output,
            "{},{},{},{},{},{},{},{},{},{},",
            packet.number,
            packet.time_utc,
            packet.unix_micros,
            csv_text(capture_point),
            src.ip(),
            src.port(),
            dst.address
                .map_or_else(|| "unknown".into(), |address| address.to_string()),
            dst.port,
            packet.payload.len(),
            match packet.d1_error {
                None => "VALID_D1",
                Some(D1Error::InvalidLength { .. }) => "INVALID_LENGTH",
                Some(D1Error::InvalidHeader { .. }) => "INVALID_HEADER",
                Some(D1Error::ChecksumMismatch { .. }) => "CHECKSUM_MISMATCH",
            },
        )?;
        match &packet.d1 {
            Some(d1) => write!(
                output,
                "{},{},{},{},{},{},{},{},{}",
                d1.camera_id,
                d1.pan_deg,
                d1.tilt_deg,
                d1.roll_deg,
                d1.x_mm,
                d1.y_mm,
                d1.z_mm,
                d1.zoom_raw,
                d1.focus_raw
            )?,
            None => output.write_all(b",,,,,,,,")?,
        }
        // Without 0x a spreadsheet would read `10` or `1E10` as a number.
        let mut hex = String::with_capacity(2 + 2 * packet.payload.len());
        for byte in &packet.payload {
            let _ = write!(hex, "{byte:02X}");
        }
        write!(output, ",0x{hex}{session_cells}\r\n")?;
    }
    Ok(())
}

/// For text that did not originate here. A spreadsheet would run a cell that starts like a
/// formula, so such a cell gets an apostrophe, which marks it as text.
fn csv_text(text: &str) -> String {
    let start = text.trim_start();
    let formula = text.starts_with(['\t', '\r', '\n'])
        // Also the full-width forms, which some spreadsheets treat alike.
        || start.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠']);
    let safe = format!("{}{text}", if formula { "'" } else { "" });
    if safe.contains([',', '"', '\r', '\n', ';', '\t']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn write_json(
    output: &mut impl Write,
    packets: &mut Packets,
    recording: &str,
    path: &Path,
) -> io::Result<()> {
    let text = |value: &Value| value.to_string();
    write!(
        output,
        "{{\"format\":\"{EXPORT_FORMAT}\",\"schemaVersion\":{EXPORT_VERSION},\
         \"recording\":{},\"session\":{},\"packets\":[",
        text(&recording.into()),
        text(&read_info(path)),
    )?;
    let mut separator = "\n";
    while let Some(packet) = packets.next()? {
        output.write_all(separator.as_bytes())?;
        serde_json::to_writer(&mut *output, &packet)?;
        separator = ",\n";
    }
    output.write_all(b"\n],\"summary\":")?;
    serde_json::to_writer(&mut *output, &packets.summary)?;
    output.write_all(b"}\n")
}

/// `null` when the session left no data, for example after a crash.
fn read_info(recording: &Path) -> Value {
    let path = info_path(recording);
    let regular = fs::symlink_metadata(&path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= MAX_INFO_BYTES);
    regular
        .then(|| serde_json::from_slice(&fs::read(path).ok()?).ok())
        .flatten()
        .unwrap_or_default()
}

/// For example `2026-12-16T05:06:07.000008Z`. Empty for a time that no calendar covers.
fn time_utc(unix_micros: u64) -> String {
    let Ok(seconds) = libc::time_t::try_from(unix_micros / 1_000_000) else {
        return String::new();
    };
    // SAFETY: `tm` is plain data for which all zeroes is valid, and both pointers are
    // valid for the call. The result is null when the year does not fit.
    let time = unsafe {
        let mut time: libc::tm = std::mem::zeroed();
        if libc::gmtime_r(&raw const seconds, &raw mut time).is_null() {
            return String::new();
        }
        time
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:06}Z",
        time.tm_year + 1900,
        time.tm_mon + 1,
        time.tm_mday,
        time.tm_hour,
        time.tm_min,
        time.tm_sec,
        unix_micros % 1_000_000,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cells_cannot_become_formulas_or_extra_cells() {
        for (text, cell) in [
            ("direct_udp:en7", "direct_udp:en7"),
            ("=1+1", "'=1+1"),
            ("+1", "'+1"),
            ("-1", "'-1"),
            ("@SUM(A1)", "'@SUM(A1)"),
            (" =1+1", "' =1+1"),
            ("\t=1", "\"'\t=1\""),
            ("\r=1", "\"'\r=1\""),
            ("＝1", "'＝1"),
            ("a,b", "\"a,b\""),
            ("a;=1", "\"a;=1\""),
            ("=\"x\"\n", "\"'=\"\"x\"\"\n\""),
        ] {
            assert_eq!(csv_text(text), cell, "{text:?}");
        }
    }

    #[test]
    fn times_are_utc() {
        assert_eq!(time_utc(0), "1970-01-01T00:00:00.000000Z");
        // 2024-02-29 12:34:56 UTC is day 19782 since 1970.
        let seconds = 19_782 * 86_400 + 12 * 3_600 + 34 * 60 + 56;
        assert_eq!(
            time_utc(seconds * 1_000_000 + 7),
            "2024-02-29T12:34:56.000007Z"
        );
        // A damaged file may hold any time.
        assert!(time_utc(u64::MAX).ends_with('Z'));
    }
}
