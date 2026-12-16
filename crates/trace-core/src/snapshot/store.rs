//! Snapshots in one JSON file that is always replaced as a whole. Nothing is ever removed
//! to make room.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Configuration;
use crate::profile::text;
use crate::storage::{OwnedFile, ParseError, StorageError, parse_versioned};

const FILE: &str = "snapshots";
const SCHEMA_VERSION: u64 = 1;
pub const MAX_SNAPSHOTS: usize = 50;
/// Largest integer that JavaScript represents exactly.
const MAX_ID: u64 = (1 << 53) - 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoredSnapshot {
    /// Never reused.
    pub id: u64,
    pub name: String,
    pub taken_unix_millis: u64,
    pub configuration: Configuration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum SnapshotError {
    /// Names are 1 to 64 characters without control characters.
    InvalidSnapshotName,
    SnapshotNotFound {
        id: u64,
    },
    /// The user has to delete one first.
    TooManySnapshots {
        limit: usize,
    },
    #[serde(untagged)]
    Storage(StorageError),
}

impl From<StorageError> for SnapshotError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<io::Error> for SnapshotError {
    fn from(error: io::Error) -> Self {
        Self::Storage(error.into())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Contents {
    schema_version: u64,
    next_id: u64,
    snapshots: Vec<StoredSnapshot>,
}

/// The only owner of the snapshot file while it is open.
#[derive(Debug)]
pub struct SnapshotStore {
    file: OwnedFile,
    contents: Contents,
    damaged_file: Option<PathBuf>,
}

impl SnapshotStore {
    /// Opens the store in `dir`, creating the directory when needed. A damaged file is
    /// renamed, reported by [`Self::damaged_file`], and the store starts empty.
    pub fn open(dir: &Path) -> Result<Self, SnapshotError> {
        let mut store = Self {
            file: OwnedFile::open(dir, FILE)?,
            contents: Contents {
                schema_version: SCHEMA_VERSION,
                next_id: 1,
                snapshots: Vec::new(),
            },
            damaged_file: None,
        };
        if let Some(bytes) = store.file.read()? {
            match read_contents(&bytes) {
                Ok(contents) => store.contents = contents,
                Err(ParseError::UnsupportedVersion(found)) => {
                    return Err(StorageError::UnsupportedVersion { found }.into());
                }
                Err(ParseError::Malformed) => store.damaged_file = Some(store.file.set_aside()?),
            }
        }
        Ok(store)
    }

    /// Where the previous file went, when opening found it damaged.
    pub fn damaged_file(&self) -> Option<&Path> {
        self.damaged_file.as_deref()
    }

    /// In the order in which they were taken.
    pub fn list(&self) -> &[StoredSnapshot] {
        &self.contents.snapshots
    }

    pub fn get(&self, id: u64) -> Result<&StoredSnapshot, SnapshotError> {
        self.list()
            .iter()
            .find(|snapshot| snapshot.id == id)
            .ok_or(SnapshotError::SnapshotNotFound { id })
    }

    /// Whether [`Self::add`] would accept this name now, to ask before anything is read.
    pub fn check(&self, name: &str) -> Result<String, SnapshotError> {
        let name = text(name).ok_or(SnapshotError::InvalidSnapshotName)?;
        if self.list().len() >= MAX_SNAPSHOTS {
            return Err(SnapshotError::TooManySnapshots {
                limit: MAX_SNAPSHOTS,
            });
        }
        Ok(name)
    }

    pub fn add(
        &mut self,
        name: &str,
        taken_unix_millis: u64,
        configuration: Configuration,
    ) -> Result<u64, SnapshotError> {
        let name = self.check(name)?;
        let mut next = self.contents.clone();
        let id = next.next_id;
        next.next_id += 1;
        next.snapshots.push(StoredSnapshot {
            id,
            name,
            taken_unix_millis,
            configuration,
        });
        self.save(next)?;
        Ok(id)
    }

    pub fn delete(&mut self, id: u64) -> Result<(), SnapshotError> {
        self.get(id)?;
        let mut next = self.contents.clone();
        next.snapshots.retain(|snapshot| snapshot.id != id);
        self.save(next)
    }

    /// Memory changes only after the file did.
    fn save(&mut self, next: Contents) -> Result<(), SnapshotError> {
        let json = serde_json::to_vec(&next).expect("snapshots contain only JSON values");
        self.file.replace(&json)?;
        self.contents = next;
        Ok(())
    }
}

fn read_contents(bytes: &[u8]) -> Result<Contents, ParseError> {
    let contents: Contents = parse_versioned(bytes, SCHEMA_VERSION)?;
    // IDs only ever grow, so this also finds duplicates.
    let mut last = 0;
    for snapshot in &contents.snapshots {
        let named = text(&snapshot.name).as_ref() == Some(&snapshot.name);
        if snapshot.id <= last || snapshot.id >= contents.next_id || !named {
            return Err(ParseError::Malformed);
        }
        last = snapshot.id;
    }
    if contents.next_id == 0 || contents.next_id > MAX_ID {
        return Err(ParseError::Malformed);
    }
    Ok(contents)
}
