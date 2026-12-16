//! Profiles in one JSON file that is always replaced as a whole.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Profile, ProfileError, ProfileInput};
use crate::storage::{OwnedFile, ParseError, StorageError, parse_versioned};

const FILE: &str = "profiles";
const SCHEMA_VERSION: u64 = 1;
const EXPORT_FORMAT: &str = "olkiv-trace-profiles";
const MAX_PROFILES: usize = 1000;
/// Also in `src/lib/contracts.ts`, so that the UI does not read a larger file.
pub const MAX_IMPORT_BYTES: usize = 4 * 1024 * 1024;
/// Largest integer that JavaScript represents exactly.
const MAX_ID: u64 = (1 << 53) - 1;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredProfile {
    /// Never reused, so an outdated reference cannot reach a different profile.
    pub id: u64,
    pub profile: Profile,
}

/// One profile of a document, before it is imported.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCandidate {
    pub profile: Profile,
    /// A saved profile has this name.
    pub name_saved: bool,
    /// Another profile of the document has this name.
    pub name_repeated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum StoreError {
    InvalidProfile {
        reason: ProfileError,
    },
    ProfileNotFound {
        id: u64,
    },
    TooManyProfiles,
    ImportRejected {
        reason: ImportError,
    },
    /// Another instance has the profiles open.
    StoreInUse,
    /// Written by a newer version. The file is left as it is.
    UnsupportedVersion {
        found: u64,
    },
    StorageFull,
    StorageFailed {
        os_error: Option<i32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ImportError {
    TooLarge,
    /// Not a profile export, or damaged.
    Malformed,
    UnsupportedVersion {
        found: u64,
    },
    InvalidProfile {
        index: usize,
        reason: ProfileError,
    },
}

impl From<StorageError> for StoreError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::StoreInUse => Self::StoreInUse,
            StorageError::UnsupportedVersion { found } => Self::UnsupportedVersion { found },
            StorageError::StorageFull => Self::StorageFull,
            StorageError::StorageFailed { os_error } => Self::StorageFailed { os_error },
        }
    }
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        StorageError::from(error).into()
    }
}

