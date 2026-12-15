//! Changes the IPv4 settings of one Ethernet service, or adds and removes a service for a
//! secondary address, through SystemConfiguration.
//!
//! This is the only code that writes OS network settings. It runs as the ordinary user:
//! macOS shows its own administrator dialog and checks the resulting authorization in its
//! own helper. No program is started, and no password reaches the app. See
//! `docs/adr/0001-adapter-writes.md` and `0002-secondary-address.md`.

use std::ffi::{CStr, c_char, c_void};
use std::ptr;
use std::thread;
use std::time::Duration;

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType};
use core_foundation::string::CFString;
use system_configuration_sys::network_configuration::{
    SCNetworkProtocolSetConfiguration, SCNetworkServiceAddProtocolType,
    SCNetworkServiceCopyProtocol, SCNetworkServiceCreate, SCNetworkServiceGetInterface,
    SCNetworkServiceGetServiceID, SCNetworkServiceRemove, SCNetworkServiceSetName,
    SCNetworkSetAddService, SCNetworkSetCopyCurrent, SCNetworkSetCopyServices,
    SCNetworkSetGetServiceOrder, SCNetworkSetSetServiceOrder,
};
use system_configuration_sys::preferences::{
    SCPreferencesApplyChanges, SCPreferencesCommitChanges, SCPreferencesCreateWithAuthorization,
    SCPreferencesLock, SCPreferencesUnlock,
};

use crate::change::{
    AdapterIdentity, AdapterSystem, Ipv4Settings, Observation, Refusal, WriteError, plan,
};
use crate::inventory::{self, InventoryError, Ipv4Assignment};
use crate::macos::{self, CLIENT_NAME, Dictionary, created, text};
use crate::secondary::{NewService, OwnedService, SecondarySystem, ownership};

/// This Mac.
#[derive(Default)]
pub struct MacSystem {
    authorization: Option<Authorization>,
}

impl AdapterSystem for MacSystem {
    fn now(&self) -> Duration {
        macos::continuous_time()
    }

    fn wait(&mut self, time: Duration) {
        thread::sleep(time);
    }

    fn observe(&mut self) -> Result<Observation, InventoryError> {
        let (inventory, services) = inventory::read_with_details()?;
        Ok(Observation {
            inventory,
            routes: macos::routes().map_err(|_| InventoryError::NetworkStateUnavailable)?,
            services,
            remote_session: macos::remote_session(),
            name_servers: macos::name_servers(),
        })
    }

    fn authorize(&mut self) -> Result<(), Refusal> {
        self.authorization = None;
        self.authorization = Some(Authorization::request()?);
        Ok(())
    }

    fn release(&mut self) {
        self.authorization = None;
    }

    fn write(
        &mut self,
        adapter: &AdapterIdentity,
        settings: &Ipv4Settings,
    ) -> Result<(), WriteError> {
        let authorization = self
            .authorization
            .as_ref()
            .ok_or(WriteError::Refused(Refusal::PermissionDenied))?;
        let preferences = Locked::open(authorization)?;
        // Nobody else can save other services now, and the dialog is behind us.
        let inventory =
            inventory::read().map_err(|_| WriteError::Refused(Refusal::AdapterChanged))?;
        plan::identified(&inventory, adapter)
            .ok_or(WriteError::Refused(Refusal::AdapterChanged))?;
        // SAFETY: `preferences` holds an `SCPreferencesRef`.
        unsafe { set_ipv4(&preferences.0, &adapter.service_id, settings)? };
        preferences.save()
    }
}

impl SecondarySystem for MacSystem {
    fn add_service(
        &mut self,
        adapter: &AdapterIdentity,
        service: &NewService,
        own: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), WriteError> {
        let authorization = self
            .authorization
            .as_ref()
            .ok_or(WriteError::Refused(Refusal::PermissionDenied))?;
        let preferences = Locked::open(authorization)?;
        let inventory =
            inventory::read().map_err(|_| WriteError::Refused(Refusal::AdapterChanged))?;
        plan::identified(&inventory, adapter)
            .ok_or(WriteError::Refused(Refusal::AdapterChanged))?;
        // SAFETY: `preferences` holds an `SCPreferencesRef`.
        let id = unsafe { create_service(&preferences.0, &adapter.service_id, service)? };
        if !own(&id) {
            return Err(WriteError::Failed { os_error: None });
        }
        preferences.save()
    }

