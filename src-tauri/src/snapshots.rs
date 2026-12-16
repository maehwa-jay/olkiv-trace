//! Named records of the network configuration and their comparison. Each read happens when
//! the user asks for it. Nothing here changes a setting or sends a packet.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::State;
use trace_capture::export;
use trace_capture::folder::{Folder, RecordingError};
use trace_core::AppInfo;
use trace_core::snapshot::{
    Comparison, Configuration, MAX_SNAPSHOTS, SnapshotError, SnapshotStore, StoredSnapshot, compare,
};
use trace_net::inventory::InventoryError;

const FORMAT: &str = "olkiv-trace-comparison";
const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum SnapshotCommandError {
    AdaptersUnavailable {
        reason: InventoryError,
    },
    /// A newer comparison has replaced it, or there was none.
    ComparisonNotFound,
    #[serde(untagged)]
    Store(SnapshotError),
    #[serde(untagged)]
    File(RecordingError),
}

impl From<SnapshotError> for SnapshotCommandError {
    fn from(error: SnapshotError) -> Self {
        Self::Store(error)
    }
}

/// A snapshot without its content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotEntry {
    pub id: u64,
    pub name: String,
    pub taken_unix_millis: u64,
}

impl From<&StoredSnapshot> for SnapshotEntry {
    fn from(snapshot: &StoredSnapshot) -> Self {
        Self {
            id: snapshot.id,
            name: snapshot.name.clone(),
            taken_unix_millis: snapshot.taken_unix_millis,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotList {
    /// In the order in which they were taken.
    pub snapshots: Vec<SnapshotEntry>,
    pub limit: usize,
    /// Where a damaged file was moved when the store was opened.
    pub damaged_file: Option<String>,
}

/// One side of a comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparedSide {
    /// `None` for the configuration that was read for this comparison.
    pub snapshot: Option<SnapshotEntry>,
    pub taken_unix_millis: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonReport {
    /// For [`save_comparison`], so that a file holds what the user has seen.
    pub id: u64,
    pub before: ComparedSide,
    pub after: ComparedSide,
    pub comparison: Comparison,
}

/// The store is opened by the first command, and again by the next one after a failure.
pub struct Snapshots {
    dir: PathBuf,
    state: Mutex<Opened>,
}

#[derive(Default)]
struct Opened {
    store: Option<SnapshotStore>,
    comparisons: u64,
    last: Option<ComparisonReport>,
}

impl Opened {
    fn store(&mut self, dir: &Path) -> Result<&mut SnapshotStore, SnapshotError> {
        Ok(match &mut self.store {
            Some(store) => store,
            empty => empty.insert(SnapshotStore::open(dir)?),
        })
    }
}

impl Snapshots {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            state: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Opened> {
        self.state.lock().expect("no snapshot command panics")
    }
}

fn read_now() -> Result<(u64, Configuration), SnapshotCommandError> {
    let configuration = trace_net::snapshot::read()
        .map_err(|reason| SnapshotCommandError::AdaptersUnavailable { reason })?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    Ok((
        now.map_or(0, |since| since.as_millis() as u64),
        configuration,
    ))
}

#[tauri::command(async)]
pub fn list_snapshots(
    snapshots: State<'_, Snapshots>,
) -> Result<SnapshotList, SnapshotCommandError> {
    let mut state = snapshots.lock();
    let store = state.store(&snapshots.dir)?;
    Ok(SnapshotList {
        snapshots: store.list().iter().map(SnapshotEntry::from).collect(),
        limit: MAX_SNAPSHOTS,
        damaged_file: store
            .damaged_file()
            .map(|path| path.to_string_lossy().into_owned()),
    })
}

/// Reads the configuration of this Mac and saves it under a name.
#[tauri::command(async)]
pub fn take_snapshot(
    snapshots: State<'_, Snapshots>,
    name: String,
) -> Result<SnapshotEntry, SnapshotCommandError> {
    let mut state = snapshots.lock();
    let store = state.store(&snapshots.dir)?;
    store.check(&name)?;
    let (taken_unix_millis, configuration) = read_now()?;
    let id = store.add(&name, taken_unix_millis, configuration)?;
    Ok(store.get(id)?.into())
}

#[tauri::command(async)]
pub fn delete_snapshot(
    snapshots: State<'_, Snapshots>,
    id: u64,
) -> Result<(), SnapshotCommandError> {
    let mut state = snapshots.lock();
    Ok(state.store(&snapshots.dir)?.delete(id)?)
}

/// Compares a snapshot with a second one, or without `after` with this Mac as it is now.
#[tauri::command(async)]
pub fn compare_snapshots(
    snapshots: State<'_, Snapshots>,
    before: u64,
    after: Option<u64>,
) -> Result<ComparisonReport, SnapshotCommandError> {
    let mut state = snapshots.lock();
    let store = state.store(&snapshots.dir)?;
    let saved = |id| -> Result<(ComparedSide, Configuration), SnapshotCommandError> {
        let snapshot = store.get(id)?;
        let side = ComparedSide {
            snapshot: Some(snapshot.into()),
            taken_unix_millis: snapshot.taken_unix_millis,
        };
        Ok((side, snapshot.configuration.clone()))
    };
    let (before, old) = saved(before)?;
    let (after, new) = match after {
        Some(id) => saved(id)?,
        None => {
            let (taken_unix_millis, configuration) = read_now()?;
            let side = ComparedSide {
                snapshot: None,
                taken_unix_millis,
            };
            (side, configuration)
        }
    };
    state.comparisons += 1;
    let report = ComparisonReport {
        id: state.comparisons,
        before,
        after,
        comparison: compare(&old, &new),
    };
    state.last = Some(report.clone());
    Ok(report)
}

/// Writes the last comparison to a new file in the recordings folder and returns its name.
#[tauri::command(async)]
pub fn save_comparison(
    snapshots: State<'_, Snapshots>,
    folder: State<'_, Folder>,
    id: u64,
    name: String,
) -> Result<String, SnapshotCommandError> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Saved<'a> {
        format: &'static str,
        schema_version: u32,
        app: AppInfo,
        #[serde(flatten)]
        report: &'a ComparisonReport,
    }
    let state = snapshots.lock();
    let report = state.last.as_ref().filter(|report| report.id == id);
    let saved = Saved {
        format: FORMAT,
        schema_version: FORMAT_VERSION,
        app: AppInfo::current(),
        report: report.ok_or(SnapshotCommandError::ComparisonNotFound)?,
    };
    export::save_value(&folder, &name, &saved).map_err(SnapshotCommandError::File)
}
