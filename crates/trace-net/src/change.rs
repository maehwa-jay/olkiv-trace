//! Changing the IPv4 settings of one physical Ethernet adapter.
//!
//! [`AdapterManager::plan`] changes nothing. It returns what would change and a token, and
//! only [`AdapterManager::apply`] with that token writes, once. The original settings are
//! on disk before the write. A change that cannot be confirmed is taken back, and one that
//! was cut short is offered for recovery at the next start, never recovered on its own.

mod journal;
pub(crate) mod plan;

use std::net::Ipv4Addr;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use trace_core::ipv4::{CidrError, Ipv4Cidr};
use trace_core::storage::StorageError;

use crate::icmp::random;
use crate::inventory::{AdapterKind, InventoryError, Ipv4Assignment, LinkState, NicInventory};
use journal::Journal;
pub use journal::{ChangeRecord, RecordState};
use plan::Check;

/// How long a plan can be confirmed.
pub const PLAN_LIFETIME: Duration = Duration::from_secs(60);
/// How long the OS may take to show new settings in use, or a DHCP server to answer.
pub const VERIFY_TIMEOUT: Duration = Duration::from_secs(15);

pub(crate) const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// What a change needs from the OS.
pub trait AdapterSystem {
    /// A clock that never goes back and also runs while the Mac sleeps.
    fn now(&self) -> Duration;
    fn wait(&mut self, time: Duration);
    fn observe(&mut self) -> Result<Observation, InventoryError>;
    /// Asks for permission to write, which can take as long as the user needs. Writes
    /// nothing.
    fn authorize(&mut self) -> Result<(), Refusal>;
    /// Gives the permission back. Called at the end of every change, whatever came of it.
    fn release(&mut self);
    /// Saves and applies the IPv4 settings of one service. Must check `adapter` against
    /// the hardware once more and touch nothing else.
    fn write(
        &mut self,
        adapter: &AdapterIdentity,
        settings: &Ipv4Settings,
    ) -> Result<(), WriteError>;
}

impl<S: AdapterSystem + ?Sized> AdapterSystem for Box<S> {
    fn now(&self) -> Duration {
        self.as_ref().now()
    }

    fn wait(&mut self, time: Duration) {
        self.as_mut().wait(time);
    }

    fn observe(&mut self) -> Result<Observation, InventoryError> {
        self.as_mut().observe()
    }

    fn authorize(&mut self) -> Result<(), Refusal> {
        self.as_mut().authorize()
    }

    fn release(&mut self) {
        self.as_mut().release();
    }

    fn write(
        &mut self,
        adapter: &AdapterIdentity,
        settings: &Ipv4Settings,
    ) -> Result<(), WriteError> {
        self.as_mut().write(adapter, settings)
    }
}

/// The network state at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub inventory: NicInventory,
    /// Every IPv4 route in use.
    pub routes: Vec<Route>,
    pub services: Vec<ServiceDetails>,
    /// Whether somebody controls this Mac over the network. `None` means unknown.
    pub remote_session: Option<bool>,
    /// DNS servers in use, in order. `None` means unknown.
    pub name_servers: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub destination: Ipv4Addr,
    pub prefix: u8,
    pub interface: String,
}

/// What [`crate::inventory::NetworkService`] leaves out, but a change has to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceDetails {
    pub service_id: String,
    pub dhcp_client_id: Option<String>,
    /// Whether the service holds a DHCP lease now. `None` means unknown.
    pub dhcp_lease: Option<bool>,
    /// IPv4 settings that [`Ipv4Settings`] cannot express, so a change would lose them.
    pub unsupported: Vec<String>,
}

/// The only settings that can be written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "method",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Ipv4Settings {
    Dhcp {
        /// Never from a request, only what macOS had saved for this service.
        client_id: Option<String>,
    },
    Static {
        address: Ipv4Cidr,
        router: Option<Ipv4Addr>,
    },
}

impl Ipv4Settings {
    /// Whether an adapter can have the address and reach the router directly. A client ID
    /// has to be plain text that fits into a DHCP option.
    pub fn is_valid(&self) -> bool {
        match *self {
            Self::Dhcp { ref client_id } => client_id.as_ref().is_none_or(|id| {
                (1..=254).contains(&id.len()) && !id.chars().any(char::is_control)
            }),
            Self::Static { address, router } => {
                address.is_usable_host()
                    && router.is_none_or(|router| {
                        address.contains(router)
                            && router != address.address()
                            && Ipv4Cidr::new(router, address.prefix())
                                .is_some_and(Ipv4Cidr::is_usable_host)
                    })
            }
        }
    }
}