    fn remove_service(&mut self, owned: &OwnedService) -> Result<(), WriteError> {
        let authorization = self
            .authorization
            .as_ref()
            .ok_or(WriteError::Refused(Refusal::PermissionDenied))?;
        let preferences = Locked::open(authorization)?;
        let (inventory, details) = inventory::read_with_details()
            .map_err(|_| WriteError::Refused(Refusal::AdapterChanged))?;
        if !ownership(&inventory, &details, owned).is_certain() {
            return Err(WriteError::Refused(Refusal::AdapterChanged));
        }
        // SAFETY: `preferences` holds an `SCPreferencesRef`.
        unsafe { delete_service(&preferences.0, owned)? };
        preferences.save()
    }
}

/// The settings as macOS stores them. Addresses are formatted from their numbers, so the
/// DHCP client ID, which came from macOS, is the only free text.
fn configuration(settings: &Ipv4Settings) -> Dictionary {
    let string = |text: &str| CFString::new(text).as_CFType();
    let list = |text: String| CFArray::from_CFTypes(&[CFString::new(&text)]).as_CFType();
    let mut entries = Vec::new();
    match settings {
        Ipv4Settings::Dhcp { client_id } => {
            entries.push(("ConfigMethod", string("DHCP")));
            if let Some(id) = client_id {
                entries.push(("DHCPClientID", string(id)));
            }
        }
        Ipv4Settings::Static { address, router } => {
            entries.push(("ConfigMethod", string("Manual")));
            entries.push(("Addresses", list(address.address().to_string())));
            entries.push(("SubnetMasks", list(address.mask().to_string())));
            if let Some(router) = router {
                entries.push(("Router", string(&router.to_string())));
            }
        }
    }
    let entries: Vec<_> = entries
        .into_iter()
        .map(|(key, value)| (CFString::from_static_string(key), value))
        .collect();
    Dictionary::from_CFType_pairs(&entries)
}

/// Replaces the IPv4 settings of one service of the current location in memory. Nothing
/// is saved. The service is picked from the ones macOS lists.
///
/// # Safety
/// `preferences` must hold an `SCPreferencesRef`.
unsafe fn set_ipv4(
    preferences: &CFType,
    service_id: &str,
    settings: &Ipv4Settings,
) -> Result<(), WriteError> {
    if !settings.is_valid() {
        return Err(WriteError::Failed { os_error: None });
    }
    let gone = WriteError::Refused(Refusal::AdapterChanged);
    let ipv4 = CFString::from_static_string("IPv4");
    // SAFETY: every argument is valid, and each "Copy" result is checked for null and
    // released once by its wrapper. The preferences outlive everything read from them.
    unsafe {
        let set = current_set(preferences).ok_or(gone)?;
        let service = service_in(&set, service_id).ok_or(gone)?;
        let protocol =
            SCNetworkServiceCopyProtocol(service.as_CFTypeRef(), ipv4.as_concrete_TypeRef());
        let protocol = created(protocol).ok_or(gone)?;
        let settings = configuration(settings);
        done(SCNetworkProtocolSetConfiguration(
            protocol.as_CFTypeRef(),
            settings.as_concrete_TypeRef(),
        ))
    }
}

/// # Safety
/// `preferences` must hold an `SCPreferencesRef`.
unsafe fn current_set(preferences: &CFType) -> Option<CFType> {
    // SAFETY: the caller vouches for the argument, and the result is checked for null.
    unsafe { created(SCNetworkSetCopyCurrent(preferences.as_CFTypeRef()).cast::<c_void>()) }
}

