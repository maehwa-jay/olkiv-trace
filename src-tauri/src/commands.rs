//! The commands the UI may call. Each is also listed in `build.rs` and granted in
//! `capabilities/main.json`. No command accepts a path or a program to run.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;
use trace_capture::session::SessionStats;
use trace_core::AppInfo;
use trace_core::profile::{ProfileInput, ProfileStore, StoreError, StoredProfile};
use trace_net::inventory::{self, InventoryError, NicInventory};
use trace_net::scan::{ScanError, ScanOffer, ScanReport, ScanRequest, Scanner};

use crate::capture::{CaptureBatch, CaptureRequest, SessionError, Sessions};

/// The UI calls this once it has mounted, so the log line marks a working window.
#[tauri::command]
pub fn app_info() -> AppInfo {
    eprintln!("[trace] ui ready");
    AppInfo::current()
}

// `async` keeps the commands below off the main thread, which draws the window.

#[tauri::command(async)]
pub fn list_nics() -> Result<NicInventory, InventoryError> {
    inventory::read()
}

/// Opened by the first profile command. A failed opening is tried again by the next one,
/// because another instance may have released the store since.
pub struct Profiles {
    dir: PathBuf,
    store: Mutex<Option<ProfileStore>>,
}

impl Profiles {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            store: Mutex::new(None),
        }
    }

    fn with<T>(
        &self,
        action: impl FnOnce(&mut ProfileStore) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut slot = self.store.lock().expect("no profile command panics");
        let store = match &mut *slot {
            Some(store) => store,
            empty => empty.insert(ProfileStore::open(&self.dir)?),
        };
        action(store)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileList {
    pub profiles: Vec<StoredProfile>,
    /// Where a damaged profile file was moved when the store was opened.
    pub damaged_file: Option<String>,
}

#[tauri::command(async)]
pub fn list_profiles(profiles: State<'_, Profiles>) -> Result<ProfileList, StoreError> {
    profiles.with(|store| {
        Ok(ProfileList {
            profiles: store.list().to_vec(),
            damaged_file: store
                .damaged_file()
                .map(|path| path.to_string_lossy().into_owned()),
        })
    })
}

#[tauri::command(async)]
pub fn create_profile(
    profiles: State<'_, Profiles>,
    input: ProfileInput,
) -> Result<u64, StoreError> {
    profiles.with(|store| store.create(input))
}

#[tauri::command(async)]
pub fn update_profile(
    profiles: State<'_, Profiles>,
    id: u64,
    input: ProfileInput,
) -> Result<(), StoreError> {
    profiles.with(|store| store.update(id, input))
}

#[tauri::command(async)]
pub fn delete_profile(profiles: State<'_, Profiles>, id: u64) -> Result<(), StoreError> {
    profiles.with(|store| store.delete(id))
}

#[tauri::command(async)]
pub fn export_profiles(profiles: State<'_, Profiles>, ids: Vec<u64>) -> Result<String, StoreError> {
    profiles.with(|store| store.export(&ids))
}

#[tauri::command(async)]
pub fn import_profiles(
    profiles: State<'_, Profiles>,
    document: String,
) -> Result<Vec<u64>, StoreError> {
    profiles.with(|store| store.import(&document))
}

/// Returns the session ID. Batches may arrive before it does.
#[tauri::command(async)]
pub fn start_capture(
    sessions: State<'_, Sessions>,
    request: CaptureRequest,
    on_batch: Channel<CaptureBatch>,
) -> Result<u64, SessionError> {
    sessions.start(request, move |batch| {
        // This fails only when the window is gone, and then nobody needs the batch.
        let _ = on_batch.send(batch);
    })
}

/// Reports that the UI has handled a batch. An acknowledgement for a session that has
/// ended in the meantime is normal and has no effect.
#[tauri::command(async)]
pub fn ack_batch(sessions: State<'_, Sessions>, session_id: u64, batch: u64) {
    sessions.ack(session_id, batch);
}

/// Ends the session and forgets its ID, also when the capture had already failed.
#[tauri::command(async)]
pub fn stop_capture(
    sessions: State<'_, Sessions>,
    session_id: u64,
) -> Result<SessionStats, SessionError> {
    sessions.stop(session_id)
}

/// The only way for the UI to send probes.
#[derive(Default)]
pub struct Scans(Mutex<Scanner>);

impl Scans {
    fn lock(&self) -> MutexGuard<'_, Scanner> {
        self.0.lock().expect("no scan command panics")
    }

    pub fn cancel(&self) -> Option<ScanReport> {
        self.lock().cancel()
    }
}

/// Lists the exact addresses of a ping or scan for approval. Sends nothing.
#[tauri::command(async)]
pub fn offer_scan(scans: State<'_, Scans>, request: ScanRequest) -> Result<ScanOffer, ScanError> {
    scans.lock().offer(&request)
}

/// Probes the addresses of the offer with this token, which the UI sends only after the
/// user has approved them. Returns the scan ID.
#[tauri::command(async)]
pub fn start_scan(scans: State<'_, Scans>, token: String) -> Result<u64, ScanError> {
    scans.lock().start(&token)
}

/// The running or the last scan.
#[tauri::command(async)]
pub fn scan_report(scans: State<'_, Scans>) -> Option<ScanReport> {
    scans.lock().report()
}

/// Returns after the last probe. Harmless without a scan.
#[tauri::command(async)]
pub fn cancel_scan(scans: State<'_, Scans>) -> Option<ScanReport> {
    scans.cancel()
}
