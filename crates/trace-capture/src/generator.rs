//! Sends a Free-D test signal to one device until its time is over.
//!
//! A generator is off until [`GeneratorDesk::plan`] has checked the settings, the user has
//! confirmed the destination, and [`Generator::start`] was called. It ends at the first
//! trouble and nothing here starts it again. It has no way to a received packet: every
//! payload comes from the settings through [`TestSignal`].
//!
//! The packets keep to the typed rate. One whose turn has passed is counted as skipped and
//! never sent late, so no burst follows a delay.
//!
//! Sending from this Mac says nothing about the destination: UDP reports no receipt.

use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};
use serde::{Deserialize, Serialize};
use trace_core::signal::{SignalError, SignalRequest, TestSignal};
use trace_net::change::new_id;
use trace_net::inventory::{self, InventoryError, NicInventory};
use trace_net::route;

use crate::relay::gate::{
    MacGate, PLAN_LIFETIME, check_direct, open_outlet, parse_address, parse_port, require_device,
    usable_adapter,
};
use crate::relay::{Field, Outlet, RelayError};
use crate::session::unix_micros;

/// How often the path is checked again while a generator runs.
const WATCH_INTERVAL: Duration = Duration::from_millis(250);
/// Checks in a row that may fail to read the state of this Mac.
const UNREADABLE_LIMIT: u32 = 4;
/// Upper bound on how long the sending thread overlooks the end of its generator.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// A longer delay means that this Mac slept or stood still. Sending does not go on by
/// itself after that.
const LATE_LIMIT: Duration = Duration::from_secs(2);

/// As typed by the user, before validation.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneratorRequest {
    /// Address of this Mac to send from. It decides the adapter.
    pub source: String,
    pub destination: String,
    pub destination_port: i64,
    pub signal: SignalRequest,
}

/// A checked path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorPath {
    /// Has the address `source`, and sends straight to the destination.
    pub interface: String,
    pub source: Ipv4Addr,
    pub destination: SocketAddrV4,
}

/// What the user is asked to confirm. Nothing has been sent for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorPlan {
    /// Starts exactly this signal, once.
    pub token: String,
    pub expires_in_seconds: u64,
    pub path: GeneratorPath,
    pub signal: TestSignal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GeneratorError {
    /// A relay is sending. Only one of the two runs at a time.
    RelayRunning,
    #[serde(untagged)]
    Signal(SignalError),
    /// The path follows the rules of a relay, see [`crate::relay::RelayError`].
    #[serde(untagged)]
    Path(RelayError),
}

impl From<SignalError> for GeneratorError {
    fn from(error: SignalError) -> Self {
        Self::Signal(error)
    }
}

impl From<RelayError> for GeneratorError {
    fn from(error: RelayError) -> Self {
        Self::Path(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GeneratorState {
    Running,
    Stopped { reason: StopReason },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum StopReason {
    /// By the user.
    Requested,
    /// The typed time is over.
    Completed,
    /// The app quits, or its page was loaded again.
    PageClosed,
    /// The settings of its adapter were about to change.
    AdapterChange,
    /// The path is not what the user confirmed any more.
    PathLost {
        error: RelayError,
    },
    /// macOS refused a packet.
    SendFailed {
        os_error: Option<i32>,
    },
    /// This Mac slept or stood still.
    Interrupted,
    WorkerFailed,
}

/// Every packet whose turn has come is in exactly one of `sent`, `send_errors` and
/// `skipped`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorStatus {
    #[serde(flatten)]
    pub state: GeneratorState,
    pub path: GeneratorPath,
    pub signal: TestSignal,
    /// Chosen by the OS. Together with the time it tells the packets of this run in a
    /// capture.
    pub source_port: u16,
    pub started_unix_micros: u64,
    /// `None` while it runs.
    pub ended_unix_micros: Option<u64>,
    /// Packets that macOS accepted for sending. Not a receipt of the destination.
    pub sent: u64,
    pub send_errors: u64,
    /// Not sent, because their turn had passed.
    pub skipped: u64,
}

/// Checks and opens a path, and keeps the time. [`MacGate`] is the only one in the app.
pub trait GeneratorGate: Send + Sync + 'static {
    /// A clock that never goes back, and goes on while this Mac sleeps.
    fn now(&self) -> Duration;
    fn wait(&self, time: Duration) {
        thread::sleep(time);
    }
    /// Sends nothing.
    fn check(&self, request: &GeneratorRequest) -> Result<GeneratorPath, RelayError>;
    fn open(&self, path: &GeneratorPath) -> io::Result<Box<dyn Outlet>>;
}

impl GeneratorGate for MacGate {
    fn now(&self) -> Duration {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `time` is valid for the write. The call cannot fail with a known clock.
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &raw mut time) };
        Duration::new(time.tv_sec.unsigned_abs(), time.tv_nsec as u32)
    }

