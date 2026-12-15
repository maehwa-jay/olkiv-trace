//! Profiles in one JSON file that is always replaced as a whole.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{Profile, ProfileError, ProfileInput};

const FILE: &str = "profiles.json";
const TEMPORARY_FILE: &str = "profiles.json.tmp";
const LOCK_FILE: &str = "profiles.lock";
const SCHEMA_VERSION: u64 = 1;
const EXPORT_FORMAT: &str = "olkiv-trace-profiles";
const MAX_PROFILES: usize = 1000;
const MAX_IMPORT_BYTES: usize = 4 * 1024 * 1024;
/// Largest integer that JavaScript represents exactly.
const MAX_ID: u64 = (1 << 53) - 1;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredProfile {
    /// Never reused, so an outdated reference cannot reach a different profile.
    pub id: u64,
    pub profile: Profile,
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

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::StorageFull,
            _ => Self::StorageFailed {
                os_error: error.raw_os_error(),
            },
        }
    }
}

/// The only owner of the profile file while it is open.
#[derive(Debug)]
pub struct ProfileStore {
    dir: PathBuf,
    contents: Contents,
    damaged_file: Option<PathBuf>,
    /// Held, not read: closing the file releases the lock.
    _lock: File,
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

enum ReadError {
    Malformed,
    UnsupportedVersion(u64),
}

impl ProfileStore {
    /// Opens the store in `dir`, creating the directory when needed. A damaged file is
    /// renamed, reported by [`Self::damaged_file`], and the store starts empty.
    pub fn open(dir: &Path) -> Result<Self, StoreError> {
        fs::create_dir_all(dir)?;
        let lock = private_file().open(dir.join(LOCK_FILE))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => StoreError::StoreInUse,
            TryLockError::Error(error) => error.into(),
        })?;

        let mut store = Self {
            dir: dir.to_owned(),
            contents: Contents {
                schema_version: SCHEMA_VERSION,
                next_id: 1,
                profiles: Vec::new(),
            },
            damaged_file: None,
            _lock: lock,
        };
        match fs::read(dir.join(FILE)) {
            Ok(bytes) => match read_contents(&bytes) {
                Ok(contents) => store.contents = contents,
                Err(ReadError::UnsupportedVersion(found)) => {
                    return Err(StoreError::UnsupportedVersion { found });
                }
                Err(ReadError::Malformed) => store.damaged_file = Some(set_aside(dir)?),
            },
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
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

    /// Adds every profile of an export under a new ID, or none when any is invalid.
    /// Existing profiles stay as they are, also when they have the same name.
    pub fn import(&mut self, document: &str) -> Result<Vec<u64>, StoreError> {
        let profiles =
            read_export(document).map_err(|reason| StoreError::ImportRejected { reason })?;
        self.add(profiles)
    }

    fn position(&self, id: u64) -> Result<usize, StoreError> {
        self.list()
            .iter()
            .position(|stored| stored.id == id)
            .ok_or(StoreError::ProfileNotFound { id })
    }

    fn add(&mut self, profiles: Vec<Profile>) -> Result<Vec<u64>, StoreError> {
        if self.contents.profiles.len() + profiles.len() > MAX_PROFILES {
            return Err(StoreError::TooManyProfiles);
        }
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
        replace_file(&self.dir, to_json(&next).as_bytes())?;
        self.contents = next;
        Ok(())
    }
}

fn validate(input: ProfileInput) -> Result<Profile, StoreError> {
    input
        .validate()
        .map_err(|reason| StoreError::InvalidProfile { reason })
}

fn read_contents(bytes: &[u8]) -> Result<Contents, ReadError> {
    let input: ContentsInput = parse(bytes)?;
    let mut profiles: Vec<StoredProfile> = Vec::with_capacity(input.profiles.len());
    for StoredInput { id, profile } in input.profiles {
        // IDs only ever grow, so this also rejects duplicates.
        if profiles.last().is_some_and(|previous| previous.id >= id) || id >= input.next_id {
            return Err(ReadError::Malformed);
        }
        let profile = profile.validate().map_err(|_| ReadError::Malformed)?;
        profiles.push(StoredProfile { id, profile });
    }
    if input.next_id == 0 || input.next_id > MAX_ID {
        return Err(ReadError::Malformed);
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
    let input: ExportInput = parse(document.as_bytes()).map_err(|error| match error {
        ReadError::Malformed => ImportError::Malformed,
        ReadError::UnsupportedVersion(found) => ImportError::UnsupportedVersion { found },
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

/// Looks at the version first, because a newer layout may not match `T` at all.
fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ReadError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Version {
        schema_version: u64,
    }
    let Version { schema_version } =
        serde_json::from_slice(bytes).map_err(|_| ReadError::Malformed)?;
    match schema_version {
        SCHEMA_VERSION => serde_json::from_slice(bytes).map_err(|_| ReadError::Malformed),
        0 => Err(ReadError::Malformed),
        newer => Err(ReadError::UnsupportedVersion(newer)),
    }
}

fn to_json(value: &impl Serialize) -> String {
    serde_json::to_string_pretty(value).expect("profiles contain only JSON-compatible values")
}

/// Readable by the user alone: profiles describe customer networks.
fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(0o600);
    options
}

/// After a crash at any point, the file is either the old one or the new one.
fn replace_file(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = dir.join(TEMPORARY_FILE);
    let mut file = private_file().open(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, dir.join(FILE))?;
    // The new file is in place already. Failing here would report the opposite.
    let _ = File::open(dir).and_then(|dir| dir.sync_all());
    Ok(())
}

/// Renames a damaged file to a name that is still free.
fn set_aside(dir: &Path) -> io::Result<PathBuf> {
    let mut number = 1;
    loop {
        let target = dir.join(format!("profiles.damaged-{number}.json"));
        if !target.try_exists()? {
            fs::rename(dir.join(FILE), &target)?;
            return Ok(target);
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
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
