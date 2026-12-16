//! The only way for the UI to change an adapter or to add an address to it: a plan, then
//! its confirmation.
//!
//! Captures on the adapter are held just before the first write, not while the
//! administrator dialog is open, and go on when the change has been settled. A relay or a
//! test generator that uses the adapter ends there, and only the user starts it again.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::State;
use trace_core::storage::StorageError;
use trace_net::change::{
    AdapterIdentity, AdapterManager, AdapterSystem, ChangeError, ChangePlan, ChangeRecord,
    ChangeReport, ChangeRequest, Ipv4Settings, Observation, RecordState, RecoveryOffer, Refusal,
    WriteError,
};
use trace_net::inventory::InventoryError;
use trace_net::secondary::{
    NewService, OwnedService, SecondaryError, SecondaryManager, SecondaryPlan, SecondaryReport,
    SecondaryRequest, SecondaryState, SecondarySystem,
};

use crate::capture::Sessions;

pub type BoxedSystem = Box<dyn SecondarySystem + Send>;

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
    #[serde(untagged)]
    Secondary(SecondaryError),
}

impl From<ChangeError> for ChangeCommandError {
    fn from(error: ChangeError) -> Self {
        Self::Change(error)
    }
}

impl From<SecondaryError> for ChangeCommandError {
    fn from(error: SecondaryError) -> Self {
        Self::Secondary(error)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecondaryOverview {
    #[serde(flatten)]
    pub state: SecondaryState,
    /// Whether an address can be added, see [`Managers::write_verified`].
    pub write_verified: bool,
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

/// Both kinds of change, behind one lock, so that only one runs at a time.
struct Managers {
    change: AdapterManager<Holding>,
    secondary: SecondaryManager<Holding>,
}

impl Managers {
    /// Whether macOS accepted the last change of settings from this app and showed it in
    /// use. Until then nobody knows that the way through the administrator dialog works
    /// here, so no address is added. See `docs/adr/0002-secondary-address.md`.
    fn write_verified(&self) -> bool {
        let last = self.change.last_change();
        last.is_some_and(|change| change.state == RecordState::Applied)
    }
}

/// Opened by the first command. A failed opening is tried again by the next one.
pub struct Changes {
    dir: PathBuf,
    /// Tests pass a simulated Mac here.
    system: Box<dyn Fn() -> BoxedSystem + Send + Sync>,
    sessions: Sessions,
    managers: Mutex<Option<Managers>>,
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
            managers: Mutex::new(None),
        }
    }

    /// One command at a time. During a change the others wait for its end.
    fn with<T, E: Into<ChangeCommandError>>(
        &self,
        action: impl FnOnce(&mut Managers) -> Result<T, E>,
    ) -> Result<T, ChangeCommandError> {
        // After a panic, the record on disk still says what has to be restored.
        let mut slot = self.managers.lock().unwrap_or_else(PoisonError::into_inner);
        let managers = match &mut *slot {
            Some(managers) => managers,
            empty => {
                let system = || Holding {
                    system: (self.system)(),
                    sessions: self.sessions.clone(),
                    held: false,
                };
                let unavailable = |reason| ChangeCommandError::RecordUnavailable { reason };
                empty.insert(Managers {
                    change: AdapterManager::open(system(), &self.dir).map_err(unavailable)?,
                    secondary: SecondaryManager::open(system(), &self.dir).map_err(unavailable)?,
                })
            }
        };
        action(managers).map_err(Into::into)
    }
}

/// Holds the captures on the adapter from the first write to the end of the change.
struct Holding {
    system: BoxedSystem,
    sessions: Sessions,
    held: bool,
}

impl Holding {
    fn hold(&mut self, adapter: &AdapterIdentity) {
        if !std::mem::replace(&mut self.held, true) {
            self.sessions.hold(&adapter.interface);
        }
    }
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
        self.hold(adapter);
        self.system.write(adapter, settings)
    }
}

