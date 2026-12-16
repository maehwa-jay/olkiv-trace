//! Reads network state from macOS. Nothing in this module can change a setting.

use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_void};
use std::io;
use std::net::Ipv4Addr;
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
use socket2::{Domain, Protocol, Socket, Type};
use system_configuration_sys::dynamic_store::{SCDynamicStoreCopyMultiple, SCDynamicStoreCreate};
use system_configuration_sys::network_configuration::{
    SCNetworkInterfaceCopyAll, SCNetworkInterfaceGetBSDName,
    SCNetworkInterfaceGetHardwareAddressString, SCNetworkInterfaceGetInterfaceType,
    SCNetworkInterfaceGetLocalizedDisplayName, SCNetworkInterfaceRef,
    SCNetworkProtocolGetConfiguration, SCNetworkProtocolGetEnabled, SCNetworkServiceCopyProtocol,
    SCNetworkServiceGetEnabled, SCNetworkServiceGetInterface, SCNetworkServiceGetName,
    SCNetworkServiceGetServiceID, SCNetworkServiceRef, SCNetworkSetCopyCurrent,
    SCNetworkSetCopyServices, SCNetworkSetGetServiceOrder,
};
use system_configuration_sys::preferences::SCPreferencesCreate;

use crate::change::Route;
use crate::dns::{DnsServers, InterfaceDns};
use crate::inventory::{
    InventoryError, Ipv4Assignment, Ipv4Method, KernelInterface, LiveService, LiveState,
    NetworkService, Port, ServiceRecord, prefix_of,
};
use crate::route::{Neighbor, NeighborState, NextHop, RouteEntry};

pub(crate) type Dictionary = CFDictionary<CFString, CFType>;

pub(crate) const CLIENT_NAME: &str = "OLKIV TRACE";

/// A saved service with the parts of its IPv4 settings that [`NetworkService`] leaves out.
pub(crate) struct SavedService {
    pub record: ServiceRecord,
    pub dhcp_client_id: Option<String>,
    /// See [`crate::change::ServiceDetails::unsupported`].
    pub unsupported: Vec<String>,
}

/// Services of the current network location in service order. `file` replaces the
/// system settings with another preferences file.
pub(crate) fn services(file: Option<&Path>) -> Result<Vec<SavedService>, InventoryError> {
    const ERROR: InventoryError = InventoryError::NetworkSettingsUnavailable;
    let client = CFString::new(CLIENT_NAME);
    let file = match file {
        // SystemConfiguration treats only an absolute path as a file of its own and
        // reads a missing file as empty settings.
        Some(path) => {
            let path = path.canonicalize().map_err(|_| ERROR)?;
            Some(CFString::new(path.to_str().ok_or(ERROR)?))
        }
        None => None,
    };
    let file = file
        .as_ref()
        .map_or(ptr::null(), |f| f.as_concrete_TypeRef());

    // SAFETY: the arguments are valid, and the result is checked for null and released
    // once by its wrapper.
    unsafe {
        let preferences = SCPreferencesCreate(ptr::null(), client.as_concrete_TypeRef(), file);
        services_in(&created(preferences).ok_or(ERROR)?)
    }
}

/// # Safety
/// `preferences` must be an `SCPreferencesRef`.
pub(crate) unsafe fn services_in(
    preferences: &CFType,
) -> Result<Vec<SavedService>, InventoryError> {
    const ERROR: InventoryError = InventoryError::NetworkSettingsUnavailable;
    // SAFETY: the arguments are valid for each call, every "Copy" result is checked for
    // null and released once by its wrapper, and the preferences outlive the set and the
    // services read from them.
    let (services, order) = unsafe {
        let set = SCNetworkSetCopyCurrent(preferences.as_CFTypeRef()).cast::<c_void>();
        let set = created(set).ok_or(ERROR)?;
        let services = SCNetworkSetCopyServices(set.as_CFTypeRef());
        if services.is_null() {
            return Err(ERROR);
        }
        let services = CFArray::<CFType>::wrap_under_create_rule(services);
        let order = SCNetworkSetGetServiceOrder(set.as_CFTypeRef());
        let order: Vec<String> = if order.is_null() {
            Vec::new()
        } else {
            CFArray::<CFString>::wrap_under_get_rule(order)
                .iter()
                .map(|id| id.to_string())
                .collect()
        };
        let services: Vec<_> = services
            .iter()
            .filter_map(|service| service_record(service.as_CFTypeRef()))
            .collect();
        (services, order)
    };

    let mut services = services;
    services.sort_by_key(|saved| {
        let id = &saved.record.service.id;
        order
            .iter()
            .position(|entry| entry == id)
            .unwrap_or(usize::MAX)
    });
    Ok(services)
}

/// # Safety
/// `service` must be a valid `SCNetworkServiceRef`.
unsafe fn service_record(service: SCNetworkServiceRef) -> Option<SavedService> {
    let ipv4_type = CFString::from_static_string("IPv4");
    // SAFETY: `service` is valid; results of "Get" functions are retained by the wrapper
    // and the copied protocol is released by its own.
    unsafe {
        let protocol = SCNetworkServiceCopyProtocol(service, ipv4_type.as_concrete_TypeRef());
        let mut details = (None, Vec::new());
        let (ipv4_method, static_ipv4, static_router) = match created(protocol) {
            None => (Ipv4Method::Unknown, Vec::new(), None),
            Some(protocol) => {
                let protocol = protocol.as_CFTypeRef();
                let settings = SCNetworkProtocolGetConfiguration(protocol);
                let settings =
                    (!settings.is_null()).then(|| Dictionary::wrap_under_get_rule(settings));
                if let Some(settings) = &settings {
                    details = ipv4_details(settings);
                }
                ipv4_settings(
                    SCNetworkProtocolGetEnabled(protocol) != 0,
                    settings.as_ref(),
                )
            }
        };
        let interface = SCNetworkServiceGetInterface(service);
        let (dhcp_client_id, unsupported) = details;
        let record = ServiceRecord {
            service: NetworkService {
                id: text(SCNetworkServiceGetServiceID(service))?,
                name: text(SCNetworkServiceGetName(service)),
                enabled: SCNetworkServiceGetEnabled(service) != 0,
                ipv4_method,
                static_ipv4,
                static_router,
            },
            port: if interface.is_null() {
                Port::default()
            } else {
                port(interface)
            },
        };
        Some(SavedService {
            record,
            dhcp_client_id,
            unsupported,
        })
    }
}

/// The DHCP client ID, and the names of everything that a static address with a router or
/// plain DHCP does not have.
fn ipv4_details(settings: &Dictionary) -> (Option<String>, Vec<String>) {
    let dhcp = string(settings, "ConfigMethod").as_deref() == Some("DHCP");
    let client_id = string(settings, "DHCPClientID").filter(|_| dhcp);
    let expected: &[&str] = match (dhcp, &client_id) {
        (true, Some(_)) => &["ConfigMethod", "DHCPClientID"],
        (true, None) => &["ConfigMethod"],
        (false, _) => &["ConfigMethod", "Addresses", "SubnetMasks", "Router"],
    };
    let (keys, _) = settings.get_keys_and_values();
    let mut others: Vec<String> = keys
        .into_iter()
        // SAFETY: the keys of a property list dictionary are strings owned by it.
        .map(|key| unsafe { CFString::wrap_under_get_rule(key.cast()) }.to_string())
        .filter(|key| !expected.contains(&key.as_str()))
        .collect();
    others.sort();
    (client_id, others)
}