/// The hardware and the service that a plan is bound to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterIdentity {
    pub interface: String,
    pub fingerprint: String,
    pub service_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeRequest {
    /// BSD name.
    pub interface: String,
    pub settings: RequestedSettings,
}

/// Settings as typed by the user.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "method",
    rename_all = "SCREAMING_SNAKE_CASE",
    deny_unknown_fields
)]
pub enum RequestedSettings {
    // A struct, because serde would accept unknown fields for a unit variant.
    Dhcp {},
    Static {
        /// `address/prefix`.
        address: String,
        router: Option<String>,
    },
}

/// What the user is asked to confirm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePlan {
    /// Starts exactly this change, once.
    pub token: String,
    pub expires_in_seconds: u64,
    #[serde(flatten)]
    pub change: PlannedChange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedChange {
    pub kind: ChangeKind,
    pub adapter: AdapterIdentity,
    pub service_name: Option<String>,
    pub before: ObservedIpv4,
    pub desired: Ipv4Settings,
    /// Needs an approval of its own.
    pub default_route: Option<DefaultRouteEffect>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ChangeKind {
    Change,
    /// Back to the original settings of a change that did not end cleanly.
    Recovery,
}

/// IPv4 of one adapter as the OS reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObservedIpv4 {
    /// Saved settings. `None` when [`Ipv4Settings`] cannot express them.
    pub settings: Option<Ipv4Settings>,
    /// Addresses in use, whatever the settings say.
    pub addresses: Vec<Ipv4Assignment>,
    pub gateway: Option<Ipv4Addr>,
    pub default_route: bool,
    pub dhcp_lease: Option<bool>,
}

/// What can happen to the route to all other networks, and with it to Internet access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DefaultRouteEffect {
    MayBeAdded,
    MayBeRemoved,
    MayChange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Warning {
    /// The name servers come, or came, with the DHCP lease.
    DnsMayChange,
    /// Allowed on a closed network, but the address belongs to somebody on the Internet.
    PublicAddress,
    /// Settings of an adapter that is not in use now. Both cannot be connected.
    SavedSubnetOverlap {
        service: String,
    },
    /// Only in a recovery, which is not refused for it.
    SubnetOverlap {
        interface: String,
    },
    RemoteSessionUnknown,
}

/// Why nothing was planned or written. The OS settings are untouched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum ChangeError {
    InvalidAddress {
        reason: CidrError,
    },
    /// Not an address, or not another usable host of the same subnet.
    InvalidRouter,
    StateUnavailable {
        reason: InventoryError,
    },
    AdapterNotFound,
    NotEthernet {
        kind: AdapterKind,
    },
    /// No hardware address of its own, so the adapter could be mistaken for another.
    NoIdentity,
    LinkNotUp {
        link: LinkState,
    },
    /// The adapter needs exactly one enabled service.
    AmbiguousService {
        enabled: usize,
    },
    SeveralAddresses,
    /// The original settings could not be restored faithfully.
    UnsupportedSettings,
    /// The adapter does not use its saved address, so the original state is unclear.
    SettingsNotInUse,
    RemoteSession,
    SubnetOverlap {
        interface: String,
    },
    /// The adapter has these settings already.
    NoChange,
    /// No plan has this token: never made, already used, or replaced by a newer one.
    PlanRequired,
    PlanExpired,
    DefaultRouteApprovalRequired,
    /// Other hardware or another service than in the plan.
    AdapterChanged,
    /// The same adapter, but its state or the other networks differ from the plan.
    StalePlan,
    Refused {
        reason: Refusal,
    },
    /// The original settings could not be stored, so nothing was written.
    SnapshotFailed {
        reason: StorageError,
    },
    /// An earlier change did not end cleanly and has to be settled first.
    RecoveryPending,
    NothingToRecover,
}