    fn check(&self, request: &GeneratorRequest) -> Result<GeneratorPath, RelayError> {
        check_path(request, inventory::read, route::is_direct)
    }

    fn open(&self, path: &GeneratorPath) -> io::Result<Box<dyn Outlet>> {
        open_outlet(&path.interface, path.source, path.destination)
    }
}

/// The rules, with the state of this Mac as given. `read` is called only for a request
/// that is well formed. Unlike a relay, a test signal may stay inside this Mac: from
/// 127.0.0.1 to 127.0.0.1, when the user has typed both.
pub fn check_path(
    request: &GeneratorRequest,
    read: impl FnOnce() -> Result<NicInventory, InventoryError>,
    is_direct: impl FnOnce(&str, Ipv4Addr) -> io::Result<bool>,
) -> Result<GeneratorPath, RelayError> {
    let source = parse_address(&request.source, Field::Source)?;
    let target = parse_address(&request.destination, Field::Destination)?;
    let destination = SocketAddrV4::new(target, parse_port(request.destination_port)?);
    if (source, target) == (Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST) {
        return Ok(GeneratorPath {
            interface: "lo0".into(),
            source,
            destination,
        });
    }
    require_device(target, Field::Destination)?;
    let inventory = read().map_err(|reason| RelayError::AdaptersUnavailable { reason })?;
    let sending = usable_adapter(&inventory, source)?;
    Ok(GeneratorPath {
        interface: check_direct(&inventory, sending, source, target, is_direct)?,
        source,
        destination,
    })
}

/// Checked and open, but nothing has been sent.
pub struct PreparedGenerator {
    page: u64,
    path: GeneratorPath,
    signal: TestSignal,
    outlet: Box<dyn Outlet>,
    gate: Arc<dyn GeneratorGate>,
    request: GeneratorRequest,
}

impl PreparedGenerator {
    /// The page that the plan was made for, see [`GeneratorDesk::plan`].
    pub fn page(&self) -> u64 {
        self.page
    }

    pub fn path(&self) -> &GeneratorPath {
        &self.path
    }
}

/// Makes plans and opens the confirmed ones.
pub struct GeneratorDesk {
    gate: Arc<dyn GeneratorGate>,
    pending: Option<Pending>,
}

struct Pending {
    plan: GeneratorPlan,
    page: u64,
    request: GeneratorRequest,
    made_at: Duration,
}

impl GeneratorDesk {
    pub fn new(gate: impl GeneratorGate) -> Self {
        Self {
            gate: Arc::new(gate),
            pending: None,
        }
    }

    /// Checks the settings. Sends nothing. Replaces an earlier plan. `page` names the load
    /// of the UI that asks, so that a plan does not outlive it.
    pub fn plan(
        &mut self,
        page: u64,
        request: GeneratorRequest,
    ) -> Result<GeneratorPlan, GeneratorError> {
        self.pending = None;
        let signal = TestSignal::try_from(&request.signal)?;
        let plan = GeneratorPlan {
            token: new_id(),
            expires_in_seconds: PLAN_LIFETIME.as_secs(),
            path: self.gate.check(&request)?,
            signal,
        };
        self.pending = Some(Pending {
            plan: plan.clone(),
            page,
            request,
            made_at: self.gate.now(),
        });
        Ok(plan)
    }