/// # Safety
/// `set` must hold an `SCNetworkSetRef`.
unsafe fn service_in(set: &CFType, service_id: &str) -> Option<CFType> {
    // SAFETY: the array is checked for null and released by its wrapper. The service that
    // is returned is retained on its own.
    unsafe {
        let services = SCNetworkSetCopyServices(set.as_CFTypeRef());
        if services.is_null() {
            return None;
        }
        CFArray::<CFType>::wrap_under_create_rule(services)
            .iter()
            .find(|service| {
                let id = text(SCNetworkServiceGetServiceID(service.as_CFTypeRef()));
                id.as_deref() == Some(service_id)
            })
            .map(|service| CFType::wrap_under_get_rule(service.as_CFTypeRef()))
    }
}

/// Adds a service with a static address and no router to the current location in memory,
/// on the interface of the service `beside`, and returns its ID. It has IPv4 alone and is
/// last in the service order, so the services before it keep the default route.
///
/// # Safety
/// `preferences` must hold an `SCPreferencesRef`.
unsafe fn create_service(
    preferences: &CFType,
    beside: &str,
    new: &NewService,
) -> Result<String, WriteError> {
    let settings = Ipv4Settings::Static {
        address: new.address,
        router: None,
    };
    if !settings.is_valid() {
        return Err(WriteError::Failed { os_error: None });
    }
    let gone = WriteError::Refused(Refusal::AdapterChanged);
    let ipv4 = CFString::from_static_string("IPv4");
    let name = CFString::new(&new.name);
    // SAFETY: every argument is valid, each "Copy" and "Create" result is checked for null
    // and released once by its wrapper, and "Get" results are retained by theirs.
    unsafe {
        let set = current_set(preferences).ok_or(gone)?;
        let existing = service_in(&set, beside).ok_or(gone)?;
        let interface = SCNetworkServiceGetInterface(existing.as_CFTypeRef());
        if interface.is_null() {
            return Err(gone);
        }
        let order = SCNetworkSetGetServiceOrder(set.as_CFTypeRef());
        let mut order: Vec<CFString> = if order.is_null() {
            Vec::new()
        } else {
            CFArray::<CFString>::wrap_under_get_rule(order)
                .iter()
                .map(|id| (*id).clone())
                .collect()
        };

        let service = SCNetworkServiceCreate(preferences.as_CFTypeRef(), interface);
        let service = created(service).ok_or_else(last_failure)?;
        let service = service.as_CFTypeRef();
        done(SCNetworkServiceSetName(service, name.as_concrete_TypeRef()))?;
        done(SCNetworkServiceAddProtocolType(
            service,
            ipv4.as_concrete_TypeRef(),
        ))?;
        let protocol = SCNetworkServiceCopyProtocol(service, ipv4.as_concrete_TypeRef());
        let protocol = created(protocol).ok_or_else(last_failure)?;
        done(SCNetworkProtocolSetConfiguration(
            protocol.as_CFTypeRef(),
            configuration(&settings).as_concrete_TypeRef(),
        ))?;
        done(SCNetworkSetAddService(set.as_CFTypeRef(), service))?;
        let id = text(SCNetworkServiceGetServiceID(service)).ok_or_else(last_failure)?;
        order.push(CFString::new(&id));
        done(SCNetworkSetSetServiceOrder(
            set.as_CFTypeRef(),
            CFArray::from_CFTypes(&order).as_concrete_TypeRef().cast(),
        ))?;
        Ok(id)
    }
}

/// Deletes the service in memory, if the settings to be changed have it exactly as TRACE
/// made it.
///
/// # Safety
/// `preferences` must hold an `SCPreferencesRef`.
unsafe fn delete_service(preferences: &CFType, owned: &OwnedService) -> Result<(), WriteError> {
    let gone = WriteError::Refused(Refusal::AdapterChanged);
    let address = owned.service.address;
    // SAFETY: the caller vouches for the preferences, and the service comes from them.
    unsafe {
        let saved = macos::services_in(preferences).map_err(|_| gone)?;
        saved
            .iter()
            .find(|saved| {
                let service = &saved.record.service;
                service.id == owned.service_id
                    && service.id != owned.adapter.service_id
                    && saved.record.port.bsd_name.as_ref() == Some(&owned.adapter.interface)
                    && service.static_router.is_none()
                    && saved.unsupported.is_empty()
                    && service.static_ipv4
                        == [Ipv4Assignment {
                            address: address.address(),
                            prefix: Some(address.prefix()),
                        }]
            })
            .ok_or(gone)?;
        let set = current_set(preferences).ok_or(gone)?;
        let service = service_in(&set, &owned.service_id).ok_or(gone)?;
        done(SCNetworkServiceRemove(service.as_CFTypeRef()))
    }
}

