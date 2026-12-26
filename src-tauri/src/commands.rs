//! The commands the UI may call. Each is also listed in `build.rs` and granted in
//! `capabilities/main.json`. No command accepts a path or a program to run. Recordings are
//! named by their file name alone, see `trace_capture::folder`.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSString, NSURL};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Runtime, State};
use trace_capture::export::{self, ExportFormat, Exported, SavedDiagnosis};
use trace_capture::folder::{Folder, FolderEntry, RecordingError};
use trace_capture::generator::{
    GeneratorDesk, GeneratorError, GeneratorGate, GeneratorPlan, GeneratorRequest, GeneratorStatus,
};
use trace_capture::record::RecordingStatus;
use trace_capture::relay::{
    RelayDesk, RelayError, RelayGate, RelayPlan, RelayRequest, RelayStatus,
};
use trace_capture::session::SessionStats;
use trace_core::AppInfo;
use trace_core::diagnosis::{self, Diagnosis, Observations};
use trace_core::events::EventLog;
use trace_core::profile::{ImportCandidate, ProfileInput, ProfileStore, StoreError, StoredProfile};
use trace_net::inventory::{self, InventoryError, NicInventory};
use trace_net::ports::{self, PortOwner};
use trace_net::route::{self, Neighbor, RouteAnswer, RouteEntry, RouteError};
use trace_net::scan::{
    PingOffer, PingReport, PingRequest, ScanError, ScanOffer, ScanReport, ScanRequest, Scanner,
    TcpOffer, TcpReport, TcpRequest,
};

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

/// The IPv4 routes of the kernel. This and the next two commands send nothing.
#[tauri::command(async)]
pub fn read_routes() -> Result<Vec<RouteEntry>, RouteError> {
    route::read()
}

/// The ARP cache of the kernel.
#[tauri::command(async)]
pub fn read_neighbors() -> Result<Vec<Neighbor>, RouteError> {
    route::neighbors()
}

/// Asks the kernel, not the network, which way a packet to `target` would take.
#[tauri::command(async)]
pub fn lookup_route(target: String) -> Result<RouteAnswer, RouteError> {
    route::lookup(&target)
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

/// Either half of an export can fail: reading the profiles or writing the file.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum ProfileExportError {
    Profiles(StoreError),
    File(RecordingError),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileExport {
    /// Only for display.
    pub folder: String,
    pub file: String,
}

/// Writes the profiles to a new file in the recordings folder.
#[tauri::command(async)]
pub fn export_profiles(
    profiles: State<'_, Profiles>,
    folder: State<'_, Folder>,
    ids: Vec<u64>,
    name: String,
) -> Result<ProfileExport, ProfileExportError> {
    let document = profiles
        .with(|store| store.export(&ids))
        .map_err(ProfileExportError::Profiles)?;
    Ok(ProfileExport {
        file: export::save_json(&folder, &name, document.as_bytes())
            .map_err(ProfileExportError::File)?,
        folder: folder.path().to_string_lossy().into_owned(),
    })
}

/// Shows what an import of this document would add. Saves nothing.
#[tauri::command(async)]
pub fn preview_profile_import(
    profiles: State<'_, Profiles>,
    document: String,
) -> Result<Vec<ImportCandidate>, StoreError> {
    profiles.with(|store| store.preview_import(&document))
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

/// The programs of this user that hold a UDP port. Reads only.
#[tauri::command(async)]
pub fn port_owners(port: u16) -> Vec<PortOwner> {
    ports::udp_owners(port)
}

/// The only way for the UI to send what a capture receives to another device. Nothing is
/// stored, so no relay exists after a start of the app.
pub struct Relays(Mutex<RelayDesk>);

impl Relays {
    pub fn new(gate: impl RelayGate) -> Self {
        Self(Mutex::new(RelayDesk::new(gate)))
    }

    fn lock(&self) -> MutexGuard<'_, RelayDesk> {
        self.0.lock().expect("no relay command panics")
    }
}

/// Checks the path from a running capture to the destination and shows it. Sends nothing.
#[tauri::command(async)]
pub fn plan_relay(
    sessions: State<'_, Sessions>,
    relays: State<'_, Relays>,
    session_id: u64,
    request: RelayRequest,
) -> Result<RelayPlan, RelayError> {
    let source = sessions.relay_source(session_id)?;
    relays.lock().plan(session_id, &source, request)
}

/// Starts the relay of the plan with this token, which the UI sends only after the user
/// has confirmed the destination.
#[tauri::command(async)]
pub fn start_relay(
    sessions: State<'_, Sessions>,
    relays: State<'_, Relays>,
    token: String,
) -> Result<RelayStatus, RelayError> {
    let prepared = relays.lock().prepare(&token)?;
    sessions.start_relay(prepared)
}

/// Returns after the last datagram. The capture goes on. Harmless without a relay.
#[tauri::command(async)]
pub fn stop_relay(sessions: State<'_, Sessions>, session_id: u64) -> Option<RelayStatus> {
    sessions.stop_relay(session_id)
}

/// The only way for the UI to send a test signal. Nothing is stored, as for [`Relays`].
pub struct Generators(Mutex<GeneratorDesk>);

impl Generators {
    pub fn new(gate: impl GeneratorGate) -> Self {
        Self(Mutex::new(GeneratorDesk::new(gate)))
    }

    fn lock(&self) -> MutexGuard<'_, GeneratorDesk> {
        self.0.lock().expect("no generator command panics")
    }
}