fn ipv4_settings(
    enabled: bool,
    settings: Option<&Dictionary>,
) -> (Ipv4Method, Vec<Ipv4Assignment>, Option<Ipv4Addr>) {
    let nothing = |method| (method, Vec::new(), None);
    if !enabled {
        return nothing(Ipv4Method::Other);
    }
    let Some(settings) = settings else {
        return nothing(Ipv4Method::Unknown);
    };
    match string(settings, "ConfigMethod").as_deref() {
        Some("DHCP") => nothing(Ipv4Method::Dhcp),
        Some("Manual") => match static_settings(settings) {
            Some((addresses, router)) => (Ipv4Method::Static, addresses, router),
            None => nothing(Ipv4Method::Unknown),
        },
        Some(_) => nothing(Ipv4Method::Other),
        None => nothing(Ipv4Method::Unknown),
    }
}

/// `None` if any part is malformed, so that a partial configuration is never shown.
fn static_settings(settings: &Dictionary) -> Option<(Vec<Ipv4Assignment>, Option<Ipv4Addr>)> {
    let addresses = strings(settings, "Addresses")?;
    let masks = strings(settings, "SubnetMasks")?;
    if addresses.is_empty() || addresses.len() != masks.len() {
        return None;
    }
    let assignments = addresses
        .iter()
        .zip(&masks)
        .map(|(address, mask)| {
            Some(Ipv4Assignment {
                address: address.parse().ok()?,
                prefix: Some(prefix_of(mask.parse().ok()?)?),
            })
        })
        .collect::<Option<_>>()?;
    let router = match string(settings, "Router") {
        Some(router) if !router.is_empty() => Some(router.parse().ok()?),
        _ => None,
    };
    Some((assignments, router))
}

/// Interfaces that SystemConfiguration can configure and that exist now.
pub(crate) fn ports() -> Result<Vec<Port>, InventoryError> {
    // SAFETY: the array is checked for null and released by its wrapper, which keeps
    // the interfaces alive while they are read.
    unsafe {
        let interfaces = SCNetworkInterfaceCopyAll();
        if interfaces.is_null() {
            return Err(InventoryError::InterfaceListUnavailable);
        }
        Ok(CFArray::<CFType>::wrap_under_create_rule(interfaces)
            .iter()
            .map(|interface| port(interface.as_CFTypeRef()))
            .collect())
    }
}

/// # Safety
/// `interface` must be a valid `SCNetworkInterfaceRef`.
unsafe fn port(interface: SCNetworkInterfaceRef) -> Port {
    // SAFETY: `interface` is valid and `text` accepts null.
    unsafe {
        Port {
            bsd_name: text(SCNetworkInterfaceGetBSDName(interface)),
            interface_type: text(SCNetworkInterfaceGetInterfaceType(interface)),
            hardware_name: text(SCNetworkInterfaceGetLocalizedDisplayName(interface)),
            hardware_mac: text(SCNetworkInterfaceGetHardwareAddressString(interface))
                .map(|mac| mac.to_ascii_lowercase()),
        }
    }
}

/// The entries with these keys, and those that match a pattern, from the live state of
/// macOS. One call, so that all values belong to the same moment. `None` when macOS does
/// not answer; a key without an entry is left out.
fn store_values(keys: &[&str], patterns: &[&str]) -> Option<Dictionary> {
    let array = |names: &[&str]| {
        let names: Vec<_> = names.iter().map(|name| CFString::new(name)).collect();
        CFArray::from_CFTypes(&names)
    };
    let (keys, patterns) = (array(keys), array(patterns));
    let client = CFString::new(CLIENT_NAME);
    // SAFETY: the arguments are valid for both calls, and both results are checked for
    // null and released by their wrappers. Every stored value is a property list.
    unsafe {
        let store = SCDynamicStoreCreate(
            ptr::null(),
            client.as_concrete_TypeRef(),
            None,
            ptr::null_mut(),
        );
        let store = created(store.cast::<c_void>())?;
        let values = SCDynamicStoreCopyMultiple(
            store.as_CFTypeRef().cast(),
            keys.as_concrete_TypeRef(),
            patterns.as_concrete_TypeRef(),
        );
        (!values.is_null()).then(|| Dictionary::wrap_under_create_rule(values))
    }
}

/// Every entry that is a dictionary, with its key.
fn entries(values: &Dictionary) -> Vec<(String, Dictionary)> {
    let (keys, _) = values.get_keys_and_values();
    keys.into_iter()
        .filter_map(|key| {
            // SAFETY: the keys of a property list dictionary are strings owned by `values`.
            let key = unsafe { CFString::wrap_under_get_rule(key.cast()) };
            Some((key.to_string(), dictionary(values, &key)?))
        })
        .collect()
}

pub(crate) fn live_state() -> Result<LiveState, InventoryError> {
    const PRIMARY: &str = "State:/Network/Global/IPv4";
    let values = store_values(
        &[PRIMARY],
        &[
            "State:/Network/Interface/[^/]+/Link",
            "State:/Network/Service/[^/]+/IPv4",
            "State:/Network/Service/[^/]+/DHCP",
        ],
    )
    .ok_or(InventoryError::NetworkStateUnavailable)?;

    let mut state = LiveState::default();
    for (key, entry) in entries(&values) {
        match key.split('/').collect::<Vec<_>>()[..] {
            _ if key == PRIMARY => state.primary_interface = string(&entry, "PrimaryInterface"),
            [_, _, "Interface", name, _] => {
                let active = entry.find(CFString::new("Active"));
                if let Some(active) = active.and_then(|value| value.downcast::<CFBoolean>()) {
                    state.links.push((name.to_owned(), active.into()));
                }
            }
            // macOS removes this entry when the lease ends.
            [_, _, "Service", id, "DHCP"] => state.dhcp_leases.push(id.to_owned()),
            [_, _, "Service", id, _] => {
                if let Some(interface) = string(&entry, "InterfaceName") {
                    state.services.push(LiveService {
                        id: id.to_owned(),
                        interface,
                        router: string(&entry, "Router").and_then(|router| router.parse().ok()),
                    });
                }
            }
            _ => {}
        }
    }
    Ok(state)
}

const GLOBAL_DNS: &str = "State:/Network/Global/DNS";

/// DNS servers in use, in order. `None` when they cannot be read.
pub(crate) fn name_servers() -> Option<Vec<String>> {
    Some(general_servers(&store_values(&[GLOBAL_DNS], &[])?))
}

/// Without any network there is no entry.
fn general_servers(values: &Dictionary) -> Vec<String> {
    dictionary(values, &CFString::new(GLOBAL_DNS))
        .and_then(|entry| strings(&entry, SERVERS))
        .unwrap_or_default()
}

const SERVERS: &str = "ServerAddresses";

pub(crate) fn dns_servers() -> Option<DnsServers> {
    let values = store_values(
        &[GLOBAL_DNS],
        &[
            "State:/Network/Service/[^/]+/(IPv4|IPv6|DNS)",
            "Setup:/Network/Service/[^/]+/DNS",
        ],
    )?;
    Some(find_dns_servers(&values))
}

