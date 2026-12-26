//! The one folder that holds recordings and exports. Callers name files in it and never
//! pass a path.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use trace_core::storage::StorageError;

/// Leaves room for a number and an extension within the 255 bytes of a file name.
const MAX_NAME_BYTES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum RecordingError {
    /// Empty, too long, hidden, or with a character that does not belong in a file name.
    InvalidName,
    NameTaken {
        file: String,
    },
    /// Outside [`crate::record::SIZE_LIMITS`].
    InvalidSizeLimit,
    AlreadyRecording,
    NotRecording,
    /// Not a recording in the folder.
    RecordingNotFound,
    /// Still being written, possibly by another copy of the app.
    StillRecording,
    /// The content is not what the extension says.
    RecordingInvalid,
    /// A file in the folder that is not a saved diagnosis.
    NotADiagnosis,
    /// A saved diagnosis of a newer or unknown format version.
    UnsupportedDiagnosis {
        found: u64,
    },
    /// Says it is a saved diagnosis, but it cannot be read as one.
    DiagnosisDamaged,
    /// An event log that the UI cannot have made.
    InvalidEvents,
    /// Larger than any diagnosis that TRACE saves.
    FileTooLarge {
        max_bytes: u64,
    },
    #[serde(untagged)]
    Storage(StorageError),
}

impl From<io::Error> for RecordingError {
    fn from(error: io::Error) -> Self {
        Self::Storage(error.into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FileKind {
    /// Captured frames.
    Pcap,
    /// UDP payloads without frames, one JSON object per line.
    Payloads,
    Csv,
    Json,
}

impl FileKind {
    const ALL: [Self; 4] = [Self::Pcap, Self::Payloads, Self::Csv, Self::Json];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Pcap => "pcap",
            Self::Payloads => "jsonl",
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }

    pub fn is_recording(self) -> bool {
        matches!(self, Self::Pcap | Self::Payloads)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderEntry {
    pub file: String,
    pub kind: FileKind,
    pub bytes: u64,
    pub modified_unix_millis: u64,
    /// Being written right now.
    pub active: bool,
    /// A diagnosis saved by TRACE, judged from the start of the file alone.
    pub diagnosis: bool,
}

#[derive(Debug, Clone)]
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(dir: PathBuf) -> Self {
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Newest first. Empty when the folder does not exist yet.
    pub fn list(&self) -> Result<Vec<FolderEntry>, RecordingError> {
        let files = match fs::read_dir(&self.0) {
            Ok(files) => files,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut entries = Vec::new();
        for file in files {
            let name = file?.file_name();
            // A file may vanish meanwhile. Anything that is not ours is left out.
            let Some((file, kind, path)) = name.to_str().and_then(|name| self.find(name).ok())
            else {
                continue;
            };
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            entries.push(FolderEntry {
                file,
                kind,
                bytes: metadata.len(),
                modified_unix_millis: metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |since| since.as_millis() as u64),
                active: kind.is_recording() && is_locked(&path),
                diagnosis: kind == FileKind::Json && starts_as_diagnosis(&path),
            });
        }
        entries.sort_by(|a, b| {
            (b.modified_unix_millis, &a.file).cmp(&(a.modified_unix_millis, &b.file))
        });
        Ok(entries)
    }

    /// The path of an existing file, from its name alone. A symbolic link does not count,
    /// because it may lead out of the folder.
    pub fn find(&self, file: &str) -> Result<(String, FileKind, PathBuf), RecordingError> {
        let (stem, extension) = file.rsplit_once('.').ok_or(RecordingError::InvalidName)?;
        check_name(stem)?;
        let kind = FileKind::ALL
            .into_iter()
            .find(|kind| kind.extension() == extension)
            .ok_or(RecordingError::InvalidName)?;
        let path = self.0.join(file);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => Ok((file.into(), kind, path)),
            _ => Err(RecordingError::RecordingNotFound),
        }
    }

    /// Creates `<name>.<extension>` and the folder. Never opens an existing file.
    pub(crate) fn create(
        &self,
        name: &str,
        kind: FileKind,
    ) -> Result<(String, PathBuf, File), RecordingError> {
        check_name(name)?;
        fs::create_dir_all(&self.0)?;
        let file_name = format!("{name}.{}", kind.extension());
        let path = self.0.join(&file_name);
        match create_private(&path) {
            Ok(file) => {
                // Left over from a recording that was deleted.
                let _ = fs::remove_file(info_path(&path));
                Ok((file_name, path, file))
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                Err(RecordingError::NameTaken { file: file_name })
            }
            Err(error) => Err(error.into()),
        }
    }
}

/// Holds session data next to a recording. The extension is not listed and not exported.
pub(crate) fn info_path(recording: &Path) -> PathBuf {
    let mut path = recording.as_os_str().to_owned();
    path.push(".info");
    path.into()
}

/// Readable by the user alone: the files hold customer traffic. The path must be free, and
/// a symbolic link there is not followed.
pub(crate) fn create_private(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

/// Whether the file begins as TRACE writes a diagnosis: with its format name first. Reads a
/// few hundred bytes and nothing else.
pub(crate) fn starts_as_diagnosis(path: &Path) -> bool {
    let mut start = Vec::with_capacity(256);
    let read = File::open(path).and_then(|file| file.take(256).read_to_end(&mut start));
    if read.is_err() {
        return false;
    }
    let compact: Vec<u8> = start
        .into_iter()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    let expected = format!("{{\"format\":\"{}\"", crate::export::DIAGNOSIS_FORMAT);
    compact.starts_with(expected.as_bytes())
}

/// A recording is locked by its writer.
pub(crate) fn is_locked(path: &Path) -> bool {
    File::open(path)
        .is_ok_and(|file| matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

/// Accepts one plain file name without its extension.
pub fn check_name(name: &str) -> Result<(), RecordingError> {
    let valid = !name.is_empty()
        && name.len() <= MAX_NAME_BYTES
        && name.trim() == name
        && !name.starts_with('.')
        // Finder shows a colon as a slash.
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control);
    valid.then_some(()).ok_or(RecordingError::InvalidName)
}
