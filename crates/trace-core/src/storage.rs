//! One private JSON file that is always replaced as a whole and has one owner.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum StorageError {
    /// Another instance has the file open.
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

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::StorageFull,
            _ => Self::StorageFailed {
                os_error: error.raw_os_error(),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    Malformed,
    UnsupportedVersion(u64),
}

/// `<name>.json` in a directory. No other instance can own it at the same time.
#[derive(Debug)]
pub struct OwnedFile {
    dir: PathBuf,
    name: &'static str,
    /// Held, not read: closing the file releases the lock.
    _lock: File,
}

impl OwnedFile {
    /// Creates the directory when needed, but not the file.
    pub fn open(dir: &Path, name: &'static str) -> Result<Self, StorageError> {
        fs::create_dir_all(dir)?;
        let lock = private_file().open(dir.join(format!("{name}.lock")))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => StorageError::StoreInUse,
            TryLockError::Error(error) => error.into(),
        })?;
        Ok(Self {
            dir: dir.to_owned(),
            name,
            _lock: lock,
        })
    }

    /// `None` when the file does not exist.
    pub fn read(&self) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.path()) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// After a crash at any point, the file is either the old one or the new one.
    pub fn replace(&self, bytes: &[u8]) -> io::Result<()> {
        let temporary = self.dir.join(format!("{}.json.tmp", self.name));
        let mut file = private_file().open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, self.path())?;
        // The new file is in place already. Failing here would report the opposite.
        let _ = File::open(&self.dir).and_then(|dir| dir.sync_all());
        Ok(())
    }

    /// Renames a damaged file to a name that is still free.
    pub fn set_aside(&self) -> io::Result<PathBuf> {
        let mut number = 1;
        loop {
            let target = self
                .dir
                .join(format!("{}.damaged-{number}.json", self.name));
            if !target.try_exists()? {
                fs::rename(self.path(), &target)?;
                return Ok(target);
            }
            number += 1;
        }
    }

    fn path(&self) -> PathBuf {
        self.dir.join(format!("{}.json", self.name))
    }
}

/// Reads a document with a `schemaVersion` field. Looks at the version first, because a
/// newer layout may not match `T` at all.
pub fn parse_versioned<T: DeserializeOwned>(bytes: &[u8], version: u64) -> Result<T, ParseError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Version {
        schema_version: u64,
    }
    let Version { schema_version } =
        serde_json::from_slice(bytes).map_err(|_| ParseError::Malformed)?;
    match schema_version {
        found if found == version => {
            serde_json::from_slice(bytes).map_err(|_| ParseError::Malformed)
        }
        found if found > version => Err(ParseError::UnsupportedVersion(found)),
        _ => Err(ParseError::Malformed),
    }
}

/// Readable by the user alone: the files describe customer networks.
fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(0o600);
    options
}