fn find_dns_servers(values: &Dictionary) -> DnsServers {
    #[derive(Default)]
    struct Service {
        interface: Option<String>,
        received: Option<Vec<String>>,
        typed: Option<Vec<String>>,
    }
    let mut services: BTreeMap<String, Service> = BTreeMap::new();
    for (key, entry) in entries(values) {
        let parts: Vec<_> = key.split('/').collect();
        let [domain, _, "Service", id, kind] = parts[..] else {
            continue;
        };
        let service = services.entry(id.to_owned()).or_default();
        let servers = || strings(&entry, SERVERS).filter(|servers| !servers.is_empty());
        if domain == "Setup:" {
            service.typed = servers();
            continue;
        }
        if service.interface.is_none() {
            service.interface = string(&entry, "InterfaceName");
        }
        if kind == "DNS" {
            service.received = servers();
        }
    }
    let interfaces = services.into_values().filter_map(|service| {
        // Saved settings of a service that is not in use have no interface here.
        let interface = service.interface?;
        let manual = service.typed.is_some();
        // macOS uses typed servers instead of those of the network.
        let servers = service.typed.or(service.received).unwrap_or_default();
        Some(InterfaceDns {
            interface,
            servers,
            manual,
        })
    });
    DnsServers {
        general: general_servers(values),
        interfaces: interfaces.collect(),
    }
}

/// Every interface that exists now, in kernel order.
pub(crate) fn kernel_interfaces() -> Result<Vec<KernelInterface>, InventoryError> {
    let rates = baud_rates()?;
    let mut interfaces: Vec<KernelInterface> = Vec::new();
    let mut list = ptr::null_mut();
    // SAFETY: `list` is a valid out pointer.
    if unsafe { libc::getifaddrs(&mut list) } != 0 {
        return Err(InventoryError::InterfaceListUnavailable);
    }
    let mut next = list;
    // SAFETY: getifaddrs returned a linked list that stays valid until freeifaddrs.
    // Sockaddrs are read only within their own length, see `sockaddr_bytes`.
    unsafe {
        while let Some(entry) = next.as_ref() {
            next = entry.ifa_next;
            let name = CStr::from_ptr(entry.ifa_name).to_string_lossy();
            let index = match interfaces.iter().position(|known| known.name == name) {
                Some(index) => index,
                None => {
                    interfaces.push(KernelInterface {
                        name: name.into_owned(),
                        ..KernelInterface::default()
                    });
                    interfaces.len() - 1
                }
            };
            let interface = &mut interfaces[index];
            let address = sockaddr_bytes(entry.ifa_addr);
            match address.get(1).map(|family| i32::from(*family)) {
                Some(libc::AF_LINK) => {
                    interface.mac = link_address(address);
                    let index = u16::from_ne_bytes([address[2], address[3]]);
                    interface.baud_rate = rates
                        .iter()
                        .find(|(known, _)| *known == index)
                        .map(|(_, rate)| *rate);
                }
                Some(libc::AF_INET) => {
                    let mask = sockaddr_bytes(entry.ifa_netmask);
                    interface.ipv4.push(Ipv4Assignment {
                        address: ipv4(address),
                        prefix: (!mask.is_empty()).then(|| prefix_of(ipv4(mask))).flatten(),
                    });
                }
                _ => {}
            }
        }
        libc::freeifaddrs(list);
    }
    Ok(interfaces)
}

/// The bytes of a sockaddr as its length field states. Empty for null.
///
/// # Safety
/// `address` must be null or point to a BSD sockaddr valid for its own length.
unsafe fn sockaddr_bytes<'a>(address: *const libc::sockaddr) -> &'a [u8] {
    if address.is_null() {
        return &[];
    }
    // SAFETY: the first byte is the length, and the caller guarantees that many bytes.
    unsafe {
        let bytes = address.cast::<u8>();
        std::slice::from_raw_parts(bytes, usize::from(*bytes))
    }
}

/// Address part of a `sockaddr_in`. The kernel cuts trailing zero bytes off netmasks.
fn ipv4(sockaddr: &[u8]) -> Ipv4Addr {
    let byte = |at| sockaddr.get(at).copied().unwrap_or(0);
    Ipv4Addr::new(byte(4), byte(5), byte(6), byte(7))
}

/// The 6-byte hardware address of a `sockaddr_dl`, if it has one.
fn link_address(sockaddr: &[u8]) -> Option<String> {
    let name_length = usize::from(*sockaddr.get(5)?);
    let start = 8 + name_length;
    let mac = sockaddr.get(start..start + usize::from(*sockaddr.get(6)?))?;
    let mac: &[u8; 6] = mac.try_into().ok()?;
    (*mac != [0; 6]).then(|| mac.map(|byte| format!("{byte:02x}")).join(":"))
}

/// Interface index and nominal rate. `getifaddrs` only has a 32-bit rate, which
/// cannot express 10 Gb/s.
fn baud_rates() -> Result<Vec<(u16, u64)>, InventoryError> {
    let buffer = route_sysctl(libc::NET_RT_IFLIST2, 0)
        .map_err(|_| InventoryError::InterfaceListUnavailable)?;
    Ok(messages(&buffer)
        .filter_map(|message| {
            let header: libc::if_msghdr2 = header(message, libc::RTM_IFINFO2)?;
            Some((header.ifm_index, header.ifm_data.ifi_baudrate))
        })
        .collect())
}

pub(crate) fn interface_index(name: &str) -> Option<u32> {
    let name = CString::new(name).ok()?;
    // SAFETY: the name is NUL-terminated and outlives the call.
    Some(unsafe { libc::if_nametoindex(name.as_ptr()) }).filter(|index| *index != 0)
}

/// Hardware address the kernel holds for an IPv4 neighbour of an interface. `None` when
/// it has no answer from that address.
pub(crate) fn neighbor(target: Ipv4Addr, interface: u32) -> io::Result<Option<String>> {
    Ok(find_neighbor(&neighbor_table()?, target, interface))
}

fn neighbor_table() -> io::Result<Vec<u8>> {
    route_sysctl(libc::NET_RT_FLAGS, libc::RTF_LLINFO)
}

fn find_neighbor(table: &[u8], target: Ipv4Addr, interface: u32) -> Option<String> {
    neighbor_records(table)
        .filter(|(route, link)| route.destination == target && link_index(link) == interface)
        .find_map(|(_, link)| link_address(link))
}

/// The entries of a neighbour table, each with its `sockaddr_dl`.
fn neighbor_records(table: &[u8]) -> impl Iterator<Item = (RouteRecord<'_>, &[u8])> {
    messages(table).filter_map(|message| {
        let route = route_record(message)?;
        let link = route.gateway?;
        (link.len() >= 8 && i32::from(link[1]) == libc::AF_LINK).then_some((route, link))
    })
}

fn link_index(link: &[u8]) -> u32 {
    u32::from(u16::from_ne_bytes([link[2], link[3]]))
}

/// The whole neighbour (ARP) cache of the kernel.
pub(crate) fn neighbors() -> io::Result<Vec<Neighbor>> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |time| time.as_secs() as i64);
    Ok(list_neighbors(&neighbor_table()?, now, interface_name))
}

/// `now` is in seconds of the Unix clock, like the expiry in the table.
fn list_neighbors(table: &[u8], now: i64, name: impl Fn(u32) -> Option<String>) -> Vec<Neighbor> {
    neighbor_records(table)
        .map(|(route, link)| {
            let mac = link_address(link);
            let expires = i64::from(route.header.rtm_rmx.rmx_expire);
            Neighbor {
                address: route.destination,
                interface: name(link_index(link)),
                state: match mac {
                    None if link[6] == 0 => NeighborState::Incomplete,
                    None => NeighborState::Unknown,
                    Some(_) if expires == 0 => NeighborState::Permanent,
                    Some(_) if expires > now => NeighborState::Learned,
                    Some(_) => NeighborState::Expired,
                },
                mac,
                group: route.header.rtm_flags & (libc::RTF_MULTICAST | libc::RTF_BROADCAST) != 0,
            }
        })
        .collect()
}

