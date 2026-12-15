//! A second IPv4 address on one physical Ethernet adapter, next to the ones it has.
//!
//! The address lives in a macOS network service of its own, without a router. The service
//! that the adapter already has is never written, so its DHCP or static settings stay as
//! they are. See `docs/adr/0002-secondary-address.md`.
//!
//! TRACE removes only the service it made itself. Its ID is on disk before macOS saves the
//! service, and it is compared with this Mac every time. Nothing is removed on its own
//! after a restart, and nothing at all while the ownership is unclear.

mod journal;
mod plan;

use std::net::Ipv4Addr;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use trace_core::ipv4::Ipv4Cidr;
use trace_core::storage::StorageError;

use crate::change::{
    AdapterIdentity, AdapterSystem, ChangeError, Failure, Observation, ObservedIpv4, PLAN_LIFETIME,
    POLL_INTERVAL, Refusal, Restoration, VERIFY_TIMEOUT, Warning, WriteError, new_id, unix_millis,
};
use journal::Journal;
pub use journal::{OwnershipRecord, RecordState};
use plan::Baseline;
pub(crate) use plan::ownership;

/// What a secondary address needs from the OS in addition.
pub trait SecondarySystem: AdapterSystem {
    /// Saves and applies a new service on the interface of `adapter`. Must check `adapter`
    /// against the hardware once more and touch no other service. Passes the ID of the
    /// service to `own` before anything is saved, and saves nothing if that returns false.
    fn add_service(
        &mut self,
        adapter: &AdapterIdentity,
        service: &NewService,
        own: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), WriteError>;
    /// Removes this service alone. Must refuse unless it is certainly the one TRACE made.
    fn remove_service(&mut self, owned: &OwnedService) -> Result<(), WriteError>;
}

impl<S: SecondarySystem + ?Sized> SecondarySystem for Box<S> {
    fn add_service(
        &mut self,
        adapter: &AdapterIdentity,
        service: &NewService,
        own: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), WriteError> {
        self.as_mut().add_service(adapter, service, own)
    }

    fn remove_service(&mut self, owned: &OwnedService) -> Result<(), WriteError> {
        self.as_mut().remove_service(owned)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewService {
    /// Shown in System Settings. Made from the address, never typed.
    pub name: String,
    pub address: Ipv4Cidr,
}

/// A service that TRACE made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnedService {
    /// The adapter with the service it had before.
    pub adapter: AdapterIdentity,
    pub service_id: String,
    pub service: NewService,
}

/// As typed by the user.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecondaryRequest {
    /// BSD name.
    pub interface: String,
    /// `address/prefix`. A missing prefix is refused, not guessed.
    pub address: String,
    /// The device the address is for. It has to be in the new subnet.
    pub target: Option<String>,
}

/// What the user is asked to confirm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecondaryPlan {
    /// Starts exactly this step, once.
    pub token: String,
    pub expires_in_seconds: u64,
    #[serde(flatten)]
    pub step: PlannedStep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedStep {
    pub kind: StepKind,
    pub adapter: AdapterIdentity,
    /// Service the adapter already has. It is not written.
    pub service_name: Option<String>,
    pub before: ObservedIpv4,
    pub service: NewService,
    /// Subnet that becomes, or no longer is, directly connected through the adapter.
    pub route: Ipv4Cidr,
    /// Interface of the default route, and the DNS servers. Both have to stay.
    pub default_interface: Option<String>,
    pub name_servers: Option<Vec<String>>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StepKind {
    Add,
    Remove,
}

/// Why nothing was planned or written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum SecondaryError {
    /// No change of settings has been confirmed on this Mac yet, see
    /// [`SecondaryManager::apply`].
    WriteLocked,
    AddressInUse {
        interface: String,
    },
    InvalidTarget,
    /// The target is not another usable address of the new subnet.
    TargetOutside,
    /// TRACE keeps track of one address, and that one has to be settled first.
    AlreadyAdded,
    NothingAdded,
    /// Not certainly the service that TRACE made, so TRACE leaves it alone.
    NotOwned {
        ownership: Ownership,
    },
    /// Only a record without its service can be forgotten.
    StillOwned,
    /// The relay could not be stopped, so its address was kept.
    RelayRunning,
    /// macOS refused to prepare the service.
    NotCreated {
        os_error: Option<i32>,
    },
    #[serde(untagged)]
    Change(ChangeError),
}