/// The saved network settings of this Mac, locked against other programs.
struct Locked(CFType);

impl Locked {
    fn open(authorization: &Authorization) -> Result<Self, WriteError> {
        let client = CFString::new(CLIENT_NAME);
        // SAFETY: the arguments are valid; the null name selects the network settings.
        // The result is checked for null and released once by its wrapper.
        unsafe {
            let preferences = SCPreferencesCreateWithAuthorization(
                ptr::null(),
                client.as_concrete_TypeRef(),
                ptr::null(),
                authorization.0,
            );
            let preferences =
                created(preferences).ok_or_else(|| refusal_or_failure(last_error()))?;
            // Does not wait for another program.
            if SCPreferencesLock(preferences.as_CFTypeRef(), 0) == 0 {
                return Err(refusal_or_failure(last_error()));
            }
            Ok(Self(preferences))
        }
    }

    fn save(self) -> Result<(), WriteError> {
        // SAFETY: the preferences are valid and locked.
        unsafe {
            if SCPreferencesCommitChanges(self.0.as_CFTypeRef()) == 0 {
                return Err(refusal_or_failure(last_error()));
            }
            // Saved from here on, so a failure is never a refusal.
            done(SCPreferencesApplyChanges(self.0.as_CFTypeRef()))
        }
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        // SAFETY: the preferences are valid and locked by `open`.
        unsafe { SCPreferencesUnlock(self.0.as_CFTypeRef()) };
    }
}

fn done(result: u8) -> Result<(), WriteError> {
    match result {
        0 => Err(last_failure()),
        _ => Ok(()),
    }
}

fn last_failure() -> WriteError {
    WriteError::Failed {
        os_error: Some(last_error()),
    }
}

fn last_error() -> i32 {
    // SAFETY: returns the last SystemConfiguration error of this thread.
    unsafe { SCError() }
}

/// For the steps before anything is saved.
fn refusal_or_failure(code: i32) -> WriteError {
    const ACCESS_ERROR: i32 = 1003;
    const PREFERENCES_BUSY: i32 = 3002;
    const STALE: i32 = 3005;
    match code {
        ACCESS_ERROR => WriteError::Refused(Refusal::PermissionDenied),
        PREFERENCES_BUSY | STALE => WriteError::Refused(Refusal::SettingsBusy),
        _ => WriteError::Failed {
            os_error: Some(code),
        },
    }
}

/// The right to change network settings, granted by an administrator. It ends with this
/// value.
struct Authorization(*const c_void);

// SAFETY: an authorization is a handle to a session of the security server and is not
// bound to a thread. Only one thread at a time can use it here.
unsafe impl Send for Authorization {}

impl Authorization {
    /// Waits for the administrator dialog.
    fn request() -> Result<Self, Refusal> {
        /// What macOS asks for when a program changes network settings. The policy can be
        /// read with `security authorizationdb read <name>`.
        const RIGHT: &CStr = c"system.services.systemconfiguration.network";
        const INTERACTION_ALLOWED: u32 = 1 << 0;
        const EXTEND_RIGHTS: u32 = 1 << 1;
        /// The helper of macOS checks the right again in its own process.
        const PRE_AUTHORIZE: u32 = 1 << 4;
        let mut right = AuthorizationItem {
            name: RIGHT.as_ptr(),
            value_length: 0,
            value: ptr::null_mut(),
            flags: 0,
        };
        let rights = AuthorizationItemSet {
            count: 1,
            items: &mut right,
        };
        let mut authorization = ptr::null();
        // SAFETY: the rights outlive the call, no environment is passed, and the result
        // is used only after success.
        let status = unsafe {
            AuthorizationCreate(
                &rights,
                ptr::null(),
                INTERACTION_ALLOWED | EXTEND_RIGHTS | PRE_AUTHORIZE,
                &mut authorization,
            )
        };
        match status {
            0 if !authorization.is_null() => Ok(Self(authorization)),
            // Cancelled, denied or impossible to ask.
            _ => Err(Refusal::PermissionDenied),
        }
    }
}