/// Whether the kernel would send to `target` straight out of `interface`, for a socket
/// bound to that interface. False for a gateway, another interface or no route.
pub(crate) fn is_direct(target: Ipv4Addr, interface: u32) -> io::Result<bool> {
    let answer = ask_route(target, Some(interface))?;
    let route = answer.as_deref().and_then(route_record);
    Ok(route.is_some_and(|route| direct(&route.header, interface)))
}

/// The route the kernel would take to `target` for an ordinary socket, and the address it
/// would send from. `None` when it has no route.
pub(crate) fn lookup(target: Ipv4Addr) -> io::Result<Option<(RouteEntry, Option<Ipv4Addr>)>> {
    let Some(answer) = ask_route(target, None)? else {
        return Ok(None);
    };
    let route = route_record(&answer).ok_or(io::ErrorKind::InvalidData)?;
    Ok(Some((route_entry(&route, interface_name), route.source)))
}

/// A question about one route. `interface` asks for a socket bound to it.
fn route_request(target: Ipv4Addr, interface: Option<u32>, question: i32) -> io::Result<Vec<u8>> {
    const DESTINATION_LENGTH: usize = 16;
    // SAFETY: the header is plain integers, for which all zeroes is valid.
    let mut request: libc::rt_msghdr = unsafe { std::mem::zeroed() };
    let mut addresses = vec![0u8; DESTINATION_LENGTH];
    addresses[0] = DESTINATION_LENGTH as u8;
    addresses[1] = libc::AF_INET as u8;
    addresses[4..8].copy_from_slice(&target.octets());
    request.rtm_version = libc::RTM_VERSION as u8;
    // The only message type an ordinary user may send; it changes nothing.
    request.rtm_type = libc::RTM_GET as u8;
    request.rtm_flags = libc::RTF_UP | libc::RTF_HOST;
    request.rtm_addrs = libc::RTA_DST;
    request.rtm_seq = question;
    match interface {
        Some(index) => {
            request.rtm_index = u16::try_from(index).map_err(|_| io::ErrorKind::InvalidInput)?;
            request.rtm_flags |= libc::RTF_IFSCOPE;
        }
        None => {
            // An empty link address asks for the interface and the source address too.
            let length = size_of::<libc::sockaddr_dl>();
            request.rtm_addrs |= libc::RTA_IFP;
            addresses.extend([length as u8, libc::AF_LINK as u8]);
            addresses.resize(DESTINATION_LENGTH + length, 0);
        }
    }
    let mut bytes = vec![0u8; size_of::<libc::rt_msghdr>()];
    request.rtm_msglen = (bytes.len() + addresses.len()) as u16;
    // SAFETY: the buffer is as long as the header and the write needs no alignment.
    unsafe { ptr::write_unaligned(bytes.as_mut_ptr().cast(), request) };
    bytes.extend(addresses);
    Ok(bytes)
}

/// A number of its own for each question. Every routing socket of this process also gets
/// the answers to the questions of the others.
static NEXT_QUESTION: AtomicI32 = AtomicI32::new(1);

/// The message with the answer of the kernel, or `None` when it has no route. Sends
/// nothing to a network: a routing socket ends in the kernel.
fn ask_route(target: Ipv4Addr, interface: Option<u32>) -> io::Result<Option<Vec<u8>>> {
    let question = NEXT_QUESTION.fetch_add(1, Ordering::Relaxed);
    let request = route_request(target, interface, question)?;
    let deadline = Instant::now() + Duration::from_secs(1);
    // A socket of its own, so no older message waits in it.
    let socket = Socket::new(
        Domain::from(libc::PF_ROUTE),
        Type::from(libc::SOCK_RAW),
        None::<Protocol>,
    )?;
    // The messages of other programs must not push the answer out.
    socket.set_recv_buffer_size(256 * 1024)?;
    if let Err(error) = socket.send(&request) {
        return match error.raw_os_error() {
            Some(libc::ESRCH) => Ok(None),
            _ => Err(error),
        };
    }
    let mut buffer = [0u8; 2048];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        // Zero would mean no limit.
        socket.set_read_timeout(Some(left.max(Duration::from_millis(1))))?;
        let length = io::Read::read(&mut &socket, &mut buffer)?;
        // Every routing socket also receives the messages of other programs.
        let answer = messages(&buffer[..length]).find_map(|message| {
            let answer: libc::rt_msghdr = header(message, libc::RTM_GET)?;
            let own = answer.rtm_seq == question && answer.rtm_pid as u32 == std::process::id();
            own.then_some((answer.rtm_errno, message))
        });
        if let Some((error, message)) = answer {
            return match error {
                0 => Ok(Some(message.to_vec())),
                libc::ESRCH => Ok(None),
                error => Err(io::Error::from_raw_os_error(error)),
            };
        }
    }
}

const BLOCKED: i32 = libc::RTF_REJECT | libc::RTF_BLACKHOLE;

fn direct(route: &libc::rt_msghdr, interface: u32) -> bool {
    route.rtm_flags & libc::RTF_UP != 0
        && route.rtm_flags & (libc::RTF_GATEWAY | BLOCKED) == 0
        && u32::from(route.rtm_index) == interface
}

/// One message about a route, with the addresses that this module uses.
struct RouteRecord<'a> {
    header: libc::rt_msghdr,
    destination: Ipv4Addr,
    /// An IPv4 address or a link, see [`libc::RTF_GATEWAY`].
    gateway: Option<&'a [u8]>,
    mask: Option<Ipv4Addr>,
    /// Address of this Mac that the route sends from.
    source: Option<Ipv4Addr>,
}

fn route_record(message: &[u8]) -> Option<RouteRecord<'_>> {
    let header: libc::rt_msghdr = header(message, libc::RTM_GET)?;
    let mut rest = message.get(size_of::<libc::rt_msghdr>()..)?;
    // The addresses follow in the order of their bits.
    let mut found: [Option<&[u8]>; 8] = [None; 8];
    for (bit, slot) in found.iter_mut().enumerate() {
        if header.rtm_addrs & (1 << bit) == 0 {
            continue;
        }
        let Some(address) = rest
            .first()
            .and_then(|length| rest.get(..usize::from(*length)))
        else {
            break;
        };
        // Padded to 4 bytes, which also an empty sockaddr takes up.
        rest = rest
            .get(address.len().max(1).next_multiple_of(4)..)
            .unwrap_or(&[]);
        *slot = Some(address);
    }
    let address = |bit: i32| found[bit.trailing_zeros() as usize];
    let inet =
        |address: &&[u8]| address.get(1).map(|family| i32::from(*family)) == Some(libc::AF_INET);
    Some(RouteRecord {
        header,
        destination: address(libc::RTA_DST).filter(inet).map(ipv4)?,
        gateway: address(libc::RTA_GATEWAY),
        // The kernel leaves out the family of a mask.
        mask: address(libc::RTA_NETMASK).map(ipv4),
        source: address(libc::RTA_IFA).filter(inet).map(ipv4),
    })
}

/// Every IPv4 route of the kernel, except copies it made of a wider route for one host.
pub(crate) fn routes() -> io::Result<Vec<Route>> {
    Ok(find_routes(
        &route_sysctl(libc::NET_RT_DUMP, 0)?,
        interface_name,
    ))
}

/// The usable routes of a table.
fn usable_routes(table: &[u8]) -> impl Iterator<Item = RouteRecord<'_>> {
    messages(table)
        .filter_map(route_record)
        .filter(|route| route.header.rtm_flags & libc::RTF_UP != 0)
}