impl From<ChangeError> for SecondaryError {
    fn from(error: ChangeError) -> Self {
        Self::Change(error)
    }
}

/// The recorded service compared with this Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Ownership {
    InUse,
    /// Saved, but the adapter does not have the address.
    NotInUse,
    /// Not in the current network location, and no adapter has the address.
    NotFound,
    /// The service has other settings or another interface, or it is gone while an adapter
    /// still has the address.
    Changed,
    AdapterMissing,
    /// Other hardware has the interface name now.
    AdapterChanged,
    Unknown,
}

impl Ownership {
    pub fn is_certain(self) -> bool {
        matches!(self, Self::InUse | Self::NotInUse)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecondaryReport {
    pub transaction_id: String,
    #[serde(flatten)]
    pub outcome: SecondaryOutcome,
    /// `None` when the state could not be read or the adapter is gone.
    pub observed: Option<ObservedIpv4>,
    /// The result is as stated, but could not be stored.
    pub record_error: Option<StorageError>,
}

/// Judged by what the OS reported afterwards, not by the result of the write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "outcome",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum SecondaryOutcome {
    /// The adapter has the new address and everything it had before.
    Added,
    /// The write failed, and nothing of it is there.
    NotAdded {
        cause: Failure,
    },
    /// The address was taken back as far as `removal` says.
    AddFailed {
        cause: Failure,
        removal: Restoration,
    },
    Removal {
        result: Restoration,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecondaryState {
    /// The address that TRACE made and that is not settled.
    pub record: Option<OwnershipRecord>,
    pub ownership: Option<Ownership>,
    /// Where an unreadable record was moved. An address may have been left behind.
    pub damaged_record: Option<String>,
}

/// Runs one step at a time, also across instances of the app.
pub struct SecondaryManager<S: SecondarySystem> {
    system: S,
    journal: Journal,
    plan: Option<Pending>,
}

struct Pending {
    token: String,
    request: Request,
    planned: Planned,
    made_at: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Planned {
    step: PlannedStep,
    baseline: Baseline,
}

/// Enough to make the same plan again from a newer observation.
enum Request {
    Add(SecondaryRequest),
    Remove(OwnershipRecord),
}

impl Request {
    fn plan(&self, now: &Observation) -> Result<Planned, SecondaryError> {
        match self {
            Self::Add(request) => plan::add(request, now),
            Self::Remove(record) => plan::remove(&record.owned, now),
        }
    }
}

impl<S: SecondarySystem> SecondaryManager<S> {
    /// Keeps its record in `dir`. Only reads.
    pub fn open(system: S, dir: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            system,
            journal: Journal::open(dir)?,
            plan: None,
        })
    }

    /// Compares the record with this Mac. Writes nothing.
    pub fn state(&mut self) -> SecondaryState {
        let record = self.journal.open_record().cloned();
        let ownership = record.as_ref().map(|record| self.ownership(&record.owned));
        SecondaryState {
            record,
            ownership,
            damaged_record: self
                .journal
                .damaged_file()
                .map(|path| path.to_string_lossy().into_owned()),
        }
    }

    /// Checks a request against this Mac. Replaces an earlier plan.
    pub fn plan_add(
        &mut self,
        request: &SecondaryRequest,
    ) -> Result<SecondaryPlan, SecondaryError> {
        self.plan = None;
        if self.journal.open_record().is_some() {
            return Err(SecondaryError::AlreadyAdded);
        }
        self.make_plan(Request::Add(request.clone()))
    }

    /// The way back, to be confirmed like the addition.
    pub fn plan_remove(&mut self) -> Result<SecondaryPlan, SecondaryError> {
        self.plan = None;
        let record = self.journal.open_record().cloned();
        self.make_plan(Request::Remove(record.ok_or(SecondaryError::NothingAdded)?))
    }

    /// Drops a record whose service TRACE cannot remove. Changes nothing in macOS.
    pub fn forget(&mut self) -> Result<(), SecondaryError> {
        let record = self.journal.open_record().cloned();
        let record = record.ok_or(SecondaryError::NothingAdded)?;
        self.plan = None;
        match self.ownership(&record.owned) {
            Ownership::InUse | Ownership::NotInUse => Err(SecondaryError::StillOwned),
            ownership @ Ownership::Unknown => Err(SecondaryError::NotOwned { ownership }),
            _ => self
                .journal
                .settle(RecordState::Forgotten)
                .map_err(|reason| ChangeError::SnapshotFailed { reason }.into()),
        }
    }

    fn ownership(&mut self, owned: &OwnedService) -> Ownership {
        match self.system.observe() {
            Ok(now) => plan::ownership(&now.inventory, &now.services, owned),
            Err(_) => Ownership::Unknown,
        }
    }

    fn make_plan(&mut self, request: Request) -> Result<SecondaryPlan, SecondaryError> {
        let planned = request.plan(&self.observe()?)?;
        let (token, step) = (new_id(), planned.step.clone());
        self.plan = Some(Pending {
            token: token.clone(),
            request,
            planned,
            made_at: self.system.now(),
        });
        Ok(SecondaryPlan {
            token,
            expires_in_seconds: PLAN_LIFETIME.as_secs(),
            step,
        })
    }

    /// Carries out the plan. The caller states with the token that the user confirmed it.
    /// `Err` means that nothing was written.
    ///
    /// An address is added only with `write_verified`: macOS has been seen to accept a
    /// change from this app before. A removal needs no such proof. Before it, `stop_relay`
    /// has to end everything that sends from the address, and say whether it did.
    pub fn apply(
        &mut self,
        token: &str,
        write_verified: bool,
        stop_relay: impl FnOnce(Ipv4Addr) -> bool,
    ) -> Result<SecondaryReport, SecondaryError> {
        let plan = self.plan.take_if(|plan| plan.token == token);
        let plan = plan.ok_or(ChangeError::PlanRequired)?;
        if self.system.now().saturating_sub(plan.made_at) >= PLAN_LIFETIME {
            return Err(ChangeError::PlanExpired.into());
        }
        if matches!(plan.request, Request::Add(_)) && !write_verified {
            return Err(SecondaryError::WriteLocked);
        }
        let report = self.run(plan, stop_relay);
        self.system.release();
        report
    }

    fn run(
        &mut self,
        plan: Pending,
        stop_relay: impl FnOnce(Ipv4Addr) -> bool,
    ) -> Result<SecondaryReport, SecondaryError> {
        self.system
            .authorize()
            .map_err(|reason| ChangeError::Refused { reason })?;

        // After the authorization, which can take minutes.
        let current = plan.request.plan(&self.observe()?)?;
        if current.step.adapter != plan.planned.step.adapter {
            return Err(ChangeError::AdapterChanged.into());
        }
        if current != plan.planned {
            return Err(ChangeError::StalePlan.into());
        }

        match plan.request {
            Request::Add(_) => self.add(current),
            Request::Remove(record) => {
                if !stop_relay(record.owned.service.address.address()) {
                    return Err(SecondaryError::RelayRunning);
                }
                let result = self
                    .remove(&record.owned, &current.baseline)
                    .map_err(|reason| ChangeError::Refused { reason })?;
                Ok(self.report(&record, SecondaryOutcome::Removal { result }))
            }
        }
    }

    fn add(&mut self, planned: Planned) -> Result<SecondaryReport, SecondaryError> {
        let Planned { step, baseline } = planned;
        let mut saved = None;
        let mut not_stored = None;
        let journal = &mut self.journal;
        let mut own = |service_id: &str| {
            let record = OwnershipRecord {
                transaction_id: new_id(),
                unix_millis: unix_millis(),
                state: RecordState::Pending,
                owned: OwnedService {
                    adapter: step.adapter.clone(),
                    service_id: service_id.to_owned(),
                    service: step.service.clone(),
                },
                service_name: step.service_name.clone(),
                before: step.before.clone(),
            };
            match journal.begin(record.clone()) {
                Ok(()) => saved = Some(record),
                Err(reason) => not_stored = Some(reason),
            }
            not_stored.is_none()
        };
        let written = self
            .system
            .add_service(&step.adapter, &step.service, &mut own);
        if let Some(reason) = not_stored {
            return Err(ChangeError::SnapshotFailed { reason }.into());
        }
        if let Err(WriteError::Refused(reason)) = written {
            // If this fails, the record stays open without a service and can be forgotten.
            let _ = saved.map(|_| self.journal.settle(RecordState::NotAdded));
            return Err(ChangeError::Refused { reason }.into());
        }
        let Some(record) = saved else {
            let os_error = match written {
                Err(WriteError::Failed { os_error }) => os_error,
                _ => None,
            };
            return Err(SecondaryError::NotCreated { os_error });
        };

        let confirmed = match written {
            Err(WriteError::Failed { os_error }) => Err(Failure::WriteFailed { os_error }),
            _ => self.poll(|now| plan::added(now, &record.owned, &baseline)),
        };
        let outcome = match confirmed {
            Ok(()) => SecondaryOutcome::Added,
            Err(cause) => self.take_back(&record.owned, &baseline, cause),
        };
        Ok(self.report(&record, outcome))
    }

    /// Removes a service that could not be confirmed, but only while it certainly is the
    /// one of this step.
    fn take_back(
        &mut self,
        owned: &OwnedService,
        baseline: &Baseline,
        cause: Failure,
    ) -> SecondaryOutcome {
        let unknown = |cause| Restoration::Unknown { cause };
        let removal = match self.system.observe() {
            Err(reason) => unknown(Failure::StateUnavailable { reason }),
            Ok(now) => match plan::ownership(&now.inventory, &now.services, owned) {
                Ownership::NotFound => match plan::removed(&now, owned, baseline) {
                    Ok(()) if matches!(cause, Failure::WriteFailed { .. }) => {
                        return SecondaryOutcome::NotAdded { cause };
                    }
                    Ok(()) => Restoration::Verified,
                    Err(Failure::AdapterLost) => unknown(Failure::AdapterLost),
                    Err(cause) => Restoration::Failed { cause },
                },
                Ownership::InUse | Ownership::NotInUse => self
                    .remove(owned, baseline)
                    .unwrap_or_else(|reason| Restoration::Failed {
                        cause: Failure::Refused { reason },
                    }),
                Ownership::AdapterMissing | Ownership::AdapterChanged => {
                    unknown(Failure::AdapterLost)
                }
                Ownership::Changed | Ownership::Unknown => unknown(Failure::ChangedElsewhere),
            },
        };
        SecondaryOutcome::AddFailed { cause, removal }
    }

    /// `Err` means that macOS declined and the service is still there.
    fn remove(
        &mut self,
        owned: &OwnedService,
        baseline: &Baseline,
    ) -> Result<Restoration, Refusal> {
        let written = match self.system.remove_service(owned) {
            Err(WriteError::Refused(reason)) => return Err(reason),
            Err(WriteError::Failed { os_error }) => Some(Failure::WriteFailed { os_error }),
            Ok(()) => None,
        };
        Ok(match self.poll(|now| plan::removed(now, owned, baseline)) {
            Ok(()) => Restoration::Verified,
            Err(cause @ (Failure::AdapterLost | Failure::StateUnavailable { .. })) => {
                Restoration::Unknown { cause }
            }
            Err(cause) => Restoration::Failed {
                cause: written.unwrap_or(cause),
            },
        })
    }

    /// Waits until macOS shows the wanted state. Ends early only when the adapter is gone.
    fn poll(&mut self, judge: impl Fn(&Observation) -> Result<(), Failure>) -> Result<(), Failure> {
        let start = self.system.now();
        loop {
            let failure = match self.system.observe() {
                Ok(now) => match judge(&now) {
                    Ok(()) => return Ok(()),
                    Err(Failure::AdapterLost) => return Err(Failure::AdapterLost),
                    Err(failure) => failure,
                },
                Err(reason) => Failure::StateUnavailable { reason },
            };
            if self.system.now().saturating_sub(start) >= VERIFY_TIMEOUT {
                return Err(failure);
            }
            self.system.wait(POLL_INTERVAL);
        }
    }

    /// Settles the record, unless the service may still be there.
    fn report(&mut self, record: &OwnershipRecord, outcome: SecondaryOutcome) -> SecondaryReport {
        let state = match outcome {
            SecondaryOutcome::Added => Some(RecordState::Added),
            SecondaryOutcome::NotAdded { .. }
            | SecondaryOutcome::AddFailed {
                removal: Restoration::Verified,
                ..
            } => Some(RecordState::NotAdded),
            SecondaryOutcome::Removal {
                result: Restoration::Verified,
            } => Some(RecordState::Removed),
            SecondaryOutcome::AddFailed { .. } | SecondaryOutcome::Removal { .. } => None,
        };
        let observed = self.system.observe().ok();
        SecondaryReport {
            transaction_id: record.transaction_id.clone(),
            outcome,
            observed: observed.and_then(|now| plan::observed(&now, &record.owned.adapter)),
            record_error: state.and_then(|state| self.journal.settle(state).err()),
        }
    }

    fn observe(&mut self) -> Result<Observation, ChangeError> {
        self.system
            .observe()
            .map_err(|reason| ChangeError::StateUnavailable { reason })
    }
}
