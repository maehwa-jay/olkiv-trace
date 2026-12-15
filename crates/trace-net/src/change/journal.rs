//! The last change on disk. It is written before the OS is, so that the original settings
//! survive a crash or a power cut.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use trace_core::storage::{OwnedFile, ParseError, StorageError, parse_versioned};

use super::{AdapterIdentity, Ipv4Settings, ObservedIpv4};

const FILE: &str = "adapter-change";
const SCHEMA_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeRecord {
    pub transaction_id: String,
    /// Wall clock time just before the write.
    pub unix_millis: u64,
    pub state: RecordState,
    pub adapter: AdapterIdentity,
    pub service_name: Option<String>,
    pub original: Ipv4Settings,
    pub before: ObservedIpv4,
    pub desired: Ipv4Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecordState {
    /// Under way, cut short, or not restored with certainty.
    Pending,
    Applied,
    NotApplied,
    Restored,
    /// Left as it was by the user's decision.
    Dismissed,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Contents {
    schema_version: u64,
    change: ChangeRecord,
}

pub(super) struct Journal {
    file: OwnedFile,
    record: Option<ChangeRecord>,
    damaged_file: Option<PathBuf>,
}

impl Journal {
    pub fn open(dir: &Path) -> Result<Self, StorageError> {
        let file = OwnedFile::open(dir, FILE)?;
        let mut damaged_file = None;
        let record = match file.read()?.map(|bytes| read(&bytes)) {
            None => None,
            Some(Ok(record)) => Some(record),
            Some(Err(ParseError::UnsupportedVersion(found))) => {
                return Err(StorageError::UnsupportedVersion { found });
            }
            Some(Err(ParseError::Malformed)) => {
                damaged_file = Some(file.set_aside()?);
                None
            }
        };
        Ok(Self {
            file,
            record,
            damaged_file,
        })
    }

    pub fn record(&self) -> Option<&ChangeRecord> {
        self.record.as_ref()
    }

    pub fn pending(&self) -> Option<&ChangeRecord> {
        self.record()
            .filter(|record| record.state == RecordState::Pending)
    }

    pub fn damaged_file(&self) -> Option<&Path> {
        self.damaged_file.as_deref()
    }

    pub fn begin(&mut self, record: ChangeRecord) -> Result<(), StorageError> {
        self.save(record)
    }

    pub fn settle(&mut self, state: RecordState) -> Result<(), StorageError> {
        match self.record.clone() {
            Some(record) => self.save(ChangeRecord { state, ..record }),
            None => Ok(()),
        }
    }

    /// Memory changes only after the file did.
    fn save(&mut self, change: ChangeRecord) -> Result<(), StorageError> {
        let contents = Contents {
            schema_version: SCHEMA_VERSION,
            change,
        };
        let json = serde_json::to_vec_pretty(&contents)
            .expect("a record contains only JSON-compatible values");
        self.file.replace(&json)?;
        self.record = Some(contents.change);
        Ok(())
    }
}

/// The file can be edited, so its settings are checked like any others.
fn read(bytes: &[u8]) -> Result<ChangeRecord, ParseError> {
    let Contents { change, .. } = parse_versioned(bytes, SCHEMA_VERSION)?;
    match change.original.is_valid() && change.desired.is_valid() {
        true => Ok(change),
        false => Err(ParseError::Malformed),
    }
}
