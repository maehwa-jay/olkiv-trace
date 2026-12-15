//! Which service TRACE made, on disk. It is written before macOS saves the service, so a
//! crash at any point leaves either no service or one with a record.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use trace_core::storage::{OwnedFile, ParseError, StorageError, parse_versioned};

use super::OwnedService;
use crate::change::ObservedIpv4;

const FILE: &str = "secondary-address";
const SCHEMA_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnershipRecord {
    pub transaction_id: String,
    /// Wall clock time just before the write.
    pub unix_millis: u64,
    pub state: RecordState,
    pub owned: OwnedService,
    /// Service the adapter had, and its state before the address was added.
    pub service_name: Option<String>,
    pub before: ObservedIpv4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecordState {
    /// Under way, cut short, or not taken back with certainty.
    Pending,
    Added,
    NotAdded,
    Removed,
    /// Left to the user by the user's decision.
    Forgotten,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Contents {
    schema_version: u64,
    secondary: OwnershipRecord,
}

pub(super) struct Journal {
    file: OwnedFile,
    record: Option<OwnershipRecord>,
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

    /// The record of a service that is or may be there.
    pub fn open_record(&self) -> Option<&OwnershipRecord> {
        self.record
            .as_ref()
            .filter(|record| matches!(record.state, RecordState::Pending | RecordState::Added))
    }

    pub fn damaged_file(&self) -> Option<&Path> {
        self.damaged_file.as_deref()
    }

    pub fn begin(&mut self, record: OwnershipRecord) -> Result<(), StorageError> {
        self.save(record)
    }

    pub fn settle(&mut self, state: RecordState) -> Result<(), StorageError> {
        match self.record.clone() {
            Some(record) => self.save(OwnershipRecord { state, ..record }),
            None => Ok(()),
        }
    }

    /// Memory changes only after the file did.
    fn save(&mut self, secondary: OwnershipRecord) -> Result<(), StorageError> {
        let contents = Contents {
            schema_version: SCHEMA_VERSION,
            secondary,
        };
        let json = serde_json::to_vec_pretty(&contents)
            .expect("a record contains only JSON-compatible values");
        self.file.replace(&json)?;
        self.record = Some(contents.secondary);
        Ok(())
    }
}

/// The file can be edited, so it is not trusted further than an address from the user. The
/// service it names is removed only if macOS has it exactly as described.
fn read(bytes: &[u8]) -> Result<OwnershipRecord, ParseError> {
    let Contents { secondary, .. } = parse_versioned(bytes, SCHEMA_VERSION)?;
    let OwnedService {
        adapter,
        service_id,
        service,
    } = &secondary.owned;
    // The service of the adapter itself is never TRACE's own.
    match service.address.is_usable_host() && *service_id != adapter.service_id {
        true => Ok(secondary),
        false => Err(ParseError::Malformed),
    }
}