/// Why the OS side declined. It wrote nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Refusal {
    PermissionDenied,
    /// Another program is changing the network settings.
    SettingsBusy,
    AdapterChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    Refused(Refusal),
    /// Settings may have been saved or applied before the failure.
    Failed {
        os_error: Option<i32>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeReport {
    pub transaction_id: String,
    #[serde(flatten)]
    pub outcome: ChangeOutcome,
    /// State after the change. `None` when it could not be read or the adapter is gone.
    pub observed: Option<ObservedIpv4>,
    /// The result is as stated, but could not be stored. The next start will offer a
    /// recovery although none may be needed.
    pub record_error: Option<StorageError>,
}

/// Judged by what the OS reported afterwards, not by the result of the write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "outcome",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum ChangeOutcome {
    /// The adapter uses the static address. Says nothing about reaching a device.
    StaticInUse,
    DhcpWithLease,
    /// DHCP is set, but no lease was seen in time.
    DhcpWithoutLease,
    /// The write failed and the original state is still there.
    NotApplied {
        cause: Failure,
    },
    /// The change failed and was taken back as far as `rollback` says.
    Failed {
        cause: Failure,
        rollback: Restoration,
    },
    Recovery {
        result: Restoration,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Restoration {
    /// The original settings are saved and in use again.
    Verified,
    /// The adapter does not have its original settings.
    Failed {
        cause: Failure,
    },
    Unknown {
        cause: Failure,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Failure {
    Refused {
        reason: Refusal,
    },
    WriteFailed {
        os_error: Option<i32>,
    },
    /// Unplugged, replaced, or its service was removed.
    AdapterLost,
    StateUnavailable {
        reason: InventoryError,
    },
    /// The OS does not have the settings that were written.
    NotSaved,
    /// The settings are saved, but the adapter does not use them.
    NotInUse,
    /// Something that a secondary address must not touch is gone or different: an address,
    /// the router, DHCP, the default route or the DNS servers.
    OriginalAffected,
    /// The settings are neither the original nor the desired ones, so something else
    /// changed them. They were left as they are.
    ChangedElsewhere,
}

/// A change that did not end cleanly, next to what the adapter has now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryOffer {
    pub record: ChangeRecord,
    pub current: CurrentState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CurrentState {
    Original,
    Desired,
    Other,
    /// The adapter of the record is not connected, or its service is gone.
    AdapterMissing,
    Unknown,
}

/// Runs one change at a time, also across instances of the app.
pub struct AdapterManager<S: AdapterSystem> {
    system: S,
    journal: Journal,
    plan: Option<Pending>,
}

struct Pending {
    token: String,
    request: Request,
    change: PlannedChange,
    made_at: Duration,
}

/// Enough to make the same plan again from a newer observation.
enum Request {
    Change(ChangeRequest),
    Recovery(ChangeRecord),
}

impl Request {
    fn plan(&self, observation: &Observation) -> Result<PlannedChange, ChangeError> {
        match self {
            Self::Change(request) => plan::change(request, observation),
            Self::Recovery(record) => plan::recovery(record, observation),
        }
    }
}

impl<S: AdapterSystem> AdapterManager<S> {
    /// Keeps its record in `dir`. Only reads: a pending recovery waits for the user.
    pub fn open(system: S, dir: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            system,
            journal: Journal::open(dir)?,
            plan: None,
        })
    }

    /// The last change with its original settings, however it ended.
    pub fn last_change(&self) -> Option<&ChangeRecord> {
        self.journal.record()
    }

    /// Where a record went that could not be read. A change may have been cut short.
    pub fn damaged_record(&self) -> Option<&Path> {
        self.journal.damaged_file()
    }

    /// Checks a request against this Mac. Replaces an earlier plan.
    pub fn plan(&mut self, request: &ChangeRequest) -> Result<ChangePlan, ChangeError> {
        self.plan = None;
        if self.journal.pending().is_some() {
            return Err(ChangeError::RecoveryPending);
        }
        self.make_plan(Request::Change(request.clone()))
    }

    /// A change that did not end cleanly. Reads the OS, writes nothing.
    pub fn recovery(&mut self) -> Option<RecoveryOffer> {
        let record = self.journal.pending()?.clone();
        let current = match self.system.observe() {
            Err(_) => CurrentState::Unknown,
            Ok(now) => match plan::check(&now, &record.adapter, &record.original) {
                Check::Gone => CurrentState::AdapterMissing,
                Check::Saved | Check::InUse => CurrentState::Original,
                Check::Different => match plan::check(&now, &record.adapter, &record.desired) {
                    Check::Saved | Check::InUse => CurrentState::Desired,
                    _ => CurrentState::Other,
                },
            },
        };
        Some(RecoveryOffer { record, current })
    }

    /// A plan back to the original settings, to be confirmed like any other.
    pub fn plan_recovery(&mut self) -> Result<ChangePlan, ChangeError> {
        self.plan = None;
        let record = self.journal.pending().cloned();
        self.make_plan(Request::Recovery(
            record.ok_or(ChangeError::NothingToRecover)?,
        ))
    }

    /// Keeps the adapter as it is and settles the record. The user decided so.
    pub fn dismiss_recovery(&mut self) -> Result<(), ChangeError> {
        if self.journal.pending().is_none() {
            return Err(ChangeError::NothingToRecover);
        }
        self.plan = None;
        self.journal
            .settle(RecordState::Dismissed)
            .map_err(|reason| ChangeError::SnapshotFailed { reason })
    }

    fn make_plan(&mut self, request: Request) -> Result<ChangePlan, ChangeError> {
        let change = request.plan(&self.observe()?)?;
        let token = new_id();
        self.plan = Some(Pending {
            token: token.clone(),
            request,
            change: change.clone(),
            made_at: self.system.now(),
        });
        Ok(ChangePlan {
            token,
            expires_in_seconds: PLAN_LIFETIME.as_secs(),
            change,
        })
    }

    /// Carries out the plan. The caller states with the token that the user confirmed it,
    /// and separately that the user accepts the effect on the default route. `Err` means
    /// that nothing was written. Blocks until the result is settled.
    pub fn apply(
        &mut self,
        token: &str,
        default_route_approved: bool,
    ) -> Result<ChangeReport, ChangeError> {
        let plan = self.plan.as_ref().filter(|plan| plan.token == token);
        let plan = plan.ok_or(ChangeError::PlanRequired)?;
        // Keeps the plan, so the approval can still be given.
        if plan.change.default_route.is_some() && !default_route_approved {
            return Err(ChangeError::DefaultRouteApprovalRequired);
        }
        let Some(Pending {
            request,
            change,
            made_at,
            ..
        }) = self.plan.take()
        else {
            return Err(ChangeError::PlanRequired);
        };
        if self.system.now().saturating_sub(made_at) >= PLAN_LIFETIME {
            return Err(ChangeError::PlanExpired);
        }
        let report = self.run(request, change);
        self.system.release();
        report
    }

    fn run(
        &mut self,
        request: Request,
        change: PlannedChange,
    ) -> Result<ChangeReport, ChangeError> {
        self.system
            .authorize()
            .map_err(|reason| ChangeError::Refused { reason })?;

        // After the authorization, which can take minutes.
        let current = request.plan(&self.observe()?)?;
        if current.adapter != change.adapter {
            return Err(ChangeError::AdapterChanged);
        }
        if current != change {
            return Err(ChangeError::StalePlan);
        }

        match request {
            Request::Change(_) => self.run_change(change),
            Request::Recovery(record) => Ok(self.run_recovery(record)),
        }
    }

    fn run_change(&mut self, change: PlannedChange) -> Result<ChangeReport, ChangeError> {
        let record = ChangeRecord {
            transaction_id: new_id(),
            unix_millis: unix_millis(),
            state: RecordState::Pending,
            adapter: change.adapter,
            service_name: change.service_name,
            original: change
                .before
                .settings
                .clone()
                .ok_or(ChangeError::UnsupportedSettings)?,
            before: change.before,
            desired: change.desired,
        };
        self.journal
            .begin(record.clone())
            .map_err(|reason| ChangeError::SnapshotFailed { reason })?;

        let cause = match self.system.write(&record.adapter, &record.desired) {
            Err(WriteError::Refused(reason)) => {
                let cause = Failure::Refused { reason };
                return Ok(self.report(&record, ChangeOutcome::NotApplied { cause }));
            }
            Err(WriteError::Failed { os_error }) => Failure::WriteFailed { os_error },
            Ok(()) => match self.verify(&record.adapter, &record.desired) {
                Ok(()) => {
                    let outcome = match record.desired {
                        Ipv4Settings::Static { .. } => ChangeOutcome::StaticInUse,
                        Ipv4Settings::Dhcp { .. } => ChangeOutcome::DhcpWithLease,
                    };
                    return Ok(self.report(&record, outcome));
                }
                Err(Failure::NotInUse) if matches!(record.desired, Ipv4Settings::Dhcp { .. }) => {
                    return Ok(self.report(&record, ChangeOutcome::DhcpWithoutLease));
                }
                Err(cause) => cause,
            },
        };
        let outcome = self.roll_back(&record, cause);
        Ok(self.report(&record, outcome))
    }

    fn run_recovery(&mut self, record: ChangeRecord) -> ChangeReport {
        let result = self.restore(&record);
        self.report(&record, ChangeOutcome::Recovery { result })
    }

    /// Writes only while the adapter is certainly the same and has the settings of this
    /// change.
    fn roll_back(&mut self, record: &ChangeRecord, cause: Failure) -> ChangeOutcome {
        let unknown = |rollback_cause| ChangeOutcome::Failed {
            cause,
            rollback: Restoration::Unknown {
                cause: rollback_cause,
            },
        };
        let now = match self.system.observe() {
            Ok(now) => now,
            Err(reason) => return unknown(Failure::StateUnavailable { reason }),
        };
        match plan::check(&now, &record.adapter, &record.original) {
            Check::Gone => return unknown(Failure::AdapterLost),
            Check::InUse if matches!(cause, Failure::WriteFailed { .. }) => {
                return ChangeOutcome::NotApplied { cause };
            }
            Check::Different
                if plan::check(&now, &record.adapter, &record.desired) == Check::Different =>
            {
                return unknown(Failure::ChangedElsewhere);
            }
            _ => {}
        }
        ChangeOutcome::Failed {
            cause,
            rollback: self.restore(record),
        }
    }

    fn restore(&mut self, record: &ChangeRecord) -> Restoration {
        let written = self.system.write(&record.adapter, &record.original);
        let cause = match self.verify(&record.adapter, &record.original) {
            Ok(()) => return Restoration::Verified,
            // Without a lease before the change, none is missing now.
            Err(Failure::NotInUse)
                if matches!(record.original, Ipv4Settings::Dhcp { .. })
                    && record.before.dhcp_lease == Some(false) =>
            {
                return Restoration::Verified;
            }
            Err(cause) => cause,
        };
        match (cause, written) {
            (Failure::NotSaved, Err(WriteError::Refused(reason))) => Restoration::Failed {
                cause: Failure::Refused { reason },
            },
            (Failure::NotSaved, Err(WriteError::Failed { os_error })) => Restoration::Failed {
                cause: Failure::WriteFailed { os_error },
            },
            (Failure::NotSaved, Ok(())) => Restoration::Failed { cause },
            _ => Restoration::Unknown { cause },
        }
    }

    /// Waits until the adapter uses the settings. Ends early only when it is gone.
    fn verify(
        &mut self,
        adapter: &AdapterIdentity,
        settings: &Ipv4Settings,
    ) -> Result<(), Failure> {
        let start = self.system.now();
        loop {
            let failure = match self.system.observe() {
                Ok(now) => match plan::check(&now, adapter, settings) {
                    Check::InUse => return Ok(()),
                    Check::Gone => return Err(Failure::AdapterLost),
                    Check::Saved => Failure::NotInUse,
                    Check::Different => Failure::NotSaved,
                },
                Err(reason) => Failure::StateUnavailable { reason },
            };
            if self.system.now().saturating_sub(start) >= VERIFY_TIMEOUT {
                return Err(failure);
            }
            self.system.wait(POLL_INTERVAL);
        }
    }

    /// Settles the record, unless the original settings may still have to be restored.
    fn report(&mut self, record: &ChangeRecord, outcome: ChangeOutcome) -> ChangeReport {
        let state = match outcome {
            ChangeOutcome::StaticInUse
            | ChangeOutcome::DhcpWithLease
            | ChangeOutcome::DhcpWithoutLease => Some(RecordState::Applied),
            ChangeOutcome::NotApplied { .. } => Some(RecordState::NotApplied),
            ChangeOutcome::Failed {
                rollback: Restoration::Verified,
                ..
            }
            | ChangeOutcome::Recovery {
                result: Restoration::Verified,
            } => Some(RecordState::Restored),
            ChangeOutcome::Failed { .. } | ChangeOutcome::Recovery { .. } => None,
        };
        let observed = self.system.observe().ok();
        ChangeReport {
            transaction_id: record.transaction_id.clone(),
            outcome,
            observed: observed.and_then(|now| plan::observed(&now, &record.adapter)),
            record_error: state.and_then(|state| self.journal.settle(state).err()),
        }
    }

    fn observe(&mut self) -> Result<Observation, ChangeError> {
        self.system
            .observe()
            .map_err(|reason| ChangeError::StateUnavailable { reason })
    }
}

/// Cannot be guessed, so it also serves as a token for a confirmation.
pub fn new_id() -> String {
    format!("{:016x}", u64::from_ne_bytes(random()))
}

pub(crate) fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}