/// Checks the destination and the values of a test signal and shows them. Sends nothing.
#[tauri::command(async)]
pub fn plan_generator(
    sessions: State<'_, Sessions>,
    generators: State<'_, Generators>,
    request: GeneratorRequest,
) -> Result<GeneratorPlan, GeneratorError> {
    let page = sessions.generator_page()?;
    generators.lock().plan(page, request)
}

/// Starts the signal of the plan with this token, which the UI sends only after the user
/// has confirmed the destination.
#[tauri::command(async)]
pub fn start_generator(
    sessions: State<'_, Sessions>,
    generators: State<'_, Generators>,
    token: String,
) -> Result<GeneratorStatus, GeneratorError> {
    let prepared = generators.lock().prepare(&token)?;
    sessions.start_generator(prepared)
}

/// Returns after the last packet. Harmless when nothing runs.
#[tauri::command(async)]
pub fn stop_generator(sessions: State<'_, Sessions>) -> Option<GeneratorStatus> {
    sessions.stop_generator()
}

/// The running or the last test signal since the page was loaded.
#[tauri::command(async)]
pub fn generator_status(sessions: State<'_, Sessions>) -> Option<GeneratorStatus> {
    sessions.generator_status()
}

/// Records a running session into a new file of the recordings folder.
#[tauri::command(async)]
pub fn start_recording(
    sessions: State<'_, Sessions>,
    folder: State<'_, Folder>,
    session_id: u64,
    name: String,
    max_bytes: u64,
) -> Result<RecordingStatus, SessionError> {
    sessions.start_recording(session_id, &folder, &name, max_bytes)
}

/// Returns once the file is complete. The capture goes on.
#[tauri::command(async)]
pub fn stop_recording(
    sessions: State<'_, Sessions>,
    session_id: u64,
) -> Result<RecordingStatus, SessionError> {
    sessions.stop_recording(session_id)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingList {
    /// Only for display.
    pub folder: String,
    pub files: Vec<FolderEntry>,
}

#[tauri::command(async)]
pub fn list_recordings(folder: State<'_, Folder>) -> Result<RecordingList, RecordingError> {
    Ok(RecordingList {
        folder: folder.path().to_string_lossy().into_owned(),
        files: folder.list()?,
    })
}

/// Writes a new file next to the recording.
#[tauri::command(async)]
pub fn export_recording(
    folder: State<'_, Folder>,
    file: String,
    format: ExportFormat,
) -> Result<Exported, RecordingError> {
    export::export(&folder, &file, format)
}

/// Selects the file in Finder. Nothing is opened.
#[tauri::command(async)]
pub fn reveal_recording<R: Runtime>(
    app: AppHandle<R>,
    folder: State<'_, Folder>,
    file: String,
) -> Result<(), RecordingError> {
    let (_, _, path) = folder.find(&file)?;
    let path = path.to_string_lossy().into_owned();
    // This fails only while the app quits.
    let _ = app.run_on_main_thread(move || {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path));
        NSWorkspace::sharedWorkspace()
            .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
    });
    Ok(())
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

/// The same for a ping that repeats once per second.
#[tauri::command(async)]
pub fn offer_ping(scans: State<'_, Scans>, request: PingRequest) -> Result<PingOffer, ScanError> {
    scans.lock().offer_ping(&request)
}

/// The same for TCP ports of one address.
#[tauri::command(async)]
pub fn offer_tcp_check(
    scans: State<'_, Scans>,
    request: TcpRequest,
) -> Result<TcpOffer, ScanError> {
    scans.lock().offer_tcp(&request)
}

/// Starts the scan, ping or port check of the offer with this token, which the UI sends
/// only after the user has approved it. Returns its ID.
#[tauri::command(async)]
pub fn start_scan(scans: State<'_, Scans>, token: String) -> Result<u64, ScanError> {
    scans.lock().start(&token)
}

/// The running or the last scan.
#[tauri::command(async)]
pub fn scan_report(scans: State<'_, Scans>) -> Option<ScanReport> {
    scans.lock().report()
}

#[tauri::command(async)]
pub fn ping_report(scans: State<'_, Scans>) -> Option<PingReport> {
    scans.lock().ping_report()
}

#[tauri::command(async)]
pub fn tcp_report(scans: State<'_, Scans>) -> Option<TcpReport> {
    scans.lock().tcp_report()
}

/// Ends the running scan, ping or port check, and returns after its last probe. Harmless
/// when nothing runs.
#[tauri::command(async)]
pub fn cancel_scan(scans: State<'_, Scans>) -> Option<ScanReport> {
    scans.cancel()
}

/// Answers from the observations alone. Reads nothing and sends nothing.
#[tauri::command(async)]
pub fn diagnose(observations: Observations) -> Diagnosis {
    diagnosis::diagnose(&observations)
}

/// Writes the observations, their diagnosis and the event log to a new file in the recordings
/// folder, and returns its name. Reads nothing else and sends nothing.
#[tauri::command(async)]
pub fn save_diagnosis(
    folder: State<'_, Folder>,
    name: String,
    observations: Observations,
    events: Option<EventLog>,
) -> Result<String, RecordingError> {
    let events = events.unwrap_or_default();
    export::save_diagnosis(&folder, &name, &observations, &events)
}

/// Reads a diagnosis that was saved in the recordings folder, as it was saved. Changes nothing
/// and sends nothing.
#[tauri::command(async)]
pub fn read_diagnosis(
    folder: State<'_, Folder>,
    file: String,
) -> Result<SavedDiagnosis, RecordingError> {
    export::read_diagnosis(&folder, &file)
}
