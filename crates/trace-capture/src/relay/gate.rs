//! Which path a relay may use. There is no exception here for tests: the tests bring a
//! [`RelayGate`] of their own, and the app has only [`MacGate`].

use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use trace_core::ipv4::{Ipv4Cidr, is_unicast};
use trace_net::change::new_id;
use trace_net::inventory::{self, Adapter, AdapterKind, InventoryError, LinkState, NicInventory};
use trace_net::route;

use super::Outlet;
use crate::udp::{UdpConfig, interface_index};

/// How long a plan can be confirmed.
pub const PLAN_LIFETIME: Duration = Duration::from_secs(60);
/// Larger than any UDP payload. macOS allows only 9216 bytes by default.
const SEND_BUFFER: usize = 128 * 1024;

/// As typed by the user, before validation. Where the relay receives follows from its
/// capture.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelayRequest {
    /// The only address whose datagrams are handed on.
    pub sender: String,
    /// Address of this Mac to send from.
    pub source: String,
    pub destination: String,
    pub destination_port: i64,
}

/// A checked path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayPath {
    pub listen: SocketAddrV4,
    /// Has the address of `listen`.
    pub receive_interface: String,
    pub sender: Ipv4Addr,
    /// Has the address `source`, and sends straight to the destination.
    pub interface: String,
    pub source: Ipv4Addr,
    pub destination: SocketAddrV4,
}

/// What the user is asked to confirm. Nothing has been sent for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayPlan {
    /// Starts exactly this relay, once.
    pub token: String,
    pub expires_in_seconds: u64,
    pub path: RelayPath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Field {
    Sender,
    Source,
    Destination,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum RelayError {
    /// The capture does not run, or is held for an adapter change.
    NoCapture,
    /// Passive capture only observes. A relay needs a Direct UDP capture.
    PassiveCapture,
    /// The capture receives on every address of this Mac instead of one.
    ListenAddressRequired,
    /// Not an IPv4 address.
    InvalidAddress {
        field: Field,
    },
    /// Outside 1 to 65535.
    InvalidPort,
    /// Broadcast, multicast, loopback, link-local, or no address of a host.
    NotUnicast {
        field: Field,
    },
    /// The sender or the destination is this Mac itself.
    OwnAddress {
        field: Field,
        interface: String,
    },
    DestinationIsSender,
    /// No adapter of this Mac has the address.
    AddressNotLocal {
        address: Ipv4Addr,
    },
    /// More than one adapter has the address.
    AmbiguousAddress {
        address: Ipv4Addr,
    },
    /// Only physical Ethernet and Wi-Fi are known to lead to another device directly.
    AdapterUnsuitable {
        interface: String,
        kind: AdapterKind,
    },
    LinkDown {
        interface: String,
    },
    SubnetUnknown {
        interface: String,
    },
    /// The destination is not in the subnet of the sending address.
    OutsideSubnet,
    /// macOS would use a gateway or another adapter, or has no route.
    NotDirect,
    AdaptersUnavailable {
        reason: InventoryError,
    },
    RouteUnavailable {
        os_error: Option<i32>,
    },
    /// No plan has this token: never made, already used, or replaced by a newer one.
    PlanRequired,
    PlanExpired,
    /// Another interface has an address of the path now.
    PathChanged,
    AlreadyRunning,
    /// The test generator is sending. Only one of the two runs at a time.
    GeneratorRunning,
    /// The settings of an adapter on the path are being changed.
    AdapterBusy,
    SocketFailed {
        os_error: Option<i32>,
    },
    WorkerFailed,
}

impl RelayError {
    /// The state of this Mac could not be read, so the path may still be good.
    pub(crate) fn is_unreadable(&self) -> bool {
        matches!(
            self,
            Self::AdaptersUnavailable { .. } | Self::RouteUnavailable { .. }
        )
    }
}

/// Checks and opens a path. [`MacGate`] is the only one in the app.
pub trait RelayGate: Send + Sync + 'static {
    /// A clock that never goes back.
    fn now(&self) -> Duration;
    /// Sends nothing.
    fn check(&self, listen: SocketAddrV4, request: &RelayRequest) -> Result<RelayPath, RelayError>;
    fn open(&self, path: &RelayPath) -> io::Result<Box<dyn Outlet>>;
}