fn find_routes(table: &[u8], name: impl Fn(u32) -> Option<String>) -> Vec<Route> {
    usable_routes(table)
        .filter(|route| route.header.rtm_flags & libc::RTF_WASCLONED == 0)
        .filter_map(|route| {
            // A mask with holes counts as the wider network that contains all of it.
            let prefix = match route.mask {
                _ if route.header.rtm_flags & libc::RTF_HOST != 0 => 32,
                Some(mask) => mask.to_bits().leading_ones() as u8,
                None => 0,
            };
            Some(Route {
                destination: route.destination,
                prefix,
                interface: name(u32::from(route.header.rtm_index))?,
            })
        })
        .collect()
}

/// The routing table as `netstat` shows it, with the copies for one host.
pub(crate) fn route_table() -> io::Result<Vec<RouteEntry>> {
    Ok(list_routes(
        &route_sysctl(libc::NET_RT_DUMP, 0)?,
        interface_name,
    ))
}

fn list_routes(table: &[u8], name: impl Fn(u32) -> Option<String>) -> Vec<RouteEntry> {
    usable_routes(table)
        .map(|route| route_entry(&route, &name))
        .collect()
}

fn route_entry(route: &RouteRecord, name: impl Fn(u32) -> Option<String>) -> RouteEntry {
    let flags = route.header.rtm_flags;
    let prefix = match route.mask {
        _ if flags & libc::RTF_HOST != 0 => Some(32),
        Some(mask) => prefix_of(mask),
        None => route.destination.is_unspecified().then_some(0),
    };
    let next_hop = if flags & BLOCKED != 0 {
        NextHop::Blocked
    } else if flags & libc::RTF_GATEWAY != 0 {
        let inet = |address: &&[u8]| address.len() >= 8 && i32::from(address[1]) == libc::AF_INET;
        NextHop::Gateway {
            address: route.gateway.filter(inet).map(ipv4),
        }
    } else {
        NextHop::Direct
    };
    RouteEntry {
        destination: route.destination,
        prefix,
        next_hop,
        interface: name(u32::from(route.header.rtm_index)),
        scoped: flags & libc::RTF_IFSCOPE != 0,
        cloned: flags & libc::RTF_WASCLONED != 0,
    }
}

fn interface_name(index: u32) -> Option<String> {
    let mut name = [0; libc::IF_NAMESIZE];
    // SAFETY: the buffer has the size the function requires, and it is NUL-terminated
    // when the result is not null.
    unsafe {
        (!libc::if_indextoname(index, name.as_mut_ptr()).is_null())
            .then(|| CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned())
    }
}

/// A login from another computer. `None` when there is none, because Screen Sharing and
/// remote commands without a terminal are not recorded as logins.
pub(crate) fn remote_session() -> Option<bool> {
    let mut remote = std::env::var_os("SSH_CONNECTION").is_some();
    // SAFETY: only `observe` uses this database, behind the lock of its caller, and each
    // entry is read before the next call.
    unsafe {
        libc::setutxent();
        while let Some(entry) = libc::getutxent().as_ref() {
            remote |= entry.ut_type == libc::USER_PROCESS && is_remote(&entry.ut_host);
        }
        libc::endutxent();
    }
    remote.then_some(true)
}

/// X11 and terminal programs enter local displays such as `:0`.
fn is_remote(host: &[std::ffi::c_char]) -> bool {
    !matches!(host.first().map(|byte| *byte as u8), None | Some(0 | b':'))
}

/// Time since some fixed moment. Unlike [`Instant`], it goes on while the Mac sleeps.
pub(crate) fn continuous_time() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid out pointer. This clock always exists on macOS.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// Reads a table of the routing sysctl.
fn route_sysctl(table: i32, argument: i32) -> io::Result<Vec<u8>> {
    let family = if table == libc::NET_RT_FLAGS || table == libc::NET_RT_DUMP {
        libc::AF_INET
    } else {
        0
    };
    let mut query = [libc::CTL_NET, libc::PF_ROUTE, 0, family, table, argument];
    let mut sysctl = |buffer: *mut c_void, length: &mut usize| {
        // SAFETY: `buffer` is null or has room for `length` bytes; nothing is set.
        match unsafe { libc::sysctl(query.as_mut_ptr(), 6, buffer, length, ptr::null_mut(), 0) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    };
    let mut length = 0;
    sysctl(ptr::null_mut(), &mut length)?;
    // Room for entries that appear between the two calls.
    length += 4096;
    let mut buffer = vec![0u8; length];
    sysctl(buffer.as_mut_ptr().cast(), &mut length)?;
    buffer.truncate(length);
    Ok(buffer)
}

/// Splits a buffer into routing messages, which start with their own length.
fn messages(mut rest: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        let size = usize::from(u16::from_ne_bytes([*rest.first()?, *rest.get(1)?]));
        let message = rest.get(..size).filter(|_| size >= 4)?;
        rest = &rest[size..];
        Some(message)
    })
}

/// The header of a message, if it has the given type and is long enough.
fn header<T: RoutingHeader>(message: &[u8], kind: i32) -> Option<T> {
    (message.len() >= size_of::<T>() && i32::from(message[3]) == kind)
        // SAFETY: the message is long enough, and the trait allows any bytes.
        .then(|| unsafe { ptr::read_unaligned(message.as_ptr().cast()) })
}

/// # Safety
/// The type must be plain integers, so that any bytes are a valid value.
unsafe trait RoutingHeader {}
// SAFETY: both are C structs of integers.
unsafe impl RoutingHeader for libc::if_msghdr2 {}
// SAFETY: as above.
unsafe impl RoutingHeader for libc::rt_msghdr {}

/// Takes ownership of the result of a "Create" or "Copy" function.
///
/// # Safety
/// `object` must be null or a Core Foundation object that the caller owns.
pub(crate) unsafe fn created(object: *const c_void) -> Option<CFType> {
    // SAFETY: not null, and owned by the caller.
    (!object.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(object) })
}

/// # Safety
/// `string` must be null or a valid `CFStringRef`.
pub(crate) unsafe fn text(string: CFStringRef) -> Option<String> {
    // SAFETY: not null, and retained by the wrapper while it is read.
    (!string.is_null()).then(|| unsafe { CFString::wrap_under_get_rule(string) }.to_string())
}

fn string(dictionary: &Dictionary, key: &str) -> Option<String> {
    let value = dictionary.find(CFString::new(key))?;
    Some(value.downcast::<CFString>()?.to_string())
}

/// `None` if the value is absent, not an array, or has an element that is not a string.
pub(crate) fn strings(dictionary: &Dictionary, key: &str) -> Option<Vec<String>> {
    let array = dictionary.find(CFString::new(key))?.downcast::<CFArray>()?;
    array
        .iter()
        .map(|element| {
            // SAFETY: elements of a property list array are Core Foundation objects.
            let element = unsafe { CFType::wrap_under_get_rule(*element) };
            Some(element.downcast::<CFString>()?.to_string())
        })
        .collect()
}