impl SecondarySystem for Holding {
    fn add_service(
        &mut self,
        adapter: &AdapterIdentity,
        service: &NewService,
        own: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), WriteError> {
        self.hold(adapter);
        self.system.add_service(adapter, service, own)
    }

    fn remove_service(&mut self, owned: &OwnedService) -> Result<(), WriteError> {
        self.hold(&owned.adapter);
        self.system.remove_service(owned)
    }
}

/// Reads only. A pending recovery is shown, never started.
#[tauri::command(async)]
pub fn change_state(changes: State<'_, Changes>) -> Result<ChangeState, ChangeCommandError> {
    changes.with(
        |Managers {
             change: manager, ..
         }| {
            Ok::<_, ChangeError>(ChangeState {
                recovery: manager.recovery(),
                last_change: manager.last_change().cloned(),
                damaged_record: manager
                    .damaged_record()
                    .map(|path| path.to_string_lossy().into_owned()),
            })
        },
    )
}

/// Checks the request and shows what would change. Writes nothing.
#[tauri::command(async)]
pub fn plan_change(
    changes: State<'_, Changes>,
    request: ChangeRequest,
) -> Result<ChangePlan, ChangeCommandError> {
    changes.with(|managers| managers.change.plan(&request))
}

/// The same for the way back from a change that did not end cleanly.
#[tauri::command(async)]
pub fn plan_recovery(changes: State<'_, Changes>) -> Result<ChangePlan, ChangeCommandError> {
    changes.with(|managers| managers.change.plan_recovery())
}

/// Carries out the plan with this token, which the UI sends only after the user has
/// confirmed it. Returns when the result is settled.
#[tauri::command(async)]
pub fn apply_change(
    changes: State<'_, Changes>,
    token: String,
    default_route_approved: bool,
) -> Result<ChangeReport, ChangeCommandError> {
    changes.with(|managers| managers.change.apply(&token, default_route_approved))
}

/// Keeps the adapter as it is.
#[tauri::command(async)]
pub fn dismiss_recovery(changes: State<'_, Changes>) -> Result<(), ChangeCommandError> {
    changes.with(|managers| managers.change.dismiss_recovery())
}

/// Compares the address that TRACE added with this Mac. Reads only.
#[tauri::command(async)]
pub fn secondary_state(
    changes: State<'_, Changes>,
) -> Result<SecondaryOverview, ChangeCommandError> {
    changes.with(|managers| {
        Ok::<_, ChangeError>(SecondaryOverview {
            state: managers.secondary.state(),
            write_verified: managers.write_verified(),
        })
    })
}

/// Checks an additional address and shows what would change. Writes nothing.
#[tauri::command(async)]
pub fn plan_secondary(
    changes: State<'_, Changes>,
    request: SecondaryRequest,
) -> Result<SecondaryPlan, ChangeCommandError> {
    changes.with(|managers| {
        // The recovery needs the adapter with its one service.
        if managers.change.recovery().is_some() {
            return Err(ChangeError::RecoveryPending.into());
        }
        managers.secondary.plan_add(&request)
    })
}

/// The same for taking the address away again. There is nothing to choose: TRACE removes
/// only what it has on record.
#[tauri::command(async)]
pub fn plan_secondary_removal(
    changes: State<'_, Changes>,
) -> Result<SecondaryPlan, ChangeCommandError> {
    changes.with(|managers| managers.secondary.plan_remove())
}

/// Carries out the plan with this token, like [`apply_change`].
#[tauri::command(async)]
pub fn apply_secondary(
    changes: State<'_, Changes>,
    token: String,
) -> Result<SecondaryReport, ChangeCommandError> {
    changes.with(|managers| {
        let verified = managers.write_verified();
        managers.secondary.apply(&token, verified, |address| {
            changes.sessions.stop_senders_on(address);
            true
        })
    })
}

/// Drops the record of an address that TRACE cannot remove. Changes nothing in macOS.
#[tauri::command(async)]
pub fn forget_secondary(changes: State<'_, Changes>) -> Result<(), ChangeCommandError> {
    changes.with(|managers| managers.secondary.forget())
}
