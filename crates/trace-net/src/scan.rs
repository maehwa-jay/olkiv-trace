//! Approved probes of addresses on one adapter's link: a scan with ICMP echo and ARP
//! evidence, a continuous ping of one address, and a check of some of its TCP ports.
//!
//! The `offer` functions of [`Scanner`] send nothing. They return exactly what would be
//! probed and a token, and only [`Scanner::start`] with that token does it. A single ping
//! is a scan of one address.

mod ping;
mod tcp;

use std::io;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize, Serializer};
use trace_core::ipv4::Ipv4Cidr;
use trace_core::scan::{PortError, ScanTargets, TargetError, ports, targets};

pub use crate::icmp::IcmpTransport;
pub use ping::{
    MAX_PING_DURATION, PING_INTERVAL, PingOffer, PingOutcome, PingReport, PingRequest, PingSample,
    RttSummary,
};
pub use tcp::{
    CONNECT_TIMEOUT, Connector, PortResult, PortStatus, TcpConnector, TcpOffer, TcpReport,
    TcpRequest,
};

use crate::icmp::random;
use crate::inventory::{self, AdapterKind, InventoryError, LinkState, NicInventory};

pub const MAX_PROBES_PER_SECOND: u32 = 20;
pub const MAX_IN_FLIGHT: usize = 8;
/// How long a target may take to answer.
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(1);
/// How long an offer can be approved.
pub const APPROVAL_LIFETIME: Duration = Duration::from_secs(60);