/// This Mac, with every rule.
pub struct MacGate(Instant);

impl Default for MacGate {
    fn default() -> Self {
        Self(Instant::now())
    }
}

impl RelayGate for MacGate {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn check(&self, listen: SocketAddrV4, request: &RelayRequest) -> Result<RelayPath, RelayError> {
        check_path(listen, request, inventory::read, route::is_direct)
    }

    fn open(&self, path: &RelayPath) -> io::Result<Box<dyn Outlet>> {
        open_outlet(&path.interface, path.source, path.destination)
    }
}

/// The only socket of the app that sends UDP, for the relay and the test generator. The
/// caller has checked the path.
pub(crate) fn open_outlet(
    interface: &str,
    source: Ipv4Addr,
    destination: SocketAddrV4,
) -> io::Result<Box<dyn Outlet>> {
    Ok(Box::new(UdpOutlet::open(interface, source, destination)?))
}

/// The rules, with the state of this Mac as given. `read` is called only for a request
/// that is well formed.
pub fn check_path(
    listen: SocketAddrV4,
    request: &RelayRequest,
    read: impl FnOnce() -> Result<NicInventory, InventoryError>,
    is_direct: impl FnOnce(&str, Ipv4Addr) -> io::Result<bool>,
) -> Result<RelayPath, RelayError> {
    let sender = parse_address(&request.sender, Field::Sender)?;
    let source = parse_address(&request.source, Field::Source)?;
    let target = parse_address(&request.destination, Field::Destination)?;
    let port = parse_port(request.destination_port)?;
    if listen.ip().is_unspecified() {
        return Err(RelayError::ListenAddressRequired);
    }
    for (address, field) in [(sender, Field::Sender), (target, Field::Destination)] {
        require_device(address, field)?;
    }
    if target == sender {
        return Err(RelayError::DestinationIsSender);
    }

    let inventory = read().map_err(|reason| RelayError::AdaptersUnavailable { reason })?;
    let receiving = usable_adapter(&inventory, *listen.ip())?;
    let sending = usable_adapter(&inventory, source)?;
    refuse_own_address(&inventory, sender, Field::Sender)?;
    let interface = check_direct(&inventory, sending, source, target, is_direct)?;
    Ok(RelayPath {
        listen,
        receive_interface: name(receiving),
        sender,
        interface,
        source,
        destination: SocketAddrV4::new(target, port),
    })
}

pub(crate) fn parse_address(text: &str, field: Field) -> Result<Ipv4Addr, RelayError> {
    let address = text.trim().parse();
    address.map_err(|_| RelayError::InvalidAddress { field })
}

pub(crate) fn parse_port(port: i64) -> Result<u16, RelayError> {
    let port = u16::try_from(port).ok().filter(|port| *port != 0);
    port.ok_or(RelayError::InvalidPort)
}

/// Whether the address can belong to one other device.
pub(crate) fn require_device(address: Ipv4Addr, field: Field) -> Result<(), RelayError> {
    if !is_unicast(address) || address.is_loopback() || address.is_link_local() {
        return Err(RelayError::NotUnicast { field });
    }
    Ok(())
}

fn refuse_own_address(
    inventory: &NicInventory,
    address: Ipv4Addr,
    field: Field,
) -> Result<(), RelayError> {
    match holders(inventory, address).next() {
        Some(adapter) => Err(RelayError::OwnAddress {
            field,
            interface: name(adapter),
        }),
        None => Ok(()),
    }
}