    /// Checks the plan again and opens its socket. The caller states with the token that
    /// the user has confirmed it.
    pub fn prepare(&mut self, token: &str) -> Result<PreparedGenerator, GeneratorError> {
        let pending = self.pending.take_if(|pending| pending.plan.token == token);
        let Pending {
            plan: GeneratorPlan { path, signal, .. },
            page,
            request,
            made_at,
        } = pending.ok_or(RelayError::PlanRequired)?;
        if self.gate.now().saturating_sub(made_at) >= PLAN_LIFETIME {
            return Err(RelayError::PlanExpired.into());
        }
        check_again(&*self.gate, &request, &path)?;
        let outlet = self.gate.open(&path);
        let outlet = outlet.map_err(|error| RelayError::SocketFailed {
            os_error: error.raw_os_error(),
        })?;
        Ok(PreparedGenerator {
            page,
            path,
            signal,
            outlet,
            gate: Arc::clone(&self.gate),
            request,
        })
    }
}

/// `Err` once the path is not the confirmed one.
fn check_again(
    gate: &dyn GeneratorGate,
    request: &GeneratorRequest,
    path: &GeneratorPath,
) -> Result<(), RelayError> {
    match gate.check(request)? == *path {
        true => Ok(()),
        false => Err(RelayError::PathChanged),
    }
}

/// One run of a test signal. Dropping it ends it.
pub struct Generator {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

struct Shared(Mutex<GeneratorStatus>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, GeneratorStatus> {
        self.0
            .lock()
            .expect("no code panics while holding the lock")
    }

    /// The first reason stays.
    fn end(&self, reason: StopReason) {
        let mut status = self.lock();
        if status.state == GeneratorState::Running {
            status.state = GeneratorState::Stopped { reason };
            status.ended_unix_micros = Some(unix_micros(SystemTime::now()));
        }
    }

    fn is_running(&self) -> bool {
        self.lock().state == GeneratorState::Running
    }
}

impl Generator {
    /// Sends from now on. The caller states with `prepared` that the user has confirmed
    /// the destination.
    pub fn start(prepared: PreparedGenerator) -> Result<Self, GeneratorError> {
        let PreparedGenerator {
            path,
            signal,
            outlet,
            gate,
            request,
            ..
        } = prepared;
        let shared = Arc::new(Shared(Mutex::new(GeneratorStatus {
            state: GeneratorState::Running,
            path: path.clone(),
            signal: signal.clone(),
            source_port: outlet.local().port(),
            started_unix_micros: unix_micros(SystemTime::now()),
            ended_unix_micros: None,
            sent: 0,
            send_errors: 0,
            skipped: 0,
        })));
        let mut generator = Self {
            shared: Arc::clone(&shared),
            threads: Vec::new(),
        };
        // The watch ends with the sending thread, which drops `alive`.
        let (alive, ended) = channel::<()>();
        // The watch comes first, so that nothing is ever sent without it. If the second
        // thread does not start, the drop of `generator` ends the first one.
        generator.spawn("trace-generator-watch", {
            let (shared, gate) = (Arc::clone(&shared), Arc::clone(&gate));
            move || watch(&*gate, &request, &path, &ended, &shared)
        })?;
        generator.spawn("trace-generator", move || {
            let _alive = alive;
            keep_time();
            let _awake = NoAppNap::begin();
            send(outlet, &*gate, &signal, &shared);
        })?;
        Ok(generator)
    }

    fn spawn(
        &mut self,
        name: &str,
        run: impl FnOnce() + Send + 'static,
    ) -> Result<(), GeneratorError> {
        let thread = thread::Builder::new()
            .name(name.into())
            .spawn(run)
            .map_err(|_| RelayError::WorkerFailed)?;
        self.threads.push(thread);
        Ok(())
    }