/// Even spacing, so that no period of one second holds more than the limit.
const SEND_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / MAX_PROBES_PER_SECOND as u64);
/// Upper bound on how long a cancel request goes unnoticed.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// What the engine needs from the OS, all of it for one interface.
pub trait Transport: Send + 'static {
    /// A clock that never goes back.
    fn now(&self) -> Duration;
    /// Whether the OS would reach `target` from this interface without a gateway.
    fn is_direct(&mut self, target: Ipv4Addr) -> io::Result<bool>;
    /// Hardware address the OS holds for `target`. Sends nothing.
    fn neighbor(&mut self, target: Ipv4Addr) -> io::Result<Option<String>>;
    fn send_echo(&mut self, target: Ipv4Addr, seq: u16) -> io::Result<()>;
    /// Waits at most `wait`, apart from scheduling delay, for one echo reply.
    fn receive(&mut self, wait: Duration) -> io::Result<Option<EchoReply>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EchoReply {
    pub from: Ipv4Addr,
    pub seq: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScanRequest {
    /// BSD name.
    pub interface: String,
    /// One IPv4 address, or `address/prefix`.
    pub range: String,
}

/// What the user is asked to approve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanOffer {
    /// Starts exactly this scan, once.
    pub token: String,
    pub interface: String,
    #[serde(flatten)]
    pub targets: ScanTargets,
    pub expires_in_seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum ScanError {
    AdaptersUnavailable {
        reason: InventoryError,
    },
    AdapterNotFound,
    /// What is behind a tunnel is not on this Mac's link.
    VpnUnsupported,
    LinkDown,
    /// The adapter has no IPv4 address with a known subnet.
    NoSubnet,
    InvalidTargets {
        reason: TargetError,
    },
    InvalidPorts {
        reason: PortError,
    },
    /// The OS would use a gateway or another adapter, or has no route.
    NotDirect {
        address: Ipv4Addr,
    },
    RouteUnavailable {
        os_error: Option<i32>,
    },
    SocketFailed {
        os_error: Option<i32>,
    },
    /// No offer has this token: never made, already used, or replaced by a newer one.
    ApprovalRequired,
    ApprovalExpired,
    AlreadyRunning,
    WorkerFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScanState {
    Running,
    Completed,
    Cancelled,
    /// Stopped early. Targets without a result were not settled.
    Failed {
        error: ScanError,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub scan_id: u64,
    pub interface: String,
    #[serde(flatten)]
    pub state: ScanState,
    pub target_count: usize,
    /// In the order in which they were settled. Once the scan has ended, every target
    /// has one.
    pub results: Vec<ProbeResult>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub address: Ipv4Addr,
    #[serde(flatten)]
    pub finding: Finding,
    pub arp: ArpEvidence,
    /// Wall clock time of the finding.
    pub unix_micros: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Finding {
    /// An ICMP echo reply came from this address.
    Replied {
        /// Until the app read the reply, so an upper bound.
        #[serde(rename = "rttMs", serialize_with = "as_millis")]
        rtt: Duration,
    },
    /// No echo reply, but the address answered ARP after the probe.
    ArpOnly,
    /// Never means that the address is free or the device is off.
    Unknown { reason: UnknownReason },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum UnknownReason {
    NoReply,
    SendFailed {
        os_error: Option<i32>,
    },
    /// The scan ended while the answer was still awaited.
    Interrupted,
    NotProbed,
}

/// The OS neighbour table when the result was settled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum ArpEvidence {
    Present {
        mac: String,
        /// Whether the same entry existed before the probe. Such an entry can outlive
        /// its device by minutes. `None` means unknown.
        cached: Option<bool>,
    },
    Absent,
    /// Not read, or the OS did not answer.
    Unknown,
}

/// Runs one scan, ping or port check at a time, which keeps the limits valid for all of
/// them together.
pub struct Scanner<T: Transport = IcmpTransport> {
    offer: Option<Offer<T>>,
    job: Option<Job>,
}

struct Offer<T> {
    token: String,
    interface: String,
    work: Work<T>,
    made_at: Duration,
}

/// What an approval starts. The sockets are opened for the offer and kept, so the approval
/// cannot apply to an adapter that gets the same name later.
enum Work<T> {
    Scan(Vec<Ipv4Addr>, T),
    Ping(Ipv4Addr, T),
    Tcp(Ipv4Addr, Vec<u16>, Box<dyn Connector>),
}

impl<T: Transport> Work<T> {
    fn now(&self) -> Duration {
        match self {
            Self::Scan(_, transport) | Self::Ping(_, transport) => transport.now(),
            Self::Tcp(_, _, connector) => connector.now(),
        }
    }
}

struct Job {
    cancel: Arc<AtomicBool>,
    progress: Progress,
    worker: Option<JoinHandle<()>>,
}

enum Progress {
    Scan(Arc<Mutex<ScanReport>>),
    Ping(Arc<Mutex<PingReport>>),
    Tcp(Arc<Mutex<TcpReport>>),
}

trait Report: Clone + Send + 'static {
    fn state(&mut self) -> &mut ScanState;
}

impl Report for ScanReport {
    fn state(&mut self) -> &mut ScanState {
        &mut self.state
    }
}

impl Job {
    /// Runs `work` in a thread of its own. The state it returns ends the report.
    fn spawn<R: Report>(
        report: R,
        progress: impl FnOnce(Arc<Mutex<R>>) -> Progress,
        work: impl FnOnce(&AtomicBool, &Mutex<R>) -> ScanState + Send + 'static,
    ) -> Result<Self, ScanError> {
        let cancel = Arc::new(AtomicBool::new(false));
        let report = Arc::new(Mutex::new(report));
        let worker = thread::Builder::new()
            .name("trace-scan".into())
            .spawn({
                let (cancel, report) = (Arc::clone(&cancel), Arc::clone(&report));
                move || {
                    let end = work(&cancel, &report);
                    *lock(&report).state() = end;
                }
            })
            .map_err(|_| ScanError::WorkerFailed)?;
        Ok(Self {
            cancel,
            progress: progress(report),
            worker: Some(worker),
        })
    }

    fn read<R: Report>(&self, report: &Mutex<R>) -> R {
        // Read before the state: a worker that ends normally records its state first.
        let ended = self.worker.as_ref().is_none_or(JoinHandle::is_finished);
        let mut report = lock(report).clone();
        if ended && *report.state() == ScanState::Running {
            *report.state() = ScanState::Failed {
                error: ScanError::WorkerFailed,
            };
        }
        report
    }

    fn is_running(&self) -> bool {
        let state = match &self.progress {
            Progress::Scan(report) => self.read(report).state,
            Progress::Ping(report) => self.read(report).state,
            Progress::Tcp(report) => self.read(report).state,
        };
        state == ScanState::Running
    }
}

impl Scanner {
    /// Checks a request against this Mac and offers it for approval. Sends nothing.
    pub fn offer(&mut self, request: &ScanRequest) -> Result<ScanOffer, ScanError> {
        self.offer_with(request, &read_inventory()?, IcmpTransport::open)
    }

    /// As `offer`, for a continuous ping.
    pub fn offer_ping(&mut self, request: &PingRequest) -> Result<PingOffer, ScanError> {
        self.offer_ping_with(request, &read_inventory()?, IcmpTransport::open)
    }

    /// As `offer`, for a check of TCP ports.
    pub fn offer_tcp(&mut self, request: &TcpRequest) -> Result<TcpOffer, ScanError> {
        self.offer_tcp_with(request, &read_inventory()?, TcpConnector::open)
    }
}

fn read_inventory() -> Result<NicInventory, ScanError> {
    inventory::read().map_err(|reason| ScanError::AdaptersUnavailable { reason })
}

impl<T: Transport> Default for Scanner<T> {
    fn default() -> Self {
        Self {
            offer: None,
            job: None,
        }
    }
}

impl<T: Transport> Scanner<T> {
    /// As `offer`, with a given inventory and transport. Replaces an earlier offer of any
    /// kind.
    pub fn offer_with(
        &mut self,
        request: &ScanRequest,
        inventory: &NicInventory,
        open: impl FnOnce(&str) -> io::Result<T>,
    ) -> Result<ScanOffer, ScanError> {
        self.offer = None;
        let subnets = subnets(inventory, &request.interface)?;
        let targets = targets(&request.range, &subnets)
            .map_err(|reason| ScanError::InvalidTargets { reason })?;
        let mut transport = open(&request.interface).map_err(socket_failed)?;
        for &address in &targets.addresses {
            require_direct(transport.is_direct(address), address)?;
        }
        let work = Work::Scan(targets.addresses.clone(), transport);
        Ok(ScanOffer {
            token: self.keep(&request.interface, work),
            interface: request.interface.clone(),
            targets,
            expires_in_seconds: APPROVAL_LIFETIME.as_secs(),
        })
    }

    pub fn offer_ping_with(
        &mut self,
        request: &PingRequest,
        inventory: &NicInventory,
        open: impl FnOnce(&str) -> io::Result<T>,
    ) -> Result<PingOffer, ScanError> {
        self.offer = None;
        let address = single_target(inventory, &request.interface, &request.address)?;
        let mut transport = open(&request.interface).map_err(socket_failed)?;
        require_direct(transport.is_direct(address), address)?;
        Ok(PingOffer {
            token: self.keep(&request.interface, Work::Ping(address, transport)),
            interface: request.interface.clone(),
            address,
            expires_in_seconds: APPROVAL_LIFETIME.as_secs(),
        })
    }

    pub fn offer_tcp_with<C: Connector>(
        &mut self,
        request: &TcpRequest,
        inventory: &NicInventory,
        open: impl FnOnce(&str) -> io::Result<C>,
    ) -> Result<TcpOffer, ScanError> {
        self.offer = None;
        let ports = ports(&request.ports).map_err(|reason| ScanError::InvalidPorts { reason })?;
        let address = single_target(inventory, &request.interface, &request.address)?;
        let mut connector = open(&request.interface).map_err(socket_failed)?;
        require_direct(connector.is_direct(address), address)?;
        let work = Work::Tcp(address, ports.clone(), Box::new(connector));
        Ok(TcpOffer {
            token: self.keep(&request.interface, work),
            interface: request.interface.clone(),
            address,
            ports,
            expires_in_seconds: APPROVAL_LIFETIME.as_secs(),
        })
    }

    /// Returns the token of the new offer.
    fn keep(&mut self, interface: &str, work: Work<T>) -> String {
        let token = format!("{:016x}", u64::from_ne_bytes(random()));
        self.offer = Some(Offer {
            token: token.clone(),
            interface: interface.into(),
            made_at: work.now(),
            work,
        });
        token
    }

    /// Does what the offer with this token listed. The caller states with the token that
    /// the user has approved it. Returns at once; the report of its kind follows the
    /// progress.
    pub fn start(&mut self, token: &str) -> Result<u64, ScanError> {
        if self.job.as_ref().is_some_and(Job::is_running) {
            return Err(ScanError::AlreadyRunning);
        }
        let offer = self
            .offer
            .take_if(|offer| offer.token == token)
            .ok_or(ScanError::ApprovalRequired)?;
        if offer.work.now().saturating_sub(offer.made_at) >= APPROVAL_LIFETIME {
            return Err(ScanError::ApprovalExpired);
        }

        let scan_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let interface = offer.interface;
        self.job = Some(match offer.work {
            Work::Scan(addresses, transport) => {
                let report = ScanReport {
                    scan_id,
                    interface,
                    state: ScanState::Running,
                    target_count: addresses.len(),
                    results: Vec::new(),
                };
                Job::spawn(report, Progress::Scan, move |cancel, report| {
                    run(&addresses, transport, cancel, |result| {
                        lock(report).results.push(result);
                    })
                })?
            }
            Work::Ping(address, transport) => {
                let report = PingReport::new(scan_id, interface, address);
                Job::spawn(report, Progress::Ping, move |cancel, report| {
                    ping::run(address, transport, cancel, report)
                })?
            }
            Work::Tcp(address, ports, connector) => {
                let report = TcpReport::new(scan_id, interface, address, ports.clone());
                Job::spawn(report, Progress::Tcp, move |cancel, report| {
                    tcp::run(address, &ports, connector, cancel, report)
                })?
            }
        });
        Ok(scan_id)
    }

    /// The running or the last scan. `None` when a ping or a port check came after it.
    pub fn report(&self) -> Option<ScanReport> {
        let job = self.job.as_ref()?;
        match &job.progress {
            Progress::Scan(report) => Some(job.read(report)),
            _ => None,
        }
    }

    /// As `report`, for a continuous ping.
    pub fn ping_report(&self) -> Option<PingReport> {
        let job = self.job.as_ref()?;
        match &job.progress {
            Progress::Ping(report) => Some(job.read(report)),
            _ => None,
        }
    }

    /// As `report`, for a check of TCP ports.
    pub fn tcp_report(&self) -> Option<TcpReport> {
        let job = self.job.as_ref()?;
        match &job.progress {
            Progress::Tcp(report) => Some(job.read(report)),
            _ => None,
        }
    }

    /// Ends whatever runs, and returns after it has ended. No probe follows. Harmless when
    /// nothing runs. Returns the report of a scan; the others have their own function.
    pub fn cancel(&mut self) -> Option<ScanReport> {
        let job = self.job.as_mut()?;
        job.cancel.store(true, Ordering::Relaxed);
        if let Some(worker) = job.worker.take() {
            // A panic leaves the state at `Running`, which the report shows as a failure.
            let _ = worker.join();
        }
        self.report()
    }
}

impl<T: Transport> Drop for Scanner<T> {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn subnets(inventory: &NicInventory, interface: &str) -> Result<Vec<Ipv4Cidr>, ScanError> {
    let adapter = inventory
        .adapters
        .iter()
        .find(|adapter| adapter.present && adapter.bsd_name.as_deref() == Some(interface))
        .ok_or(ScanError::AdapterNotFound)?;
    if adapter.kind == AdapterKind::Vpn {
        return Err(ScanError::VpnUnsupported);
    }
    if adapter.link == LinkState::Down {
        return Err(ScanError::LinkDown);
    }
    let subnets: Vec<_> = adapter
        .ipv4
        .iter()
        .filter_map(|assigned| Ipv4Cidr::new(assigned.address, assigned.prefix?))
        .collect();
    if subnets.is_empty() {
        return Err(ScanError::NoSubnet);
    }
    Ok(subnets)
}

/// The one address of a ping or a port check, under the same rules as a scan.
fn single_target(
    inventory: &NicInventory,
    interface: &str,
    address: &str,
) -> Result<Ipv4Addr, ScanError> {
    let subnets = subnets(inventory, interface)?;
    let invalid = |reason| ScanError::InvalidTargets { reason };
    let address: Ipv4Addr = address
        .trim()
        .parse()
        .map_err(|_| invalid(TargetError::InvalidRange))?;
    targets(&address.to_string(), &subnets).map_err(invalid)?;
    Ok(address)
}

/// `answer` is what the OS said about the way to `address`.
fn require_direct(answer: io::Result<bool>, address: Ipv4Addr) -> Result<(), ScanError> {
    match answer {
        Ok(true) => Ok(()),
        Ok(false) => Err(ScanError::NotDirect { address }),
        Err(error) => Err(ScanError::RouteUnavailable {
            os_error: error.raw_os_error(),
        }),
    }
}

struct Pending {
    address: Ipv4Addr,
    seq: u16,
    sent_at: Duration,
    /// Neighbour entry before the probe. `Err` when it could not be read.
    before: Result<Option<String>, ()>,
}

fn run<T: Transport>(
    addresses: &[Ipv4Addr],
    mut transport: T,
    cancel: &AtomicBool,
    mut settle: impl FnMut(ProbeResult),
) -> ScanState {
    let mut queue = addresses.iter().copied().zip(0u16..).peekable();
    let mut in_flight: Vec<Pending> = Vec::new();
    let mut next_send = transport.now();

    let end = loop {
        if cancel.load(Ordering::Relaxed) {
            break ScanState::Cancelled;
        }
        let now = transport.now();

        if in_flight.len() < MAX_IN_FLIGHT
            && now >= next_send
            && let Some(&(address, seq)) = queue.peek()
        {
            // Again for each probe, because routes can change after the approval.
            if let Err(error) = require_direct(transport.is_direct(address), address) {
                break ScanState::Failed { error };
            }
            queue.next();
            let before = transport.neighbor(address).map_err(drop);
            let sent_at = transport.now();
            let sent = transport.send_echo(address, seq);
            next_send = transport.now() + SEND_INTERVAL;
            let probe = Pending {
                address,
                seq,
                sent_at,
                before,
            };
            match sent {
                Ok(()) => in_flight.push(probe),
                Err(error) => {
                    let os_error = error.raw_os_error();
                    let reason = UnknownReason::SendFailed { os_error };
                    settle(unanswered(&mut transport, probe, reason));
                }
            }
            continue;
        }
        if queue.peek().is_none() && in_flight.is_empty() {
            break ScanState::Completed;
        }

        let reply = match transport.receive(POLL_INTERVAL.min(wait(now, next_send, &in_flight))) {
            Ok(reply) => reply,
            Err(error) => {
                break ScanState::Failed {
                    error: socket_failed(error),
                };
            }
        };
        let Some(reply) = reply else {
            // Only when no reply is waiting, so a stalled app does not miss one that came
            // in time.
            let now = transport.now();
            let late = |probe: &mut Pending| now.saturating_sub(probe.sent_at) >= REPLY_TIMEOUT;
            for probe in in_flight.extract_if(.., late) {
                settle(unanswered(&mut transport, probe, UnknownReason::NoReply));
            }
            continue;
        };
        let answered = in_flight
            .iter()
            .position(|probe| (probe.address, probe.seq) == (reply.from, reply.seq));
        if let Some(at) = answered {
            let probe = in_flight.swap_remove(at);
            let rtt = transport.now().saturating_sub(probe.sent_at);
            let arp = arp_evidence(&mut transport, &probe);
            settle(result(probe.address, Finding::Replied { rtt }, arp));
        }
    };

    let interrupted = in_flight
        .iter()
        .map(|probe| (probe.address, UnknownReason::Interrupted));
    let not_probed = queue.map(|(address, _)| (address, UnknownReason::NotProbed));
    for (address, reason) in interrupted.chain(not_probed) {
        let finding = Finding::Unknown { reason };
        settle(result(address, finding, ArpEvidence::Unknown));
    }
    rest(&mut transport, next_send);
    end
}

/// Waits also after a cancel, so that the next approved job cannot exceed the rate.
fn rest(transport: &mut impl Transport, next_send: Duration) {
    while transport.now() < next_send {
        let left = next_send.saturating_sub(transport.now());
        if transport.receive(left).is_err() {
            break;
        }
    }
}

/// Time until something is due. A full set of probes in flight can only wait for replies.
fn wait(now: Duration, next_send: Duration, in_flight: &[Pending]) -> Duration {
    let timeout = in_flight.iter().map(|probe| probe.sent_at + REPLY_TIMEOUT);
    timeout
        .chain((next_send > now).then_some(next_send))
        .min()
        .unwrap_or(now)
        .saturating_sub(now)
}

fn unanswered(
    transport: &mut impl Transport,
    probe: Pending,
    reason: UnknownReason,
) -> ProbeResult {
    let arp = arp_evidence(transport, &probe);
    let finding = match arp {
        ArpEvidence::Present {
            cached: Some(false),
            ..
        } => Finding::ArpOnly,
        _ => Finding::Unknown { reason },
    };
    result(probe.address, finding, arp)
}

fn arp_evidence(transport: &mut impl Transport, probe: &Pending) -> ArpEvidence {
    match transport.neighbor(probe.address) {
        Ok(Some(mac)) => ArpEvidence::Present {
            cached: match &probe.before {
                Ok(before) => Some(before.as_ref() == Some(&mac)),
                Err(()) => None,
            },
            mac,
        },
        Ok(None) => ArpEvidence::Absent,
        Err(_) => ArpEvidence::Unknown,
    }
}

fn result(address: Ipv4Addr, finding: Finding, arp: ArpEvidence) -> ProbeResult {
    ProbeResult {
        address,
        finding,
        arp,
        unix_micros: unix_micros(),
    }
}

fn unix_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_micros() as u64)
}

fn socket_failed(error: io::Error) -> ScanError {
    ScanError::SocketFailed {
        os_error: error.raw_os_error(),
    }
}

fn lock<R>(report: &Mutex<R>) -> MutexGuard<'_, R> {
    report
        .lock()
        .expect("no code panics while holding the report lock")
}

fn as_millis<S: Serializer>(rtt: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_f64(rtt.as_secs_f64() * 1000.0)
}