/// Whether `sending`, which has the address `source`, reaches the one device `target`
/// without a router. Returns the name of the interface.
pub(crate) fn check_direct(
    inventory: &NicInventory,
    sending: &Adapter,
    source: Ipv4Addr,
    target: Ipv4Addr,
    is_direct: impl FnOnce(&str, Ipv4Addr) -> io::Result<bool>,
) -> Result<String, RelayError> {
    refuse_own_address(inventory, target, Field::Destination)?;
    let mut subnets_here = inventory.adapters.iter().flat_map(subnets);
    if subnets_here.any(|subnet| subnet.is_edge(target)) {
        let field = Field::Destination;
        return Err(RelayError::NotUnicast { field });
    }
    let interface = name(sending);
    let subnet = subnets(sending)
        .find(|subnet| subnet.address() == source)
        .ok_or_else(|| RelayError::SubnetUnknown {
            interface: interface.clone(),
        })?;
    if !subnet.contains(target) {
        return Err(RelayError::OutsideSubnet);
    }
    match is_direct(&interface, target) {
        Ok(true) => Ok(interface),
        Ok(false) => Err(RelayError::NotDirect),
        Err(error) => Err(RelayError::RouteUnavailable {
            os_error: error.raw_os_error(),
        }),
    }
}

fn name(adapter: &Adapter) -> String {
    adapter.bsd_name.clone().unwrap_or_default()
}

fn subnets(adapter: &Adapter) -> impl Iterator<Item = Ipv4Cidr> {
    let assigned = adapter.ipv4.iter();
    assigned.filter_map(|assigned| Ipv4Cidr::new(assigned.address, assigned.prefix?))
}

fn holders(inventory: &NicInventory, address: Ipv4Addr) -> impl Iterator<Item = &Adapter> {
    let present = inventory.adapters.iter().filter(|adapter| adapter.present);
    present.filter(move |adapter| adapter.ipv4.iter().any(|own| own.address == address))
}

pub(crate) fn usable_adapter(
    inventory: &NicInventory,
    address: Ipv4Addr,
) -> Result<&Adapter, RelayError> {
    let mut holders = holders(inventory, address);
    let Some(adapter) = holders.next() else {
        return Err(RelayError::AddressNotLocal { address });
    };
    if holders.next().is_some() {
        return Err(RelayError::AmbiguousAddress { address });
    }
    let interface = name(adapter);
    if !matches!(adapter.kind, AdapterKind::Ethernet | AdapterKind::Wifi) {
        let kind = adapter.kind;
        return Err(RelayError::AdapterUnsuitable { interface, kind });
    }
    if adapter.link == LinkState::Down {
        return Err(RelayError::LinkDown { interface });
    }
    Ok(adapter)
}

/// The socket of a relay. It reaches only devices on the link of its interface.
pub(super) struct UdpOutlet {
    socket: Socket,
    local: SocketAddrV4,
    destination: SocketAddrV4,
}

impl UdpOutlet {
    pub(super) fn open(
        interface: &str,
        source: Ipv4Addr,
        destination: SocketAddrV4,
    ) -> io::Result<Self> {
        let index = interface_index(interface).map_err(|_| io::ErrorKind::NotFound)?;
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        socket.bind_device_by_index_v4(NonZeroU32::new(index))?;
        // No router forwards a packet with TTL 1, even if a route changes meanwhile.
        socket.set_ttl_v4(1)?;
        socket.set_send_buffer_size(SEND_BUFFER)?;
        socket.set_nonblocking(true)?;
        // Port 0: the OS chooses.
        socket.bind(&SocketAddrV4::new(source, 0).into())?;
        let local = socket
            .local_addr()?
            .as_socket_ipv4()
            .expect("an IPv4 socket has an IPv4 address");
        Ok(Self {
            socket,
            local,
            destination,
        })
    }
}

impl Outlet for UdpOutlet {
    fn local(&self) -> SocketAddrV4 {
        self.local
    }

