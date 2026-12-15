//! Reads network state from macOS. Nothing in this module can change a setting.

use std::ffi::{CStr, c_void};
use std::net::Ipv4Addr;
use std::path::Path;
use std::ptr;

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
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

use crate::inventory::{
    InventoryError, Ipv4Assignment, Ipv4Method, KernelInterface, LiveService, LiveState,
    NetworkService, Port, ServiceRecord, prefix_of,
};

type Dictionary = CFDictionary<CFString, CFType>;

const CLIENT_NAME: &str = "OLKIV TRACE";

/// Services of the current network location in service order. `file` replaces the
/// system settings with another preferences file.
pub(crate) fn services(file: Option<&Path>) -> Result<Vec<ServiceRecord>, InventoryError> {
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

    // SAFETY: the arguments are valid for each call, every "Create" or "Copy" result is
    // checked for null and released once by its wrapper, and the preferences outlive
    // the set and the services read from them.
    let (services, order) = unsafe {
        let preferences = SCPreferencesCreate(ptr::null(), client.as_concrete_TypeRef(), file);
        let preferences = created(preferences).ok_or(ERROR)?;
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
    services.sort_by_key(|record| {
        let id = &record.service.id;
        order
            .iter()
            .position(|entry| entry == id)
            .unwrap_or(usize::MAX)
    });
    Ok(services)
}

/// # Safety
/// `service` must be a valid `SCNetworkServiceRef`.
unsafe fn service_record(service: SCNetworkServiceRef) -> Option<ServiceRecord> {
    let ipv4_type = CFString::from_static_string("IPv4");
    // SAFETY: `service` is valid; results of "Get" functions are retained by the wrapper
    // and the copied protocol is released by its own.
    unsafe {
        let protocol = SCNetworkServiceCopyProtocol(service, ipv4_type.as_concrete_TypeRef());
        let (ipv4_method, static_ipv4, static_router) = match created(protocol) {
            None => (Ipv4Method::Unknown, Vec::new(), None),
            Some(protocol) => {
                let protocol = protocol.as_CFTypeRef();
                let settings = SCNetworkProtocolGetConfiguration(protocol);
                let settings =
                    (!settings.is_null()).then(|| Dictionary::wrap_under_get_rule(settings));
                ipv4_settings(
                    SCNetworkProtocolGetEnabled(protocol) != 0,
                    settings.as_ref(),
                )
            }
        };
        let interface = SCNetworkServiceGetInterface(service);
        Some(ServiceRecord {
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
        })
    }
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

pub(crate) fn live_state() -> Result<LiveState, InventoryError> {
    const ERROR: InventoryError = InventoryError::NetworkStateUnavailable;
    const PRIMARY: &str = "State:/Network/Global/IPv4";
    let client = CFString::new(CLIENT_NAME);
    let keys = CFArray::from_CFTypes(&[CFString::new(PRIMARY)]);
    let patterns = CFArray::from_CFTypes(&[
        CFString::new("State:/Network/Interface/[^/]+/Link"),
        CFString::new("State:/Network/Service/[^/]+/IPv4"),
    ]);
    // SAFETY: the arguments are valid for both calls, and both results are checked for
    // null and released by their wrappers. Every stored value is a property list.
    let values = unsafe {
        let store = SCDynamicStoreCreate(
            ptr::null(),
            client.as_concrete_TypeRef(),
            None,
            ptr::null_mut(),
        );
        let store = created(store.cast::<c_void>()).ok_or(ERROR)?;
        // One call, so that all values belong to the same moment.
        let values = SCDynamicStoreCopyMultiple(
            store.as_CFTypeRef().cast(),
            keys.as_concrete_TypeRef(),
            patterns.as_concrete_TypeRef(),
        );
        if values.is_null() {
            return Err(ERROR);
        }
        Dictionary::wrap_under_create_rule(values)
    };

    let mut state = LiveState::default();
    let (keys, _) = values.get_keys_and_values();
    for key in keys {
        // SAFETY: the keys of this store are strings owned by `values`.
        let key = unsafe { CFString::wrap_under_get_rule(key.cast()) };
        let Some(entry) = dictionary(&values, &key) else {
            continue;
        };
        let key = key.to_string();
        match key.split('/').collect::<Vec<_>>()[..] {
            _ if key == PRIMARY => state.primary_interface = string(&entry, "PrimaryInterface"),
            [_, _, "Interface", name, _] => {
                let active = entry.find(CFString::new("Active"));
                if let Some(active) = active.and_then(|value| value.downcast::<CFBoolean>()) {
                    state.links.push((name.to_owned(), active.into()));
                }
            }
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
    const ERROR: InventoryError = InventoryError::InterfaceListUnavailable;
    let mut query = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
    let mut sysctl = |buffer: *mut c_void, length: &mut usize| {
        // SAFETY: `buffer` is null or has room for `length` bytes; nothing is set.
        unsafe { libc::sysctl(query.as_mut_ptr(), 6, buffer, length, ptr::null_mut(), 0) }
    };
    let mut length = 0;
    if sysctl(ptr::null_mut(), &mut length) != 0 {
        return Err(ERROR);
    }
    // Room for interfaces that appear between the two calls.
    length += 4096;
    let mut buffer = vec![0u8; length];
    if sysctl(buffer.as_mut_ptr().cast(), &mut length) != 0 {
        return Err(ERROR);
    }

    let mut rates = Vec::new();
    let mut rest = &buffer[..length];
    while let [low, high, _, kind, ..] = *rest {
        let size = usize::from(u16::from_ne_bytes([low, high]));
        let Some(message) = rest.get(..size).filter(|_| size > 0) else {
            break;
        };
        if i32::from(kind) == libc::RTM_IFINFO2 && size >= size_of::<libc::if_msghdr2>() {
            // SAFETY: the message is long enough, and the header is plain integers.
            let header =
                unsafe { ptr::read_unaligned(message.as_ptr().cast::<libc::if_msghdr2>()) };
            rates.push((header.ifm_index, header.ifm_data.ifi_baudrate));
        }
        rest = &rest[size..];
    }
    Ok(rates)
}

/// Takes ownership of the result of a "Create" or "Copy" function.
///
/// # Safety
/// `object` must be null or a Core Foundation object that the caller owns.
unsafe fn created(object: *const c_void) -> Option<CFType> {
    // SAFETY: not null, and owned by the caller.
    (!object.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(object) })
}

/// # Safety
/// `string` must be null or a valid `CFStringRef`.
unsafe fn text(string: CFStringRef) -> Option<String> {
    // SAFETY: not null, and retained by the wrapper while it is read.
    (!string.is_null()).then(|| unsafe { CFString::wrap_under_get_rule(string) }.to_string())
}

fn string(dictionary: &Dictionary, key: &str) -> Option<String> {
    let value = dictionary.find(CFString::new(key))?;
    Some(value.downcast::<CFString>()?.to_string())
}

/// `None` if the value is absent, not an array, or has an element that is not a string.
fn strings(dictionary: &Dictionary, key: &str) -> Option<Vec<String>> {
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
}