impl Drop for Authorization {
    fn drop(&mut self) {
        const DESTROY_RIGHTS: u32 = 1 << 3;
        // SAFETY: valid, and freed only here.
        unsafe { AuthorizationFree(self.0, DESTROY_RIGHTS) };
    }
}

#[repr(C)]
struct AuthorizationItem {
    name: *const c_char,
    value_length: usize,
    value: *mut c_void,
    flags: u32,
}

#[repr(C)]
struct AuthorizationItemSet {
    count: u32,
    items: *mut AuthorizationItem,
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn AuthorizationCreate(
        rights: *const AuthorizationItemSet,
        environment: *const AuthorizationItemSet,
        flags: u32,
        authorization: *mut *const c_void,
    ) -> i32;
    fn AuthorizationFree(authorization: *const c_void, flags: u32) -> i32;
}

#[link(name = "SystemConfiguration", kind = "framework")]
unsafe extern "C" {
    fn SCError() -> i32;
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::net::Ipv4Addr;
    use std::path::Path;

    use core_foundation::propertylist::CFPropertyListCreateDeepCopy;
    use system_configuration_sys::preferences::{
        SCPreferencesCopyKeyList, SCPreferencesCreate, SCPreferencesGetValue,
    };
    use trace_core::ipv4::Ipv4Cidr;

    use super::*;

    fn fixed(address: &str, router: Option<[u8; 4]>) -> Ipv4Settings {
        Ipv4Settings::Static {
            address: Ipv4Cidr::parse(address).unwrap(),
            router: router.map(Ipv4Addr::from),
        }
    }

    fn dhcp(client_id: Option<&str>) -> Ipv4Settings {
        let client_id = client_id.map(str::to_owned);
        Ipv4Settings::Dhcp { client_id }
    }

    /// Key, and the single string or the strings of the array.
    fn entries(settings: &Ipv4Settings) -> Vec<(String, Vec<String>)> {
        let dictionary = configuration(settings);
        let (keys, _) = dictionary.get_keys_and_values();
        let mut entries: Vec<_> = keys
            .into_iter()
            .map(|key| {
                // SAFETY: `configuration` uses only string keys.
                let key = unsafe { CFString::wrap_under_get_rule(key.cast()) };
                let value = dictionary.get(&key).clone();
                let values = match value.downcast::<CFString>() {
                    Some(text) => vec![text.to_string()],
                    None => macos::strings(&dictionary, &key.to_string()).unwrap(),
                };
                (key.to_string(), values)
            })
            .collect();
        entries.sort();
        entries
    }

    fn expected(entries: &[(&str, &str)]) -> Vec<(String, Vec<String>)> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), vec![(*value).to_owned()]))
            .collect()
    }

    #[test]
    fn each_request_has_exactly_one_dictionary() {
        assert_eq!(
            entries(&fixed("10.20.30.40/22", Some([10, 20, 28, 1]))),
            expected(&[
                ("Addresses", "10.20.30.40"),
                ("ConfigMethod", "Manual"),
                ("Router", "10.20.28.1"),
                ("SubnetMasks", "255.255.252.0"),
            ])
        );
        assert_eq!(
            entries(&fixed("2.0.0.10/24", None)),
            expected(&[
                ("Addresses", "2.0.0.10"),
                ("ConfigMethod", "Manual"),
                ("SubnetMasks", "255.255.255.0"),
            ])
        );
        assert_eq!(entries(&dhcp(None)), expected(&[("ConfigMethod", "DHCP")]));
        assert_eq!(
            entries(&dhcp(Some("rack 4"))),
            expected(&[("ConfigMethod", "DHCP"), ("DHCPClientID", "rack 4")])
        );
    }

    /// A preferences file of its own with invented services. No test opens the settings
    /// of this Mac for writing, and none saves anything.
    fn fixture() -> (CFType, Vec<u8>) {
        let path = fixture_path();
        let bytes = fs::read(&path).unwrap();
        let client = CFString::new(CLIENT_NAME);
        let path = CFString::new(path.to_str().unwrap());
        // SAFETY: the arguments are valid, and the result is released by its wrapper.
        let preferences = unsafe {
            created(SCPreferencesCreate(
                ptr::null(),
                client.as_concrete_TypeRef(),
                path.as_concrete_TypeRef(),
            ))
        };
        (preferences.unwrap(), bytes)
    }

    fn fixture_path() -> std::path::PathBuf {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/preferences.plist");
        path.canonicalize().unwrap()
    }

    /// ID, method, addresses, router, client ID and unknown keys of every service.
    fn saved(preferences: &CFType) -> Vec<(String, String)> {
        // SAFETY: `fixture` made an `SCPreferencesRef`.
        let services = unsafe { macos::services_in(preferences) }.unwrap();
        services
            .into_iter()
            .map(|saved| {
                let service = saved.record.service;
                let state = format!(
                    "{:?} {:?} {:?} {:?} {:?}",
                    service.ipv4_method,
                    service.static_ipv4,
                    service.static_router,
                    saved.dhcp_client_id,
                    saved.unsupported
                );
                (service.id, state)
            })
            .collect()
    }

    /// macOS itself takes the dictionary and reads it back.
    #[test]
    fn macos_accepts_the_settings_for_one_service_and_nothing_is_saved() {
        let (preferences, bytes) = fixture();
        let before = saved(&preferences);
        for (settings, state) in [
            (
                fixed("10.20.30.40/22", Some([10, 20, 28, 1])),
                "Static [Ipv4Assignment { address: 10.20.30.40, prefix: Some(22) }] \
                 Some(10.20.28.1) None []",
            ),
            (
                fixed("2.0.0.10/24", None),
                "Static [Ipv4Assignment { address: 2.0.0.10, prefix: Some(24) }] None None []",
            ),
            (dhcp(Some("rack 4")), "Dhcp [] None Some(\"rack 4\") []"),
            (dhcp(None), "Dhcp [] None None []"),
        ] {
            // SAFETY: `fixture` made an `SCPreferencesRef`.
            unsafe { set_ipv4(&preferences, "RENAMED", &settings) }.unwrap();
            for ((id, now), (_, then)) in saved(&preferences).iter().zip(&before) {
                let expected = if id == "RENAMED" { state } else { then };
                assert_eq!(now, expected, "{id}");
            }
        }
        assert_eq!(fs::read(fixture_path()).unwrap(), bytes);
    }

    #[test]
    fn only_a_listed_service_and_valid_settings_are_accepted() {
        let (preferences, _) = fixture();
        let before = saved(&preferences);
        let good = fixed("10.0.0.5/24", None);
        let gone = Err(WriteError::Refused(Refusal::AdapterChanged));
        let invalid = Err(WriteError::Failed { os_error: None });
        for (service, settings, expected) in [
            ("", good.clone(), gone),
            ("Robot LAN", good.clone(), gone),
            ("RENAMED/IPv4", good, gone),
            ("RENAMED", fixed("10.0.0.0/24", None), invalid),
            (
                "RENAMED",
                fixed("10.0.0.5/24", Some([10, 0, 1, 1])),
                invalid,
            ),
            ("RENAMED", dhcp(Some("")), invalid),
            ("RENAMED", dhcp(Some("a\nb")), invalid),
            ("RENAMED", dhcp(Some(&"a".repeat(255))), invalid),
        ] {
            // SAFETY: `fixture` made an `SCPreferencesRef`.
            let result = unsafe { set_ipv4(&preferences, service, &settings) };
            assert_eq!(result, expected, "{service} {settings:?}");
        }
        assert_eq!(saved(&preferences), before);
    }

    fn secondary(address: &str) -> NewService {
        let address = Ipv4Cidr::parse(address).unwrap();
        let name = format!("OLKIV TRACE {}", address.address());
        NewService { name, address }
    }

    fn owned(service_id: &str, interface: &str, service: NewService) -> OwnedService {
        OwnedService {
            adapter: AdapterIdentity {
                interface: interface.into(),
                fingerprint: "ethernet/02:00:00:00:00:01".into(),
                service_id: "RENAMED".into(),
            },
            service_id: service_id.into(),
            service,
        }
    }

    /// Every top-level entry of the settings, compared as macOS holds them.
    fn contents(preferences: &CFType) -> Vec<(String, CFType)> {
        // SAFETY: `fixture` made an `SCPreferencesRef`. The results are retained.
        unsafe {
            let keys = SCPreferencesCopyKeyList(preferences.as_CFTypeRef());
            let keys = CFArray::<CFString>::wrap_under_create_rule(keys);
            let mut entries: Vec<_> = keys
                .iter()
                .map(|key| {
                    let value = SCPreferencesGetValue(
                        preferences.as_CFTypeRef(),
                        key.as_concrete_TypeRef(),
                    );
                    // A copy, because macOS may change its own value in place.
                    let copy = CFPropertyListCreateDeepCopy(ptr::null(), value, 0);
                    (key.to_string(), CFType::wrap_under_create_rule(copy))
                })
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            entries
        }
    }

    fn order(preferences: &CFType) -> Vec<String> {
        // SAFETY: `fixture` made an `SCPreferencesRef`.
        unsafe {
            let set = current_set(preferences).unwrap();
            let order = SCNetworkSetGetServiceOrder(set.as_CFTypeRef());
            let order = CFArray::<CFString>::wrap_under_get_rule(order);
            order.iter().map(|id| id.to_string()).collect()
        }
    }

    /// macOS itself makes the service and takes it away again.
    #[test]
    fn a_secondary_service_is_last_has_no_router_and_leaves_no_trace() {
        let (preferences, bytes) = fixture();
        let (before, original, first) = (
            saved(&preferences),
            contents(&preferences),
            order(&preferences),
        );
        let new = secondary("2.0.0.53/24");
        // SAFETY: `fixture` made an `SCPreferencesRef`.
        let id = unsafe { create_service(&preferences, "RENAMED", &new) }.unwrap();

        // SAFETY: as above.
        let services = unsafe { macos::services_in(&preferences) }.unwrap();
        let added = services.iter().find(|s| s.record.service.id == id).unwrap();
        let beside = services.iter().find(|s| s.record.service.id == "RENAMED");
        assert_eq!(added.record.port, beside.unwrap().record.port);
        assert_eq!(
            added.record.service.name.as_deref(),
            Some("OLKIV TRACE 2.0.0.53")
        );
        assert!(added.record.service.enabled);
        let mut expected = before.clone();
        expected.push((
            id.clone(),
            "Static [Ipv4Assignment { address: 2.0.0.53, prefix: Some(24) }] None None []".into(),
        ));
        let mut now = saved(&preferences);
        now.sort();
        expected.sort();
        assert_eq!(now, expected, "every other service is as before");
        let mut expected = first.clone();
        expected.push(id.clone());
        assert_eq!(order(&preferences), expected);

        let interface = beside.unwrap().record.port.bsd_name.clone().unwrap();
        // SAFETY: as above.
        unsafe { delete_service(&preferences, &owned(&id, &interface, new)) }.unwrap();
        assert_eq!(contents(&preferences), original);
        assert_eq!(order(&preferences), first);
        assert_eq!(fs::read(fixture_path()).unwrap(), bytes);
    }

    #[test]
    fn only_the_exact_secondary_service_is_deleted() {
        let (preferences, _) = fixture();
        let new = secondary("2.0.0.53/24");
        // SAFETY: `fixture` made an `SCPreferencesRef`.
        let id = unsafe { create_service(&preferences, "RENAMED", &new) }.unwrap();
        // SAFETY: as above.
        let services = unsafe { macos::services_in(&preferences) }.unwrap();
        let mine = services.iter().find(|s| s.record.service.id == id).unwrap();
        let interface = mine.record.port.bsd_name.clone().unwrap();
        let before = saved(&preferences);
        for other in [
            owned("RENAMED", &interface, new.clone()),
            owned("GONE", &interface, new.clone()),
            owned(&id, "en1", new.clone()),
            owned(&id, &interface, secondary("2.0.0.53/16")),
            owned(&id, &interface, secondary("2.0.0.54/24")),
        ] {
            // SAFETY: as above.
            let result = unsafe { delete_service(&preferences, &other) };
            assert_eq!(
                result,
                Err(WriteError::Refused(Refusal::AdapterChanged)),
                "{other:?}"
            );
        }
        assert_eq!(saved(&preferences), before);

        // Somebody gave the service a router.
        let mine = owned(&id, &interface, new.clone());
        let changed = fixed("2.0.0.53/24", Some([2, 0, 0, 1]));
        // SAFETY: as above.
        unsafe { set_ipv4(&preferences, &id, &changed) }.unwrap();
        // SAFETY: as above.
        let result = unsafe { delete_service(&preferences, &mine) };
        assert_eq!(result, Err(WriteError::Refused(Refusal::AdapterChanged)));
        // SAFETY: as above.
        unsafe { set_ipv4(&preferences, &id, &fixed("2.0.0.53/24", None)) }.unwrap();

        // SAFETY: as above.
        let refused = unsafe { create_service(&preferences, "GONE", &new) };
        assert_eq!(refused, Err(WriteError::Refused(Refusal::AdapterChanged)));
        // SAFETY: as above.
        let refused = unsafe { create_service(&preferences, "RENAMED", &secondary("2.0.0.0/24")) };
        assert_eq!(refused, Err(WriteError::Failed { os_error: None }));
        assert_eq!(saved(&preferences), before);
    }

    #[test]
    fn nothing_is_written_without_a_permission() {
        let mut mac = MacSystem::default();
        let new = secondary("2.0.0.53/24");
        let mine = owned("ID", "en0", new.clone());
        let denied = Err(WriteError::Refused(Refusal::PermissionDenied));
        let mut own = |_: &str| panic!("no service may be prepared");
        assert_eq!(mac.add_service(&mine.adapter, &new, &mut own), denied);
        assert_eq!(mac.remove_service(&mine), denied);
    }

    #[test]
    fn only_errors_without_any_effect_are_refusals() {
        let refused = |reason| WriteError::Refused(reason);
        assert_eq!(refusal_or_failure(1003), refused(Refusal::PermissionDenied));
        assert_eq!(refusal_or_failure(3002), refused(Refusal::SettingsBusy));
        assert_eq!(refusal_or_failure(3005), refused(Refusal::SettingsBusy));
        assert_eq!(
            refusal_or_failure(1001),
            WriteError::Failed {
                os_error: Some(1001)
            }
        );
    }

    /// Reads this Mac, changes nothing and asks for no permission.
    #[test]
    fn this_mac_can_be_observed() {
        let mut mac = MacSystem::default();
        let before = mac.now();
        let now = mac.observe().unwrap();
        assert!(
            now.inventory
                .adapters
                .iter()
                .any(|a| a.bsd_name.as_deref() == Some("lo0"))
        );
        assert!(!now.routes.is_empty());
        let services = now.inventory.adapters.iter().flat_map(|a| &a.services);
        for service in services {
            assert!(now.services.iter().any(|d| d.service_id == service.id));
        }
        assert_ne!(now.remote_session, Some(false), "it cannot be ruled out");
        assert!(now.name_servers.is_some());
        assert!(mac.now() > before);
    }
}