fn dictionary(parent: &Dictionary, key: &CFString) -> Option<Dictionary> {
    let value = parent.find(key)?.downcast::<CFDictionary>()?;
    // SAFETY: the keys of a property list dictionary are strings.
    Some(unsafe { Dictionary::wrap_under_get_rule(value.as_concrete_TypeRef()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_netmask_cut_short_by_the_kernel_is_padded_with_zeros() {
        // Length 5: only the first mask byte is stored.
        assert_eq!(ipv4(&[5, 0, 0, 0, 255]), Ipv4Addr::new(255, 0, 0, 0));
        assert_eq!(
            ipv4(&[7, 0, 0, 0, 255, 255, 254]),
            Ipv4Addr::new(255, 255, 254, 0)
        );
        assert_eq!(ipv4(&[0]), Ipv4Addr::UNSPECIFIED);
    }

    #[test]
    fn only_contiguous_masks_have_a_prefix() {
        let prefix = |mask: [u8; 4]| prefix_of(mask.into());
        assert_eq!(prefix([0, 0, 0, 0]), Some(0));
        assert_eq!(prefix([255, 255, 254, 0]), Some(23));
        assert_eq!(prefix([255, 255, 255, 255]), Some(32));
        assert_eq!(prefix([255, 0, 255, 0]), None);
        assert_eq!(prefix([0, 0, 0, 255]), None);
    }

    #[test]
    fn link_address_follows_the_interface_name() {
        let mut bytes = vec![20, 18, 1, 0, 6, 3, 6, 0];
        bytes.extend(b"en9\x02\x00\x00\x00\x00\xab");
        assert_eq!(link_address(&bytes).as_deref(), Some("02:00:00:00:00:ab"));
        assert_eq!(link_address(&bytes[..16]), None, "truncated");
        bytes[6] = 0;
        assert_eq!(link_address(&bytes), None, "no address");
    }
    const HEADER: usize = size_of::<libc::rt_msghdr>();

    /// One entry of the neighbour table, laid out by hand.
    fn neighbor_message(address: [u8; 4], interface: u8, mac: &[u8]) -> Vec<u8> {
        let mut message = vec![0u8; HEADER];
        message[2] = 5; // RTM_VERSION
        message[3] = 4; // RTM_GET
        message[12] = 3; // rtm_addrs: RTA_DST | RTA_GATEWAY
        let [a, b, c, d] = address;
        message.extend([16, 2, 0, 0, a, b, c, d, 0, 0, 0, 0, 0, 0, 0, 0]);
        message.extend([20, 18, interface, 0, 6, 0, mac.len() as u8, 0]);
        message.extend(mac);
        message.resize(HEADER + 36, 0);
        message[0] = message.len() as u8;
        message
    }

    #[test]
    fn a_neighbor_is_found_by_address_and_interface() {
        let mac = [2, 0, 0, 0, 0, 0xAB];
        let other = [2, 0, 0, 0, 0, 0xCD];
        let table = [
            neighbor_message([192, 0, 2, 7], 4, &other),
            neighbor_message([192, 0, 2, 8], 5, &[]),
            neighbor_message([192, 0, 2, 7], 5, &mac),
        ]
        .concat();
        let find = |last, interface| find_neighbor(&table, [192, 0, 2, last].into(), interface);
        assert_eq!(find(7, 5).as_deref(), Some("02:00:00:00:00:ab"));
        assert_eq!(find(7, 4).as_deref(), Some("02:00:00:00:00:cd"));
        assert_eq!(find(7, 6), None, "another interface");
        assert_eq!(find(8, 5), None, "no answer yet");
        assert_eq!(find(9, 5), None, "absent");
        for length in 0..table.len() {
            find_neighbor(&table[..length], [192, 0, 2, 7].into(), 5);
        }
    }

    /// One route, laid out by hand: destination, gateway and mask.
    fn route_message(destination: [u8; 4], flags: i32, mask: Option<&[u8]>) -> Vec<u8> {
        let mut message = vec![0u8; HEADER];
        message[2] = 5; // RTM_VERSION
        message[3] = 4; // RTM_GET
        message[4] = 5; // rtm_index
        message[8..12].copy_from_slice(&(flags | libc::RTF_UP).to_ne_bytes());
        message[12] = if mask.is_some() { 7 } else { 3 };
        let [a, b, c, d] = destination;
        message.extend([16, 2, 0, 0, a, b, c, d, 0, 0, 0, 0, 0, 0, 0, 0]);
        message.extend([5, 18, 5, 0, 6, 0, 0, 0]); // padded to 8 bytes
        let mask = mask.unwrap_or_default();
        message.extend(mask);
        message.resize(message.len().next_multiple_of(4), 0);
        message[0] = message.len() as u8;
        message
    }

    #[test]
    fn routes_have_their_prefix_and_interface() {
        let table = [
            route_message([0, 0, 0, 0], libc::RTF_GATEWAY, Some(&[0, 0, 0, 0])),
            route_message([10, 0, 0, 0], 0, Some(&[5, 0, 0, 0, 255, 0, 0, 0])),
            route_message([172, 16, 0, 0], 0, Some(&[6, 0, 0, 0, 255, 240, 0, 0])),
            route_message([192, 0, 2, 7], libc::RTF_HOST, None),
            // A copy of the default route for one address on the Internet.
            route_message([2, 0, 0, 9], libc::RTF_HOST | libc::RTF_WASCLONED, None),
        ]
        .concat();
        let found = find_routes(&table, |index| Some(format!("if{index}")));
        let route = |destination: [u8; 4], prefix| Route {
            destination: destination.into(),
            prefix,
            interface: "if5".into(),
        };
        assert_eq!(
            found,
            [
                route([0, 0, 0, 0], 0),
                route([10, 0, 0, 0], 8),
                route([172, 16, 0, 0], 12),
                route([192, 0, 2, 7], 32),
            ]
        );
        for length in 0..table.len() {
            find_routes(&table[..length], |_| None);
        }
    }

    /// Asks the real kernel. Reading the table sends nothing.
    #[test]
    fn the_loopback_network_is_among_the_real_routes() {
        let loopback = Route {
            destination: Ipv4Addr::new(127, 0, 0, 0),
            prefix: 8,
            interface: "lo0".into(),
        };
        assert!(routes().unwrap().contains(&loopback));
    }

    /// One message laid out by hand: the header fields, then the addresses as they are.
    fn message(index: u8, flags: i32, addrs: u8, addresses: &[&[u8]]) -> Vec<u8> {
        let mut message = vec![0u8; HEADER];
        message[2] = 5; // RTM_VERSION
        message[3] = 4; // RTM_GET
        message[4] = index; // rtm_index
        message[8..12].copy_from_slice(&flags.to_ne_bytes());
        message[12] = addrs;
        for address in addresses {
            message.extend(*address);
            message.resize(message.len().max(1).next_multiple_of(4), 0);
        }
        message[0] = message.len() as u8;
        message
    }

    fn inet(a: u8, b: u8, c: u8, d: u8) -> [u8; 16] {
        [16, 2, 0, 0, a, b, c, d, 0, 0, 0, 0, 0, 0, 0, 0]
    }

    /// An interface without an address, as the gateway of a connected route.
    const LINK: [u8; 20] = [20, 18, 5, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    const EMPTY: [u8; 4] = [0; 4];
    // <net/route.h>
    const UP: i32 = 0x1;
    const GATEWAY: i32 = 0x2;
    const HOST: i32 = 0x4;
    const REJECT: i32 = 0x8;
    const BLACKHOLE: i32 = 0x1000;
    const CLONED: i32 = 0x2_0000;
    const BROADCAST: i32 = 0x40_0000;
    const MULTICAST: i32 = 0x80_0000;
    const SCOPED: i32 = 0x100_0000;

    #[test]
    fn the_route_table_tells_default_connected_host_and_vpn_routes_apart() {
        let table = [
            // default via 10.0.0.1 on en0
            message(
                5,
                UP | GATEWAY,
                7,
                &[&inet(0, 0, 0, 0), &inet(10, 0, 0, 1), &EMPTY],
            ),
            // default into a VPN tunnel, only for sockets bound to it
            message(9, UP | SCOPED, 7, &[&inet(0, 0, 0, 0), &LINK, &EMPTY]),
            // 10.0.0/23, connected
            message(
                5,
                UP,
                7,
                &[&inet(10, 0, 0, 0), &LINK, &[7, 0, 0, 0, 255, 255, 254]],
            ),
            // A network behind the VPN, and one whose only gateway is the tunnel.
            message(
                9,
                UP,
                7,
                &[&inet(100, 64, 0, 0), &LINK, &[6, 0, 0, 0, 255, 192]],
            ),
            // One host through another router
            message(
                5,
                UP | GATEWAY | HOST,
                3,
                &[&inet(192, 0, 2, 7), &inet(10, 0, 0, 2)],
            ),
            // A copy for one neighbour
            message(
                5,
                UP | HOST | CLONED | SCOPED,
                3,
                &[&inet(10, 0, 0, 9), &LINK],
            ),
            message(
                5,
                UP | GATEWAY | REJECT,
                7,
                &[
                    &inet(172, 16, 0, 0),
                    &inet(127, 0, 0, 1),
                    &[6, 0, 0, 0, 255, 240],
                ],
            ),
            message(5, UP | HOST | BLACKHOLE, 3, &[&inet(192, 0, 2, 8), &LINK]),
            // A gateway that is no IPv4 address, a mask with a hole, and no mask.
            message(
                5,
                UP | GATEWAY,
                7,
                &[&inet(192, 0, 2, 0), &LINK, &[8, 0, 0, 0, 255, 0, 255, 0]],
            ),
            message(7, UP, 3, &[&inet(192, 0, 2, 0), &LINK]),
            // Not usable now
            message(5, HOST, 3, &[&inet(192, 0, 2, 9), &LINK]),
        ]
        .concat();
        let name = |index| match index {
            5 => Some("en0".to_owned()),
            9 => Some("utun4".to_owned()),
            _ => None,
        };
        let found: Vec<_> = list_routes(&table, name)
            .into_iter()
            .map(|route| {
                (
                    route.destination.to_string(),
                    route.prefix,
                    route.next_hop,
                    route.interface.unwrap_or_default(),
                    route.scoped,
                    route.cloned,
                )
            })
            .collect();
        let via = |d| NextHop::Gateway {
            address: Some([10, 0, 0, d].into()),
        };
        let unknown = NextHop::Gateway { address: None };
        use NextHop::{Blocked, Direct};
        let expected = [
            ("0.0.0.0", Some(0), via(1), "en0", false, false),
            ("0.0.0.0", Some(0), Direct, "utun4", true, false),
            ("10.0.0.0", Some(23), Direct, "en0", false, false),
            ("100.64.0.0", Some(10), Direct, "utun4", false, false),
            ("192.0.2.7", Some(32), via(2), "en0", false, false),
            ("10.0.0.9", Some(32), Direct, "en0", true, true),
            ("172.16.0.0", Some(12), Blocked, "en0", false, false),
            ("192.0.2.8", Some(32), Blocked, "en0", false, false),
            ("192.0.2.0", None, unknown, "en0", false, false),
            ("192.0.2.0", None, Direct, "", false, false),
        ]
        .map(|(to, prefix, hop, name, scoped, cloned)| {
            (to.to_owned(), prefix, hop, name.to_owned(), scoped, cloned)
        });
        assert_eq!(found, expected);
        for length in 0..table.len() {
            list_routes(&table[..length], name);
        }
    }

    #[test]
    fn the_answer_to_a_lookup_holds_the_source_address() {
        let link = [8, 18, 5, 0, 6, 0, 0, 0];
        let answer = message(
            5,
            UP | GATEWAY,
            0x37, // DST, GATEWAY, NETMASK, IFP and IFA
            &[
                &inet(0, 0, 0, 0),
                &inet(10, 0, 0, 1),
                &EMPTY,
                &link,
                &inet(10, 0, 0, 5),
            ],
        );
        let route = route_record(&answer).unwrap();
        assert_eq!(route.source, Some([10, 0, 0, 5].into()));
        assert_eq!(route.mask, Some(Ipv4Addr::UNSPECIFIED));
        for length in 0..answer.len() {
            route_record(&answer[..length]);
        }
        // Without its address the source is unknown, not the one of another field.
        let cut = route_record(&answer[..answer.len() - 16]).unwrap();
        assert_eq!(cut.source, None);
    }

    #[test]
    fn neighbors_have_a_state_and_an_incomplete_entry_has_no_hardware_address() {
        let link = |mac: &[u8]| {
            let mut link = vec![20, 18, 5, 0, 6, 0, mac.len() as u8, 0];
            link.extend(mac);
            link.resize(20, 0);
            link
        };
        let entry = |last, flags, expires: i32, mac: &[u8]| {
            let address = inet(192, 0, 2, last);
            let mut message = message(5, UP | HOST | flags, 3, &[&address, &link(mac)]);
            // rtm_rmx starts at 36, and rmx_expire is its fourth field.
            message[48..52].copy_from_slice(&expires.to_ne_bytes());
            message
        };
        let mac = [2, 0, 0, 0, 0, 0xAB];
        let table = [
            entry(1, 0, 1001, &mac),
            entry(2, 0, 1000, &mac),
            entry(3, 0, 0, &mac),
            entry(4, 0, 1001, &[]),
            entry(5, REJECT, 900, &[]),
            entry(6, 0, 1001, &mac[..4]),
            entry(255, BROADCAST, 1001, &[255; 6]),
            entry(7, MULTICAST, 0, &mac),
        ]
        .concat();
        let found = list_neighbors(&table, 1000, |index| (index == 5).then(|| "en0".into()));
        let text = Some("02:00:00:00:00:ab");
        use NeighborState::*;
        let expected = [
            (1, Learned, text, false),
            (2, Expired, text, false),
            (3, Permanent, text, false),
            (4, Incomplete, None, false),
            (5, Incomplete, None, false),
            (6, Unknown, None, false),
            (255, Learned, Some("ff:ff:ff:ff:ff:ff"), true),
            (7, Permanent, text, true),
        ]
        .map(|(last, state, mac, group)| Neighbor {
            address: [192, 0, 2, last].into(),
            interface: Some("en0".into()),
            mac: mac.map(Into::into),
            state,
            group,
        });
        assert_eq!(found, expected);
        assert_eq!(list_neighbors(&table, 1000, |_| None)[0].interface, None);
        for length in 0..table.len() {
            list_neighbors(&table[..length], 1000, |_| None);
        }
    }

    #[test]
    fn a_question_about_a_route_is_never_a_change() {
        let target = Ipv4Addr::new(192, 0, 2, 1);
        for (interface, addrs, flags, length) in [
            (None, 0x11, UP | HOST, 16 + 20),
            (Some(5), 0x01, UP | HOST | SCOPED, 16),
        ] {
            let request = route_request(target, interface, 7).unwrap();
            assert_eq!(request.len(), HEADER + length);
            assert_eq!(usize::from(request[0]), request.len());
            assert_eq!(request[3], 4, "RTM_GET");
            assert_eq!(request[4], interface.unwrap_or(0) as u8);
            assert_eq!(request[8..12], flags.to_ne_bytes());
            assert_eq!(request[12], addrs);
            assert_eq!(request[20..24], 7i32.to_ne_bytes());
            assert_eq!(request[HEADER + 4..HEADER + 8], [192, 0, 2, 1]);
        }
        assert!(route_request(target, Some(70_000), 7).is_err());
    }

    /// Asks the real kernel. Reading sends nothing.
    /// A scan asks about its targets while the user looks up another address.
    #[test]
    fn questions_at_the_same_time_get_their_own_answers() {
        let loopback = interface_index("lo0").unwrap();
        std::thread::scope(|scope| {
            for last in 1..=8 {
                scope.spawn(move || {
                    let scoped = (last % 2 == 0).then_some(loopback);
                    for _ in 0..300 {
                        let target = Ipv4Addr::new(127, 0, 0, last);
                        let answer = ask_route(target, scoped).unwrap().unwrap();
                        // Only the question without an interface gets the source address.
                        let source = route_record(&answer).unwrap().source;
                        assert_eq!(source.is_some(), scoped.is_none(), "{target}");
                    }
                });
            }
        });
    }

    #[test]
    fn the_real_route_to_loopback_is_direct() {
        let (route, source) = lookup(Ipv4Addr::LOCALHOST).unwrap().unwrap();
        assert_eq!(route.interface.as_deref(), Some("lo0"));
        assert_eq!(route.next_hop, NextHop::Direct);
        assert_eq!(source, Some(Ipv4Addr::LOCALHOST));
        let table = route_table().unwrap();
        let loopback = |entry: &&RouteEntry| entry.destination == Ipv4Addr::new(127, 0, 0, 0);
        assert_eq!(table.iter().find(loopback).unwrap().prefix, Some(8));
        neighbors().unwrap();
    }

    #[test]
    fn only_a_login_from_another_host_is_remote() {
        let host = |text: &str| text.bytes().map(|byte| byte as i8).collect::<Vec<_>>();
        assert!(is_remote(&host("192.0.2.9\0\0")));
        assert!(!is_remote(&host("\0\0")));
        assert!(!is_remote(&host(":0\0")));
        assert!(!is_remote(&[]));
    }

    type Entry<'a> = (&'a str, &'a [(&'a str, &'a [&'a str])]);

    /// `InterfaceName` is a string in macOS, and every other value here a list.
    fn store(entries: &[Entry]) -> Dictionary {
        let entries: Vec<_> = entries
            .iter()
            .map(|(key, values)| {
                let values: Vec<_> = values
                    .iter()
                    .map(|(name, list)| {
                        let list: Vec<_> = list.iter().map(|text| CFString::new(text)).collect();
                        let value = match *name {
                            "InterfaceName" => list[0].as_CFType(),
                            _ => CFArray::from_CFTypes(&list).as_CFType(),
                        };
                        (CFString::new(name), value)
                    })
                    .collect();
                let entry = Dictionary::from_CFType_pairs(&values);
                (CFString::new(key), entry.as_CFType())
            })
            .collect();
        Dictionary::from_CFType_pairs(&entries)
    }

    #[test]
    fn dns_servers_belong_to_the_interface_of_their_service() {
        const SERVERS: &str = "ServerAddresses";
        let values = store(&[
            (GLOBAL_DNS, &[(SERVERS, &["192.0.2.53", "2001:db8::53"])]),
            // From DHCP. The interface is known only from the address.
            (
                "State:/Network/Service/A/IPv4",
                &[("InterfaceName", &["en0"])],
            ),
            ("State:/Network/Service/A/DNS", &[(SERVERS, &["192.0.2.1"])]),
            // Typed in, which counts instead of what the network says.
            (
                "State:/Network/Service/B/IPv6",
                &[("InterfaceName", &["en7"])],
            ),
            ("State:/Network/Service/B/DNS", &[(SERVERS, &["192.0.2.2"])]),
            (
                "Setup:/Network/Service/B/DNS",
                &[(SERVERS, &["192.0.2.4", "192.0.2.3"])],
            ),
            // A VPN that names its interface in the DNS entry.
            (
                "State:/Network/Service/C/DNS",
                &[("InterfaceName", &["utun4"]), (SERVERS, &["192.0.2.5"])],
            ),
            // Saved, but not in use.
            ("Setup:/Network/Service/D/DNS", &[(SERVERS, &["192.0.2.6"])]),
            // In use, without any server. Settings with only a search domain type none.
            (
                "State:/Network/Service/E/IPv4",
                &[("InterfaceName", &["en8"])],
            ),
            (
                "Setup:/Network/Service/E/DNS",
                &[("SearchDomains", &["example"])],
            ),
        ]);
        let found = |interface: &str, servers: &[&str], manual| InterfaceDns {
            interface: interface.into(),
            servers: servers.iter().map(ToString::to_string).collect(),
            manual,
        };
        assert_eq!(
            find_dns_servers(&values),
            DnsServers {
                general: vec!["192.0.2.53".into(), "2001:db8::53".into()],
                interfaces: vec![
                    found("en0", &["192.0.2.1"], false),
                    found("en7", &["192.0.2.4", "192.0.2.3"], true),
                    found("utun4", &["192.0.2.5"], false),
                    found("en8", &[], false),
                ],
            }
        );
        let nothing = find_dns_servers(&store(&[]));
        assert_eq!((nothing.general, nothing.interfaces), (vec![], vec![]));
    }

    #[test]
    fn settings_that_a_change_would_lose_are_named() {
        let settings = |pairs: &[(&str, &str)]| {
            let pairs: Vec<_> = pairs
                .iter()
                .map(|(key, value)| (CFString::new(key), CFString::new(value).as_CFType()))
                .collect();
            ipv4_details(&Dictionary::from_CFType_pairs(&pairs))
        };
        let id = Some("rack 4".to_owned());
        assert_eq!(
            settings(&[("ConfigMethod", "DHCP"), ("DHCPClientID", "rack 4")]),
            (id, vec![])
        );
        assert_eq!(
            settings(&[("ConfigMethod", "Manual"), ("Router", "")]),
            (None, vec![])
        );
        assert_eq!(
            settings(&[
                ("ConfigMethod", "Manual"),
                ("DHCPClientID", "x"),
                ("AdditionalRoutes", "x"),
            ]),
            (None, vec!["AdditionalRoutes".into(), "DHCPClientID".into()])
        );
        assert_eq!(
            settings(&[("ConfigMethod", "DHCP"), ("Router", "192.0.2.1")]),
            (None, vec!["Router".into()])
        );
    }

    #[test]
    fn only_a_usable_route_out_of_the_same_interface_is_direct() {
        // SAFETY: the header is plain integers.
        let mut route: libc::rt_msghdr = unsafe { std::mem::zeroed() };
        route.rtm_index = 5;
        route.rtm_flags = libc::RTF_UP;
        assert!(direct(&route, 5));
        assert!(!direct(&route, 6));
        for flag in [libc::RTF_GATEWAY, libc::RTF_REJECT, libc::RTF_BLACKHOLE] {
            route.rtm_flags = libc::RTF_UP | flag;
            assert!(!direct(&route, 5), "{flag:#x}");
        }
        route.rtm_flags = 0;
        assert!(!direct(&route, 5));
    }

    /// Asks the real kernel. Reading a route sends nothing.
    #[test]
    fn the_kernel_reports_loopback_as_direct_only_on_its_own_interface() {
        let loopback = interface_index("lo0").unwrap();
        assert!(is_direct(Ipv4Addr::LOCALHOST, loopback).unwrap());
        assert!(!is_direct([192, 0, 2, 1].into(), loopback).unwrap());
    }
}
