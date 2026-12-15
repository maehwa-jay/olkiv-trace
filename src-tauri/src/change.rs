//! The only way for the UI to change an adapter: a plan, then its confirmation.
//!
//! Captures on the adapter are held just before the first write, not while the
//! administrator dialog is open, and go on when the change has been settled.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::State;
use trace_core::storage::StorageError;
use trace_net::change::{
    AdapterIdentity, AdapterManager, AdapterSystem, ChangeError, ChangePlan, ChangeRecord,
    ChangeReport, ChangeRequest, Ipv4Settings, Observation, RecoveryOffer, Refusal, WriteError,
};
use trace_net::inventory::InventoryError;

use crate::capture::Sessions;

pub type BoxedSystem = Box<dyn AdapterSystem + Send>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum ChangeCommandError {
    /// The file with the original settings cannot be used, so no change is possible.
    RecordUnavailable { reason: StorageError },
    #[serde(untagged)]
    Change(ChangeError),
}

impl From<ChangeError> for ChangeCommandError {
    fn from(error: ChangeError) -> Self {
        Self::Change(error)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeState {
    /// A change that did not end cleanly. It waits for a decision of the user.
    pub recovery: Option<RecoveryOffer>,
    /// The last change with the original settings, however it ended.
    pub last_change: Option<ChangeRecord>,
    /// Where an unreadable record was moved. A change may have been cut short.
    pub damaged_record: Option<String>,
}

/// Opened by the first command. A failed opening is tried again by the next one.
pub struct Changes {
    dir: PathBuf,
    /// Tests pass a simulated Mac here.
    system: Box<dyn Fn() -> BoxedSystem + Send + Sync>,
    sessions: Sessions,
    manager: Mutex<Option<AdapterManager<Holding>>>,
}

impl Changes {
    pub fn new(
        dir: PathBuf,
        system: impl Fn() -> BoxedSystem + Send + Sync + 'static,
        sessions: Sessions,
    ) -> Self {
        Self {
            dir,
            system: Box::new(system),
            sessions,
            manager: Mutex::new(None),
        }
    }

    /// One command at a time. During a change the others wait for its end.
    fn with<T>(
        &self,
        action: impl FnOnce(&mut AdapterManager<Holding>) -> Result<T, ChangeError>,
    ) -> Result<T, ChangeCommandError> {
        // After a panic, the record on disk still says what has to be restored.
        let mut slot = self.manager.lock().unwrap_or_else(PoisonError::into_inner);
        let manager = match &mut *slot {
            Some(manager) => manager,
            empty => {
                let system = Holding {
                    system: (self.system)(),
                    sessions: self.sessions.clone(),
                    held: false,
                };
                let manager = AdapterManager::open(system, &self.dir)
                    .map_err(|reason| ChangeCommandError::RecordUnavailable { reason })?;
                empty.insert(manager)
            }
        };
        Ok(action(manager)?)
    }
}

/// Holds the captures on the adapter from the first write to the end of the change.
struct Holding {
    system: BoxedSystem,
    sessions: Sessions,
    held: bool,
}

impl AdapterSystem for Holding {
    fn now(&self) -> Duration {
        self.system.now()
    }

    fn wait(&mut self, time: Duration) {
        self.system.wait(time);
    }

    fn observe(&mut self) -> Result<Observation, InventoryError> {
        self.system.observe()
    }

    fn authorize(&mut self) -> Result<(), Refusal> {
        self.system.authorize()
    }

    fn release(&mut self) {
        self.system.release();
        if std::mem::take(&mut self.held) {
            self.sessions.resume();
        }
    }

    fn write(
        &mut self,
        adapter: &AdapterIdentity,
        settings: &Ipv4Settings,
    ) -> Result<(), WriteError> {
        if !std::mem::replace(&mut self.held, true) {
            self.sessions.hold(&adapter.interface);
        }
        self.system.write(adapter, settings)
    }
}

/// Reads only. A pending recovery is shown, never started.
#[tauri::command(async)]
pub fn change_state(changes: State<'_, Changes>) -> Result<ChangeState, ChangeCommandError> {
    changes.with(|manager| {
        Ok(ChangeState {
            recovery: manager.recovery(),
            last_change: manager.last_change().cloned(),
            damaged_record: manager
                .damaged_record()
                .map(|path| path.to_string_lossy().into_owned()),
        })
    })
}

/// Checks the request and shows what would change. Writes nothing.
#[tauri::command(async)]
pub fn plan_change(
    changes: State<'_, Changes>,
    request: ChangeRequest,
) -> Result<ChangePlan, ChangeCommandError> {
    changes.with(|manager| manager.plan(&request))
}

/// The same for the way back from a change that did not end cleanly.
#[tauri::command(async)]
pub fn plan_recovery(changes: State<'_, Changes>) -> Result<ChangePlan, ChangeCommandError> {
    changes.with(AdapterManager::plan_recovery)
}

/// Carries out the plan with this token, which the UI sends only after the user has
/// confirmed it. Returns when the result is settled.
#[tauri::command(async)]
pub fn apply_change(
    changes: State<'_, Changes>,
    token: String,
    default_route_approved: bool,
) -> Result<ChangeReport, ChangeCommandError> {
    changes.with(|manager| manager.apply(&token, default_route_approved))
}

/// Keeps the adapter as it is.
#[tauri::command(async)]
pub fn dismiss_recovery(changes: State<'_, Changes>) -> Result<(), ChangeCommandError> {
    changes.with(AdapterManager::dismiss_recovery)
}