/// The only owner of the profile file while it is open.
#[derive(Debug)]
pub struct ProfileStore {
    file: OwnedFile,
    contents: Contents,
    damaged_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Contents {
    schema_version: u64,
    next_id: u64,
    profiles: Vec<StoredProfile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ContentsInput {
    #[serde(rename = "schemaVersion")]
    _schema_version: u64,
    next_id: u64,
    profiles: Vec<StoredInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredInput {
    id: u64,
    profile: ProfileInput,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Export<'a> {
    format: &'static str,
    schema_version: u64,
    profiles: Vec<&'a Profile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportInput {
    format: String,
    #[serde(rename = "schemaVersion")]
    _schema_version: u64,
    profiles: Vec<ProfileInput>,
}

impl ProfileStore {
    /// Opens the store in `dir`, creating the directory when needed. A damaged file is
    /// renamed, reported by [`Self::damaged_file`], and the store starts empty.
    pub fn open(dir: &Path) -> Result<Self, StoreError> {
        let mut store = Self {
            file: OwnedFile::open(dir, FILE)?,
            contents: Contents {
                schema_version: SCHEMA_VERSION,
                next_id: 1,
                profiles: Vec::new(),
            },
            damaged_file: None,
        };
        if let Some(bytes) = store.file.read()? {
            match read_contents(&bytes) {
                Ok(contents) => store.contents = contents,
                Err(ParseError::UnsupportedVersion(found)) => {
                    return Err(StoreError::UnsupportedVersion { found });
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

    /// In the order of creation.
    pub fn list(&self) -> &[StoredProfile] {
        &self.contents.profiles
    }

    pub fn get(&self, id: u64) -> Result<&Profile, StoreError> {
        let index = self.position(id)?;
        Ok(&self.contents.profiles[index].profile)
    }

    pub fn create(&mut self, input: ProfileInput) -> Result<u64, StoreError> {
        let profile = validate(input)?;
        Ok(self.add(vec![profile])?[0])
    }

    pub fn update(&mut self, id: u64, input: ProfileInput) -> Result<(), StoreError> {
        let index = self.position(id)?;
        let mut next = self.contents.clone();
        next.profiles[index].profile = validate(input)?;
        self.save(next)
    }

    pub fn delete(&mut self, id: u64) -> Result<(), StoreError> {
        let index = self.position(id)?;
        let mut next = self.contents.clone();
        next.profiles.remove(index);
        self.save(next)
    }

    /// The given profiles as one JSON document, for [`Self::import`] on any Mac.
    /// It contains the addresses, names and adapter fingerprints of the profiles.
    pub fn export(&self, ids: &[u64]) -> Result<String, StoreError> {
        let profiles = ids
            .iter()
            .map(|&id| self.get(id))
            .collect::<Result<_, _>>()?;
        Ok(to_json(&Export {
            format: EXPORT_FORMAT,
            schema_version: SCHEMA_VERSION,
            profiles,
        }))
    }

    /// What [`Self::import`] would add, or the reason why it would refuse. Saves nothing.
    pub fn preview_import(&self, document: &str) -> Result<Vec<ImportCandidate>, StoreError> {
        let profiles = self.importable(document)?;
        let mut names: HashMap<String, usize> = HashMap::new();
        for profile in &profiles {
            *names.entry(profile.name.clone()).or_default() += 1;
        }
        Ok(profiles
            .into_iter()
            .map(|profile| ImportCandidate {
                name_saved: self
                    .list()
                    .iter()
                    .any(|stored| stored.profile.name == profile.name),
                name_repeated: names[&profile.name] > 1,
                profile,
            })
            .collect())
    }

    /// Adds every profile of an export under a new ID, or none when any is invalid.
    /// Existing profiles stay as they are, also when they have the same name.
    pub fn import(&mut self, document: &str) -> Result<Vec<u64>, StoreError> {
        let profiles = self.importable(document)?;
        self.add(profiles)
    }

    fn importable(&self, document: &str) -> Result<Vec<Profile>, StoreError> {
        let profiles =
            read_export(document).map_err(|reason| StoreError::ImportRejected { reason })?;
        self.check_room(profiles.len())?;
        Ok(profiles)
    }

    fn check_room(&self, additional: usize) -> Result<(), StoreError> {
        if self.contents.profiles.len() + additional > MAX_PROFILES {
            return Err(StoreError::TooManyProfiles);
        }
        Ok(())
    }

    fn position(&self, id: u64) -> Result<usize, StoreError> {
        self.list()
            .iter()
            .position(|stored| stored.id == id)
            .ok_or(StoreError::ProfileNotFound { id })
    }

    fn add(&mut self, profiles: Vec<Profile>) -> Result<Vec<u64>, StoreError> {
        self.check_room(profiles.len())?;
        let mut next = self.contents.clone();
        let first = next.next_id;
        for profile in profiles {
            let id = next.next_id;
            next.profiles.push(StoredProfile { id, profile });
            next.next_id += 1;
        }
        let ids = (first..next.next_id).collect();
        self.save(next)?;
        Ok(ids)
    }

    /// Memory changes only after the file did.
    fn save(&mut self, next: Contents) -> Result<(), StoreError> {
        self.file.replace(to_json(&next).as_bytes())?;
        self.contents = next;
        Ok(())
    }
}

fn validate(input: ProfileInput) -> Result<Profile, StoreError> {
    input
        .validate()
        .map_err(|reason| StoreError::InvalidProfile { reason })
}

fn read_contents(bytes: &[u8]) -> Result<Contents, ParseError> {
    let input: ContentsInput = parse_versioned(bytes, SCHEMA_VERSION)?;
    let mut profiles: Vec<StoredProfile> = Vec::with_capacity(input.profiles.len());
    for StoredInput { id, profile } in input.profiles {
        // IDs only ever grow, so this also rejects duplicates.
        if profiles.last().is_some_and(|previous| previous.id >= id) || id >= input.next_id {
            return Err(ParseError::Malformed);
        }
        let profile = profile.validate().map_err(|_| ParseError::Malformed)?;
        profiles.push(StoredProfile { id, profile });
    }
    if input.next_id == 0 || input.next_id > MAX_ID {
        return Err(ParseError::Malformed);
    }
    Ok(Contents {
        schema_version: SCHEMA_VERSION,
        next_id: input.next_id,
        profiles,
    })
}

fn read_export(document: &str) -> Result<Vec<Profile>, ImportError> {
    if document.len() > MAX_IMPORT_BYTES {
        return Err(ImportError::TooLarge);
    }
    let input: ExportInput =
        parse_versioned(document.as_bytes(), SCHEMA_VERSION).map_err(|error| match error {
            ParseError::Malformed => ImportError::Malformed,
            ParseError::UnsupportedVersion(found) => ImportError::UnsupportedVersion { found },
        })?;
    if input.format != EXPORT_FORMAT {
        return Err(ImportError::Malformed);
    }
    let profiles = input.profiles.into_iter().enumerate();
    profiles
        .map(|(index, profile)| {
            profile
                .validate()
                .map_err(|reason| ImportError::InvalidProfile { index, reason })
        })
        .collect()
}

fn to_json(value: &impl Serialize) -> String {
    serde_json::to_string_pretty(value).expect("profiles contain only JSON-compatible values")
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;

    use super::*;

    #[test]
    fn a_full_disk_has_its_own_code() {
        let full = io::Error::from(ErrorKind::StorageFull);
        assert_eq!(StoreError::from(full), StoreError::StorageFull);
        let quota = io::Error::from(ErrorKind::QuotaExceeded);
        assert_eq!(StoreError::from(quota), StoreError::StorageFull);
        let other = io::Error::from_raw_os_error(13);
        let os_error = Some(13);
        assert_eq!(
            StoreError::from(other),
            StoreError::StorageFailed { os_error }
        );
    }
}