    /// Not a connected socket: that would report a refusal of the destination instead of
    /// sending the next datagram.
    fn send(&mut self, payload: &[u8]) -> io::Result<()> {
        // UDP is sent whole or not at all.
        self.socket.send_to(payload, &self.destination.into())?;
        Ok(())
    }
}

/// `Err` once the path is not the confirmed one.
pub(super) type Watch = Box<dyn FnMut() -> Result<(), RelayError> + Send>;

/// Checked and open, but nothing has been sent.
pub struct PreparedRelay {
    capture: u64,
    pub(super) path: RelayPath,
    pub(super) outlet: Box<dyn Outlet>,
    pub(super) watch: Watch,
}

impl PreparedRelay {
    /// The session that the plan was made for.
    pub fn capture(&self) -> u64 {
        self.capture
    }

    pub fn path(&self) -> &RelayPath {
        &self.path
    }
}

/// Makes plans and opens the confirmed ones.
pub struct RelayDesk {
    gate: Arc<dyn RelayGate>,
    pending: Option<Pending>,
}

struct Pending {
    token: String,
    capture: u64,
    request: RelayRequest,
    path: RelayPath,
    made_at: Duration,
}

impl RelayDesk {
    pub fn new(gate: impl RelayGate) -> Self {
        Self {
            gate: Arc::new(gate),
            pending: None,
        }
    }

    /// Checks a relay for the capture with this ID. Sends nothing. Replaces an earlier plan.
    pub fn plan(
        &mut self,
        capture: u64,
        listen: &UdpConfig,
        request: RelayRequest,
    ) -> Result<RelayPlan, RelayError> {
        self.pending = None;
        let path = self.gate.check(listen.bind, &request)?;
        let token = new_id();
        self.pending = Some(Pending {
            token: token.clone(),
            capture,
            request,
            path: path.clone(),
            made_at: self.gate.now(),
        });
        Ok(RelayPlan {
            token,
            expires_in_seconds: PLAN_LIFETIME.as_secs(),
            path,
        })
    }

    /// Checks the plan again and opens its socket. The caller states with the token that
    /// the user has confirmed it.
    pub fn prepare(&mut self, token: &str) -> Result<PreparedRelay, RelayError> {
        let plan = self.pending.take_if(|plan| plan.token == token);
        let Pending {
            capture,
            request,
            path,
            made_at,
            ..
        } = plan.ok_or(RelayError::PlanRequired)?;
        if self.gate.now().saturating_sub(made_at) >= PLAN_LIFETIME {
            return Err(RelayError::PlanExpired);
        }
        let mut watch: Watch = Box::new({
            let (gate, path) = (Arc::clone(&self.gate), path.clone());
            move || match gate.check(path.listen, &request)? == path {
                true => Ok(()),
                false => Err(RelayError::PathChanged),
            }
        });
        watch()?;
        let outlet = self.gate.open(&path);
        let outlet = outlet.map_err(|error| RelayError::SocketFailed {
            os_error: error.raw_os_error(),
        })?;
        Ok(PreparedRelay {
            capture,
            path,
            outlet,
            watch,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_socket_stays_on_its_interface_and_behind_no_router() {
        let destination = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9);
        let outlet = UdpOutlet::open("lo0", Ipv4Addr::LOCALHOST, destination).unwrap();
        assert_eq!(outlet.socket.ttl_v4().unwrap(), 1);
        assert!(outlet.socket.nonblocking().unwrap());
        let bound = outlet.socket.device_index_v4().unwrap().unwrap().get();
        assert_eq!(bound, interface_index("lo0").unwrap());
        assert_eq!(*outlet.local().ip(), Ipv4Addr::LOCALHOST);

        // TEST-NET-1 is reserved for documentation, so no interface has it.
        let foreign = Ipv4Addr::new(192, 0, 2, 53);
        assert!(UdpOutlet::open("lo0", foreign, destination).is_err());
        assert!(UdpOutlet::open("nosuch0", Ipv4Addr::LOCALHOST, destination).is_err());
    }
}