    /// Returns after the last packet was sent and the socket is released. Stopping again
    /// is harmless.
    pub fn stop(&mut self, reason: StopReason) -> GeneratorStatus {
        self.shared.end(reason);
        for thread in self.threads.drain(..) {
            if thread.join().is_err() {
                let reason = StopReason::WorkerFailed;
                self.shared.lock().state = GeneratorState::Stopped { reason };
            }
        }
        self.status()
    }

    pub fn status(&self) -> GeneratorStatus {
        // A thread that panicked cannot say so itself.
        if self.threads.iter().any(JoinHandle::is_finished) {
            self.shared.end(StopReason::WorkerFailed);
        }
        self.shared.lock().clone()
    }

    pub fn is_running(&self) -> bool {
        self.status().state == GeneratorState::Running
    }

    pub fn uses_address(&self, address: Ipv4Addr) -> bool {
        self.is_running() && self.shared.lock().path.source == address
    }

    pub fn uses_interface(&self, interface: &str) -> bool {
        self.is_running() && self.shared.lock().path.interface == interface
    }
}

impl Drop for Generator {
    fn drop(&mut self) {
        self.stop(StopReason::PageClosed);
    }
}

/// Asks macOS to wake this thread on time. Otherwise it may join the wake-up with others to
/// save power, which makes the intervals uneven. A refusal only means less even intervals.
fn keep_time() {
    // SAFETY: it changes only the calling thread.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0)
    };
}

/// While it exists, macOS does not slow this app down because its window is covered (App
/// Nap). That held packets back by up to 0.4 s. The Mac may still go to sleep.
struct NoAppNap(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl NoAppNap {
    fn begin() -> Self {
        let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep
            | NSActivityOptions::LatencyCritical;
        let reason = NSString::from_str("Sending a test signal at a steady rate");
        Self(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason))
    }
}

impl Drop for NoAppNap {
    fn drop(&mut self) {
        // SAFETY: it is the object that `beginActivityWithOptions:reason:` returned.
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}

/// Sends each packet at its turn until the generator ends.
fn send(
    mut outlet: Box<dyn Outlet>,
    gate: &dyn GeneratorGate,
    signal: &TestSignal,
    shared: &Shared,
) {
    let began = gate.now();
    let mut number = 0;
    while number < signal.packets() {
        if !shared.is_running() {
            return;
        }
        let elapsed = gate.now().saturating_sub(began);
        let due = signal.due(number);
        if elapsed < due {
            gate.wait((due - elapsed).min(POLL_INTERVAL));
            continue;
        }
        if elapsed - due >= LATE_LIMIT {
            return shared.end(StopReason::Interrupted);
        }
        // The turn of the next one has come as well.
        if signal.due(number + 1) <= elapsed {
            shared.lock().skipped += 1;
            number += 1;
            continue;
        }
        let result = outlet.send(&signal.packet(number));
        number += 1;
        match result {
            Ok(()) => shared.lock().sent += 1,
            Err(error) => {
                shared.lock().send_errors += 1;
                let os_error = error.raw_os_error();
                return shared.end(StopReason::SendFailed { os_error });
            }
        }
    }
    shared.end(StopReason::Completed);
}

/// Ends the generator as soon as its path is not the confirmed one.
fn watch(
    gate: &dyn GeneratorGate,
    request: &GeneratorRequest,
    path: &GeneratorPath,
    ended: &Receiver<()>,
    shared: &Shared,
) {
    let mut unreadable = 0;
    while ended.recv_timeout(WATCH_INTERVAL) == Err(RecvTimeoutError::Timeout) {
        match check_again(gate, request, path) {
            Ok(()) => unreadable = 0,
            Err(error) => {
                unreadable += 1;
                if !error.is_unreadable() || unreadable >= UNREADABLE_LIMIT {
                    return shared.end(StopReason::PathLost { error });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
