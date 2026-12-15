//! Adding and removing a secondary address on a simulated Mac with its own clock. No
//! setting of this host is read or changed.

use std::cell::{RefCell, RefMut};
use std::fs;
use std::net::Ipv4Addr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use trace_core::ipv4::{CidrError, Ipv4Cidr};
use trace_core::storage::StorageError;
use trace_net::change::*;
use trace_net::inventory::*;
use trace_net::secondary::{
    NewService, OwnedService, Ownership, SecondaryError, SecondaryManager, SecondaryOutcome,
    SecondaryPlan, SecondaryReport, SecondaryRequest, SecondarySystem, StepKind,
};

const MAC: &str = "ethernet/02:00:00:00:00:01";
const OTHER_MAC: &str = "ethernet/02:00:00:00:00:02";
const NEW_ID: &str = "TRACE-SERVICE";

type Event = fn(&mut World);

/// How the simulated OS treats one write.
#[derive(Clone, Copy)]
enum Write {
    Works,
    /// Works, and then this happens as well.
    Then(Event),
    Refuse(Refusal),
    /// The same, but only when the prepared service is to be saved.
    RefuseToSave(Refusal),
    /// Fails before anything is saved.
    Fail,
    /// Saves, then fails to apply. The adapter keeps the addresses it had.
    FailAfterSaving,
    /// Reports success and does nothing.
    Ignore,
    /// The app dies right after the settings were saved.
    Crash,
}

struct World {
    now: Duration,
    /// en90 first, then the others.
    adapters: Vec<Adapter>,
    details: Vec<ServiceDetails>,
    routes: Vec<Route>,
    name_servers: Option<Vec<String>>,
    remote_session: Option<bool>,
    unreadable: bool,
    add: Write,
    remove: Write,
    /// What was written, and when the relay was stopped, in order.
    log: Vec<String>,
    authorization: Result<(), Refusal>,
    authorized: bool,
    during_authorization: Option<Event>,
    /// Record file as it was when the new service was saved.
    record_at_write: Option<Value>,
    dir: PathBuf,
}

impl World {
    fn en90(&mut self) -> &mut Adapter {
        &mut self.adapters[0]
    }

    fn save_service(&mut self, service: &NewService) {
        let address = service.address;
        self.en90().services.push(NetworkService {
            id: NEW_ID.into(),
            name: Some(service.name.clone()),
            enabled: true,
            ipv4_method: Ipv4Method::Static,
            static_ipv4: vec![assigned(address.address(), address.prefix())],
            static_router: None,
        });
        self.details.push(details(NEW_ID, false));
    }

    fn delete_service(&mut self) {
        self.en90().services.retain(|service| service.id != NEW_ID);
        self.details.retain(|details| details.service_id != NEW_ID);
    }

    fn unplug(&mut self) {
        self.en90().present = false;
        self.en90().ipv4.clear();
    }
}

#[derive(Clone)]
struct Mac(Rc<RefCell<World>>);

impl AdapterSystem for Mac {
    fn now(&self) -> Duration {
        self.0.borrow().now
    }

    fn wait(&mut self, time: Duration) {
        self.world().now += time;
    }

    fn observe(&mut self) -> Result<Observation, InventoryError> {
        let world = self.world();
        if world.unreadable {
            return Err(InventoryError::NetworkStateUnavailable);
        }
        Ok(Observation {
            inventory: NicInventory {
                adapters: world.adapters.clone(),
            },
            routes: world.routes.clone(),
            services: world.details.clone(),
            remote_session: world.remote_session,
            name_servers: world.name_servers.clone(),
        })
    }

    fn authorize(&mut self) -> Result<(), Refusal> {
        let mut world = self.world();
        if let Some(event) = world.during_authorization.take() {
            event(&mut world);
        }
        world.authorized = world.authorization.is_ok();
        world.authorization
    }

    fn release(&mut self) {
        self.world().authorized = false;
    }

    fn write(&mut self, _: &AdapterIdentity, _: &Ipv4Settings) -> Result<(), WriteError> {
        panic!("the settings of the adapter's own service are never written");
    }
}

impl SecondarySystem for Mac {
    fn add_service(
        &mut self,
        adapter: &AdapterIdentity,
        service: &NewService,
        own: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), WriteError> {
        let mut world = self.world();
        assert!(world.authorized, "a write without permission");
        assert_eq!(
            (adapter.interface.as_str(), adapter.fingerprint.as_str()),
            ("en90", MAC)
        );
        assert_eq!(adapter.service_id, "SERVICE");
        if let Write::Refuse(reason) = world.add {
            return Err(WriteError::Refused(reason));
        }
        if !own(NEW_ID) {
            return Err(WriteError::Failed { os_error: None });
        }
        let record = fs::read(world.dir.join("secondary-address.json")).unwrap();
        world.record_at_write = Some(serde_json::from_slice(&record).unwrap());
        world.log.push(format!("add {}", service.address));
        let address = assigned(service.address.address(), service.address.prefix());
        match world.add {
            Write::Works | Write::Then(_) => {
                world.save_service(service);
                world.en90().ipv4.push(address);
                if let Write::Then(event) = world.add {
                    event(&mut world);
                }
            }
            Write::FailAfterSaving => {
                world.save_service(service);
                return Err(WriteError::Failed { os_error: Some(5) });
            }
            Write::Fail => return Err(WriteError::Failed { os_error: Some(5) }),
            Write::RefuseToSave(reason) => return Err(WriteError::Refused(reason)),
            Write::Ignore => {}
            Write::Crash => {
                world.save_service(service);
                world.en90().ipv4.push(address);
                drop(world);
                panic!("simulated crash");
            }
            Write::Refuse(_) => unreachable!(),
        }
        Ok(())
    }

    fn remove_service(&mut self, owned: &OwnedService) -> Result<(), WriteError> {
        let mut world = self.world();
        assert!(world.authorized, "a write without permission");
        assert_eq!(owned.service_id, NEW_ID);
        world.log.push(format!("remove {}", owned.service.address));
        let address = owned.service.address.address();
        match world.remove {
            Write::Works | Write::Then(_) => {
                world.delete_service();
                world.en90().ipv4.retain(|own| own.address != address);
                if let Write::Then(event) = world.remove {
                    event(&mut world);
                }
            }
            Write::FailAfterSaving => {
                world.delete_service();
                return Err(WriteError::Failed { os_error: Some(5) });
            }
            Write::Fail => return Err(WriteError::Failed { os_error: Some(5) }),
            Write::Refuse(reason) | Write::RefuseToSave(reason) => {
                return Err(WriteError::Refused(reason));
            }
            Write::Ignore => {}
            Write::Crash => {
                world.delete_service();
                drop(world);
                panic!("simulated crash");
            }
        }
        Ok(())
    }
}

impl Mac {
    /// en90 with 192.168.1.77/24, static or from DHCP, and Wi-Fi with the default route.
    fn new(method: Ipv4Method) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("trace-secondary-{}-{number}", std::process::id());
        let dhcp = method == Ipv4Method::Dhcp;
        let own = vec![assigned([192, 168, 1, 77].into(), 24)];
        let mut en90 = adapter("en90", AdapterKind::Ethernet, MAC, "SERVICE");
        en90.ipv4 = own.clone();
        en90.gateway = Some([192, 168, 1, 1].into());
        en90.services[0].ipv4_method = method;
        if !dhcp {
            en90.services[0].static_ipv4 = own;
            en90.services[0].static_router = Some([192, 168, 1, 1].into());
        }
        let mut wifi = adapter("en91", AdapterKind::Wifi, "wifi/02:00:00:00:00:91", "WIFI");
        wifi.ipv4 = vec![assigned([172, 16, 0, 5].into(), 24)];
        wifi.default_route = true;
        Self(Rc::new(RefCell::new(World {
            now: Duration::from_secs(1000),
            adapters: vec![en90, wifi],
            details: vec![details("SERVICE", dhcp), details("WIFI", true)],
            routes: vec![
                route([0, 0, 0, 0], 0, "en91"),
                route([192, 168, 1, 0], 24, "en90"),
            ],
            name_servers: Some(vec!["172.16.0.1".into()]),
            remote_session: None,
            unreadable: false,
            add: Write::Works,
            remove: Write::Works,
            log: Vec::new(),
            authorization: Ok(()),
            authorized: false,
            during_authorization: None,
            record_at_write: None,
            dir: std::env::temp_dir().join(name),
        })))
    }

    fn world(&self) -> RefMut<'_, World> {
        self.0.borrow_mut()
    }

    /// A start of the app.
    fn open(&self) -> SecondaryManager<Mac> {
        let dir = self.world().dir.clone();
        SecondaryManager::open(self.clone(), &dir).unwrap()
    }

    fn log(&self) -> Vec<String> {
        self.world().log.clone()
    }

    /// Everything but the secondary address.
    fn own_state(
        &self,
    ) -> (
        Vec<Ipv4Assignment>,
        Option<Ipv4Addr>,
        NetworkService,
        ServiceDetails,
    ) {
        let world = self.world();
        let en90 = &world.adapters[0];
        (
            en90.ipv4.clone(),
            en90.gateway,
            en90.services[0].clone(),
            world.details[0].clone(),
        )
    }

    fn record_state(&self) -> Value {
        let path = self.world().dir.join("secondary-address.json");
        let record: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        record["secondary"]["state"].clone()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn assigned(address: Ipv4Addr, prefix: u8) -> Ipv4Assignment {
    Ipv4Assignment {
        address,
        prefix: Some(prefix),
    }
}

fn route(destination: [u8; 4], prefix: u8, interface: &str) -> Route {
    Route {
        destination: destination.into(),
        prefix,
        interface: interface.into(),
    }
}

fn details(service: &str, lease: bool) -> ServiceDetails {
    ServiceDetails {
        service_id: service.into(),
        dhcp_client_id: None,
        dhcp_lease: Some(lease),
        unsupported: Vec::new(),
    }
}

fn adapter(name: &str, kind: AdapterKind, fingerprint: &str, service: &str) -> Adapter {
    Adapter {
        bsd_name: Some(name.into()),
        present: true,
        hardware_name: None,
        kind,
        mac: None,
        hardware_mac: None,
        link: LinkState::Up,
        speed_bps: None,
        ipv4: Vec::new(),
        gateway: None,
        default_route: false,
        fingerprint: Some(fingerprint.into()),
        services: vec![NetworkService {
            id: service.into(),
            name: Some(format!("{service} name")),
            enabled: true,
            ipv4_method: Ipv4Method::Dhcp,
            static_ipv4: Vec::new(),
            static_router: None,
        }],
    }
}

fn request(address: &str, target: Option<&str>) -> SecondaryRequest {
    SecondaryRequest {
        interface: "en90".into(),
        address: address.into(),
        target: target.map(str::to_owned),
    }
}

fn plan(manager: &mut SecondaryManager<Mac>) -> Result<SecondaryPlan, SecondaryError> {
    manager.plan_add(&request("2.0.0.53/24", Some("2.0.0.5")))
}

fn add(manager: &mut SecondaryManager<Mac>) -> Result<SecondaryReport, SecondaryError> {
    let token = plan(manager).unwrap().token;
    manager.apply(&token, true, |_| panic!("an addition stops no relay"))
}

fn remove(manager: &mut SecondaryManager<Mac>) -> Result<SecondaryReport, SecondaryError> {
    let token = manager.plan_remove().unwrap().token;
    manager.apply(&token, false, |_| true)
}

fn refused(reason: Refusal) -> SecondaryError {
    ChangeError::Refused { reason }.into()
}

const VERIFIED: SecondaryOutcome = SecondaryOutcome::Removal {
    result: Restoration::Verified,
};
const IO_ERROR: Failure = Failure::WriteFailed { os_error: Some(5) };

#[test]
fn a_plan_shows_the_difference_and_writes_nothing() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    let plan = plan(&mut manager).unwrap();
    let mut value = serde_json::to_value(&plan).unwrap();
    value.as_object_mut().unwrap().remove("token");
    assert_eq!(
        value,
        json!({
            "expiresInSeconds": 60,
            "kind": "ADD",
            "adapter": { "interface": "en90", "fingerprint": MAC, "serviceId": "SERVICE" },
            "serviceName": "SERVICE name",
            "before": {
                "settings": {
                    "method": "STATIC", "address": "192.168.1.77/24", "router": "192.168.1.1"
                },
                "addresses": [{ "address": "192.168.1.77", "prefix": 24 }],
                "gateway": "192.168.1.1",
                "defaultRoute": false,
                "dhcpLease": false
            },
            "service": { "name": "OLKIV TRACE 2.0.0.53", "address": "2.0.0.53/24" },
            "route": "2.0.0.0/24",
            "defaultInterface": "en91",
            "nameServers": ["172.16.0.1"],
            "warnings": [{ "code": "PUBLIC_ADDRESS" }, { "code": "REMOTE_SESSION_UNKNOWN" }]
        })
    );
    assert!(mac.log().is_empty());
    assert!(!mac.world().dir.join("secondary-address.json").exists());
}

#[test]
fn the_original_address_and_dhcp_stay_through_addition_and_removal() {
    for method in [Ipv4Method::Static, Ipv4Method::Dhcp] {
        let mac = Mac::new(method);
        let before = mac.own_state();
        let mut manager = mac.open();
        let report = add(&mut manager).unwrap();
        assert_eq!(report.outcome, SecondaryOutcome::Added);
        assert_eq!(report.observed.unwrap().addresses.len(), 2);
        let (mut addresses, gateway, service, details) = mac.own_state();
        assert_eq!(addresses.pop(), Some(assigned([2, 0, 0, 53].into(), 24)));
        assert_eq!((addresses, gateway, service, details), before);
        assert_eq!(mac.record_state(), "ADDED");
        assert_eq!(manager.state().ownership, Some(Ownership::InUse));
        assert_eq!(plan(&mut manager), Err(SecondaryError::AlreadyAdded));

        let offered = manager.plan_remove().unwrap();
        assert_eq!(offered.step.kind, StepKind::Remove);
        assert_eq!(remove(&mut manager).unwrap().outcome, VERIFIED);
        assert_eq!(mac.own_state(), before);
        assert_eq!(mac.record_state(), "REMOVED");
        assert_eq!(manager.state().record, None);
        assert_eq!(mac.log(), ["add 2.0.0.53/24", "remove 2.0.0.53/24"]);
        assert!(!mac.world().authorized);
        assert!(plan(&mut manager).is_ok(), "another one can follow");
    }
}

#[test]
fn the_service_is_on_record_before_it_is_saved() {
    let mac = Mac::new(Ipv4Method::Dhcp);
    add(&mut mac.open()).unwrap();
    let record = mac.world().record_at_write.take().unwrap();
    let record = &record["secondary"];
    assert_eq!(record["state"], "PENDING");
    assert_eq!(record["owned"]["serviceId"], NEW_ID);
    assert_eq!(record["owned"]["adapter"]["fingerprint"], MAC);
    assert_eq!(record["before"]["addresses"][0]["address"], "192.168.1.77");
    assert_eq!(record["before"]["settings"]["method"], "DHCP");
}

#[test]
fn without_a_stored_record_nothing_is_written() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    // A directory in the place of the temporary file.
    let blocked = mac.world().dir.join("secondary-address.json.tmp");
    fs::create_dir(&blocked).unwrap();
    assert!(matches!(
        add(&mut manager),
        Err(SecondaryError::Change(ChangeError::SnapshotFailed { .. }))
    ));
    assert!(mac.log().is_empty());
    assert_eq!(manager.state().record, None);
}

#[test]
fn invalid_addresses_and_targets_are_refused_and_no_prefix_is_guessed() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    let invalid = |reason| -> SecondaryError { ChangeError::InvalidAddress { reason }.into() };
    for (address, target, expected) in [
        ("2.0.0.53", None, invalid(CidrError::InvalidPrefix)),
        ("2.0.0.53/", None, invalid(CidrError::InvalidPrefix)),
        ("2.0.0.53/33", None, invalid(CidrError::InvalidPrefix)),
        ("2.0.0.300/24", None, invalid(CidrError::InvalidAddress)),
        ("2.0.0.53/24; id", None, invalid(CidrError::InvalidPrefix)),
        ("2.0.0.0/24", None, invalid(CidrError::UnusableHost)),
        ("2.0.0.255/24", None, invalid(CidrError::UnusableHost)),
        ("127.0.0.2/8", None, invalid(CidrError::UnusableHost)),
        ("169.254.1.1/16", None, invalid(CidrError::UnusableHost)),
        ("2.0.0.53/24", Some("x"), SecondaryError::InvalidTarget),
        (
            "2.0.0.53/24",
            Some("2.0.1.5"),
            SecondaryError::TargetOutside,
        ),
        (
            "2.0.0.53/24",
            Some("2.0.0.53"),
            SecondaryError::TargetOutside,
        ),
        (
            "2.0.0.53/24",
            Some("2.0.0.255"),
            SecondaryError::TargetOutside,
        ),
        (
            "2.0.0.53/28",
            Some("2.0.0.5"),
            SecondaryError::TargetOutside,
        ),
    ] {
        let result = manager.plan_add(&request(address, target));
        assert_eq!(result, Err(expected), "{address} {target:?}");
    }
    let plan = manager.plan_add(&request("2.0.0.53/16", None)).unwrap();
    assert_eq!(plan.step.route, Ipv4Cidr::parse("2.0.0.0/16").unwrap());
}

#[test]
fn duplicate_and_overlapping_addresses_are_refused() {
    let in_use = |interface: &str| SecondaryError::AddressInUse {
        interface: interface.into(),
    };
    let overlap = |interface: &str| -> SecondaryError {
        ChangeError::SubnetOverlap {
            interface: interface.into(),
        }
        .into()
    };
    let cases: [(&str, Event, SecondaryError); 7] = [
        ("192.168.1.77/24", |_| {}, in_use("en90")),
        ("172.16.0.5/24", |_| {}, in_use("en91")),
        ("192.168.1.78/24", |_| {}, overlap("en90")),
        ("192.168.200.1/16", |_| {}, overlap("en90")),
        (
            "172.16.0.130/25",
            |world| world.adapters[1].ipv4[0].prefix = Some(16),
            overlap("en91"),
        ),
        (
            "2.0.0.53/24",
            |world| world.routes.push(route([2, 0, 0, 0], 8, "utun4")),
            overlap("utun4"),
        ),
        // Through the router of the adapter itself.
        (
            "2.0.0.53/24",
            |world| world.routes.push(route([2, 0, 0, 0], 16, "en90")),
            overlap("en90"),
        ),
    ];
    for (address, prepare, expected) in cases {
        let mac = Mac::new(Ipv4Method::Static);
        prepare(&mut mac.world());
        let result = mac.open().plan_add(&request(address, None));
        assert_eq!(result, Err(expected), "{address}");
    }

    let mac = Mac::new(Ipv4Method::Static);
    mac.world().routes.extend([
        route([0, 0, 0, 0], 1, "utun4"),
        route([128, 0, 0, 0], 1, "utun4"),
        route([224, 0, 0, 0], 4, "en90"),
    ]);
    let mut spare = adapter("en92", AdapterKind::Ethernet, OTHER_MAC, "SPARE");
    spare.present = false;
    spare.services[0].static_ipv4 = vec![assigned([2, 0, 0, 60].into(), 24)];
    mac.world().adapters.push(spare);
    // A default route split in halves, as VPNs do, covers this one too.
    let upper = mac.open().plan_add(&request("172.20.0.5/24", None));
    assert!(upper.is_ok(), "{upper:?}");
    let warnings = plan(&mut mac.open()).unwrap().step.warnings;
    assert!(warnings.contains(&Warning::SavedSubnetOverlap {
        service: "SPARE name".into()
    }));
}

#[test]
fn only_one_unambiguous_physical_ethernet_adapter_gets_an_address() {
    let error = |error: ChangeError| SecondaryError::Change(error);
    let cases: [(Event, ChangeError); 11] = [
        (
            |w| w.en90().kind = AdapterKind::Wifi,
            ChangeError::NotEthernet {
                kind: AdapterKind::Wifi,
            },
        ),
        (
            |w| w.en90().kind = AdapterKind::Vpn,
            ChangeError::NotEthernet {
                kind: AdapterKind::Vpn,
            },
        ),
        (
            |w| w.en90().kind = AdapterKind::Virtual,
            ChangeError::NotEthernet {
                kind: AdapterKind::Virtual,
            },
        ),
        (|w| w.unplug(), ChangeError::AdapterNotFound),
        (
            |w| w.en90().link = LinkState::Down,
            ChangeError::LinkNotUp {
                link: LinkState::Down,
            },
        ),
        (
            |w| w.en90().link = LinkState::Unknown,
            ChangeError::LinkNotUp {
                link: LinkState::Unknown,
            },
        ),
        (|w| w.en90().fingerprint = None, ChangeError::NoIdentity),
        (
            |w| w.remote_session = Some(true),
            ChangeError::RemoteSession,
        ),
        (
            |w| {
                let second = w.en90().services[0].clone();
                w.en90().services.push(second);
            },
            ChangeError::AmbiguousService { enabled: 2 },
        ),
        (
            |w| w.en90().ipv4 = vec![assigned([10, 0, 0, 1].into(), 24)],
            ChangeError::SettingsNotInUse,
        ),
        (
            |w| w.en90().services[0].ipv4_method = Ipv4Method::Other,
            ChangeError::UnsupportedSettings,
        ),
    ];
    for (prepare, expected) in cases {
        let mac = Mac::new(Ipv4Method::Static);
        prepare(&mut mac.world());
        assert_eq!(plan(&mut mac.open()), Err(error(expected)));
        assert!(mac.log().is_empty());
    }
}

#[test]
fn an_address_is_added_only_where_a_change_was_confirmed_before() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    let token = plan(&mut manager).unwrap().token;
    let result = manager.apply(&token, false, |_| true);
    assert_eq!(result, Err(SecondaryError::WriteLocked));
    assert!(mac.log().is_empty());
}

#[test]
fn a_plan_works_once_and_only_for_60_seconds() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    let required = Err(ChangeError::PlanRequired.into());
    assert_eq!(manager.apply("", true, |_| true), required);

    let first = plan(&mut manager).unwrap().token;
    let second = plan(&mut manager).unwrap().token;
    assert_eq!(manager.apply(&first, true, |_| true), required);
    mac.world().now += PLAN_LIFETIME;
    let expired = Err(ChangeError::PlanExpired.into());
    assert_eq!(manager.apply(&second, true, |_| true), expired);
    assert!(mac.log().is_empty());

    let token = plan(&mut manager).unwrap().token;
    mac.world().now += PLAN_LIFETIME - Duration::from_millis(1);
    manager.apply(&token, true, |_| true).unwrap();
    assert_eq!(manager.apply(&token, true, |_| true), required);
    assert_eq!(mac.log().len(), 1);
}

#[test]
fn a_denied_permission_changes_nothing() {
    let mac = Mac::new(Ipv4Method::Static);
    let before = mac.own_state();
    let mut manager = mac.open();
    mac.world().authorization = Err(Refusal::PermissionDenied);
    assert_eq!(add(&mut manager), Err(refused(Refusal::PermissionDenied)));
    mac.world().authorization = Ok(());
    mac.world().add = Write::Refuse(Refusal::SettingsBusy);
    assert_eq!(add(&mut manager), Err(refused(Refusal::SettingsBusy)));
    assert_eq!(manager.state().record, None);
    mac.world().add = Write::RefuseToSave(Refusal::PermissionDenied);
    assert_eq!(add(&mut manager), Err(refused(Refusal::PermissionDenied)));
    assert_eq!(mac.record_state(), "NOT_ADDED");
    assert_eq!(mac.own_state(), before);
    assert_eq!(manager.state().record, None);

    mac.world().add = Write::Works;
    add(&mut manager).unwrap();
    mac.world().authorization = Err(Refusal::PermissionDenied);
    let token = manager.plan_remove().unwrap().token;
    let result = manager.apply(&token, true, |_| panic!("the relay goes on"));
    assert_eq!(result, Err(refused(Refusal::PermissionDenied)));
    mac.world().authorization = Ok(());
    mac.world().remove = Write::Refuse(Refusal::SettingsBusy);
    assert_eq!(remove(&mut manager), Err(refused(Refusal::SettingsBusy)));
    assert_eq!(manager.state().ownership, Some(Ownership::InUse));
    assert!(!mac.world().authorized);
}

#[test]
fn whatever_changed_since_the_plan_stops_it() {
    let stale = || ChangeError::StalePlan;
    let cases: [(Event, ChangeError); 8] = [
        (
            |w| w.en90().ipv4.push(assigned([10, 0, 0, 1].into(), 24)),
            stale(),
        ),
        (|w| w.en90().gateway = None, stale()),
        (|w| w.name_servers = Some(Vec::new()), stale()),
        (|w| w.adapters[1].default_route = false, stale()),
        (|w| w.en90().services[0].static_router = None, stale()),
        (
            |w| w.en90().fingerprint = Some(OTHER_MAC.into()),
            ChangeError::AdapterChanged,
        ),
        (|w| w.unplug(), ChangeError::AdapterNotFound),
        (
            |w| w.adapters[1].ipv4.push(assigned([2, 0, 0, 1].into(), 24)),
            ChangeError::SubnetOverlap {
                interface: "en91".into(),
            },
        ),
    ];
    for (event, expected) in cases {
        let mac = Mac::new(Ipv4Method::Static);
        let mut manager = mac.open();
        mac.world().during_authorization = Some(event);
        assert_eq!(add(&mut manager), Err(expected.into()));
        assert!(mac.log().is_empty());
        assert!(!mac.world().authorized);
    }
}

#[test]
fn an_addition_that_cannot_be_confirmed_is_taken_back() {
    let taken_back = |cause| SecondaryOutcome::AddFailed {
        cause,
        removal: Restoration::Verified,
    };
    let affected = || taken_back(Failure::OriginalAffected);
    let cases: [(Write, Write, SecondaryOutcome); 8] = [
        (
            Write::Fail,
            Write::Works,
            SecondaryOutcome::NotAdded { cause: IO_ERROR },
        ),
        (Write::Ignore, Write::Works, taken_back(Failure::NotSaved)),
        (Write::FailAfterSaving, Write::Works, taken_back(IO_ERROR)),
        (
            Write::Then(|w| w.en90().ipv4.truncate(1)),
            Write::Works,
            taken_back(Failure::NotInUse),
        ),
        // Each touches something that was there before, and the removal puts it back.
        (
            Write::Then(|w| w.en90().ipv4 = vec![assigned([2, 0, 0, 53].into(), 24)]),
            Write::Then(|w| w.en90().ipv4.push(assigned([192, 168, 1, 77].into(), 24))),
            affected(),
        ),
        (
            Write::Then(|w| w.en90().gateway = None),
            Write::Then(|w| w.en90().gateway = Some([192, 168, 1, 1].into())),
            affected(),
        ),
        (
            Write::Then(|w| {
                w.adapters[1].default_route = false;
                w.en90().default_route = true;
            }),
            Write::Then(|w| {
                w.adapters[1].default_route = true;
                w.en90().default_route = false;
            }),
            affected(),
        ),
        (
            Write::Then(|w| w.name_servers = Some(Vec::new())),
            Write::Then(|w| w.name_servers = Some(vec!["172.16.0.1".into()])),
            affected(),
        ),
    ];
    for (index, (add_write, remove_write, expected)) in cases.into_iter().enumerate() {
        let mac = Mac::new(Ipv4Method::Static);
        let before = mac.own_state();
        mac.world().add = add_write;
        mac.world().remove = remove_write;
        let mut manager = mac.open();
        assert_eq!(add(&mut manager).unwrap().outcome, expected, "case {index}");
        assert_eq!(mac.own_state(), before, "case {index}");
        assert_eq!(mac.record_state(), "NOT_ADDED", "case {index}");
        assert_eq!(manager.state().record, None);
    }
}

/// For an adapter without a router, macOS may name its own address, and stop doing so.
#[test]
fn an_adapter_without_a_router_has_none_to_lose() {
    let mac = Mac::new(Ipv4Method::Static);
    mac.world().en90().gateway = Some([192, 168, 1, 77].into());
    mac.world().en90().services[0].static_router = None;
    mac.world().add = Write::Then(|w| w.en90().gateway = None);
    let outcome = add(&mut mac.open()).unwrap().outcome;
    assert_eq!(outcome, SecondaryOutcome::Added);
}

#[test]
fn a_changed_dhcp_client_id_counts_as_damage() {
    let mac = Mac::new(Ipv4Method::Dhcp);
    mac.world().details[0].dhcp_client_id = Some("rack 4".into());
    mac.world().add = Write::Then(|w| w.details[0].dhcp_client_id = None);
    let cause = Failure::OriginalAffected;
    let removal = Restoration::Failed { cause };
    let outcome = add(&mut mac.open()).unwrap().outcome;
    assert_eq!(outcome, SecondaryOutcome::AddFailed { cause, removal });
}

#[test]
fn a_lost_dhcp_lease_counts_as_damage_and_a_new_one_does_not() {
    let mac = Mac::new(Ipv4Method::Dhcp);
    mac.world().add = Write::Then(|w| w.details[0].dhcp_lease = Some(false));
    mac.world().remove = Write::Then(|w| w.details[0].dhcp_lease = Some(true));
    let outcome = add(&mut mac.open()).unwrap().outcome;
    let removal = Restoration::Verified;
    let cause = Failure::OriginalAffected;
    assert_eq!(outcome, SecondaryOutcome::AddFailed { cause, removal });

    let mac = Mac::new(Ipv4Method::Dhcp);
    {
        let mut world = mac.world();
        world.en90().ipv4 = vec![assigned([169, 254, 7, 7].into(), 16)];
        world.en90().gateway = None;
        world.details[0].dhcp_lease = Some(false);
        world.add = Write::Then(|w| {
            w.en90().ipv4[0] = assigned([192, 168, 1, 77].into(), 24);
            w.en90().gateway = Some([192, 168, 1, 1].into());
            w.details[0].dhcp_lease = Some(true);
        });
    }
    let outcome = add(&mut mac.open()).unwrap().outcome;
    assert_eq!(outcome, SecondaryOutcome::Added);
}

#[test]
fn a_partial_failure_that_stays_is_reported_and_kept_on_record() {
    let cases: [(Write, Write, Failure, Restoration); 4] = [
        (
            Write::FailAfterSaving,
            Write::Fail,
            IO_ERROR,
            Restoration::Failed { cause: IO_ERROR },
        ),
        (
            Write::FailAfterSaving,
            Write::Refuse(Refusal::SettingsBusy),
            IO_ERROR,
            Restoration::Failed {
                cause: Failure::Refused {
                    reason: Refusal::SettingsBusy,
                },
            },
        ),
        (
            Write::Then(|w| w.name_servers = Some(Vec::new())),
            Write::Works,
            Failure::OriginalAffected,
            Restoration::Failed {
                cause: Failure::OriginalAffected,
            },
        ),
        (
            Write::Then(|w| w.unreadable = true),
            Write::Works,
            Failure::StateUnavailable {
                reason: InventoryError::NetworkStateUnavailable,
            },
            Restoration::Unknown {
                cause: Failure::StateUnavailable {
                    reason: InventoryError::NetworkStateUnavailable,
                },
            },
        ),
    ];
    for (add_write, remove_write, cause, removal) in cases {
        let mac = Mac::new(Ipv4Method::Static);
        mac.world().add = add_write;
        mac.world().remove = remove_write;
        let mut manager = mac.open();
        let outcome = add(&mut manager).unwrap().outcome;
        assert_eq!(outcome, SecondaryOutcome::AddFailed { cause, removal });
        assert_eq!(mac.record_state(), "PENDING");
        assert_eq!(plan(&mut manager), Err(SecondaryError::AlreadyAdded));
    }
}

/// The service stays saved for the unplugged adapter. TRACE does not touch it until the
/// same hardware is back.
#[test]
fn an_adapter_unplugged_or_swapped_during_the_addition_is_left_alone() {
    let events: [(Event, Ownership); 2] = [
        (|w| w.unplug(), Ownership::AdapterMissing),
        (
            |w| w.en90().fingerprint = Some(OTHER_MAC.into()),
            Ownership::AdapterChanged,
        ),
    ];
    for (event, ownership) in events {
        let mac = Mac::new(Ipv4Method::Static);
        mac.world().add = Write::Then(event);
        let mut manager = mac.open();
        let started = mac.world().now;
        let report = add(&mut manager).unwrap();
        let lost = Failure::AdapterLost;
        let removal = Restoration::Unknown { cause: lost };
        assert_eq!(
            report.outcome,
            SecondaryOutcome::AddFailed {
                cause: lost,
                removal
            }
        );
        assert_eq!(report.observed, None);
        assert_eq!(mac.world().now, started, "no waiting for lost hardware");
        assert_eq!(mac.log(), ["add 2.0.0.53/24"]);
        assert_eq!(manager.state().ownership, Some(ownership));
        assert_eq!(
            manager.plan_remove(),
            Err(SecondaryError::NotOwned { ownership })
        );

        {
            let mut world = mac.world();
            world.en90().present = true;
            world.en90().fingerprint = Some(MAC.into());
            world.en90().ipv4 = vec![
                assigned([192, 168, 1, 77].into(), 24),
                assigned([2, 0, 0, 53].into(), 24),
            ];
        }
        assert_eq!(remove(&mut manager).unwrap().outcome, VERIFIED);
    }
}

#[test]
fn a_swap_during_the_dialog_of_a_removal_stops_it() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    add(&mut manager).unwrap();
    mac.world().during_authorization = Some(|w| w.en90().fingerprint = Some(OTHER_MAC.into()));
    let token = manager.plan_remove().unwrap().token;
    let result = manager.apply(&token, true, |_| panic!("the relay goes on"));
    let ownership = Ownership::AdapterChanged;
    assert_eq!(result, Err(SecondaryError::NotOwned { ownership }));
    assert_eq!(mac.log().len(), 1);
}

#[test]
fn a_removal_stops_the_relay_first() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    add(&mut manager).unwrap();
    let token = manager.plan_remove().unwrap().token;
    let result = manager.apply(&token, true, |_| false);
    assert_eq!(result, Err(SecondaryError::RelayRunning));
    assert_eq!(
        mac.log().len(),
        1,
        "the address stays while something may send from it"
    );
    assert_eq!(manager.state().ownership, Some(Ownership::InUse));

    let token = manager.plan_remove().unwrap().token;
    let report = manager.apply(&token, true, |address| {
        mac.world()
            .log
            .push(format!("relay from {address} stopped"));
        true
    });
    assert_eq!(report.unwrap().outcome, VERIFIED);
    assert_eq!(
        mac.log(),
        [
            "add 2.0.0.53/24",
            "relay from 2.0.0.53 stopped",
            "remove 2.0.0.53/24"
        ]
    );
}

#[test]
fn a_removal_is_judged_by_what_the_os_reports() {
    let failed = |cause| Restoration::Failed { cause };
    let cases: [(Write, Restoration); 6] = [
        (Write::Fail, failed(IO_ERROR)),
        (Write::FailAfterSaving, failed(IO_ERROR)),
        (Write::Ignore, failed(Failure::NotSaved)),
        (
            Write::Then(|w| w.en90().ipv4.push(assigned([2, 0, 0, 53].into(), 24))),
            failed(Failure::NotInUse),
        ),
        (
            Write::Then(|w| w.en90().services[0].static_router = None),
            failed(Failure::OriginalAffected),
        ),
        (
            Write::Then(|w| w.unplug()),
            Restoration::Unknown {
                cause: Failure::AdapterLost,
            },
        ),
    ];
    for (write, result) in cases {
        let mac = Mac::new(Ipv4Method::Static);
        let mut manager = mac.open();
        add(&mut manager).unwrap();
        mac.world().remove = write;
        let outcome = remove(&mut manager).unwrap().outcome;
        assert_eq!(outcome, SecondaryOutcome::Removal { result });
        assert_eq!(mac.record_state(), "ADDED");
    }
}

#[test]
fn after_a_restart_an_owned_address_is_found_and_only_removed_on_request() {
    for write in [Write::Works, Write::Crash] {
        let mac = Mac::new(Ipv4Method::Static);
        let before = mac.own_state();
        mac.world().add = write;
        let mut manager = mac.open();
        let crashed = catch_unwind(AssertUnwindSafe(|| add(&mut manager))).is_err();
        assert_eq!(crashed, matches!(write, Write::Crash));
        drop(manager);

        let mut manager = mac.open();
        let state = manager.state();
        assert_eq!(state.ownership, Some(Ownership::InUse));
        assert_eq!(state.record.unwrap().owned.service_id, NEW_ID);
        assert_eq!(mac.log().len(), 1, "nothing is removed on its own");
        assert_eq!(manager.forget(), Err(SecondaryError::StillOwned));
        mac.world().authorized = false;
        assert_eq!(remove(&mut manager).unwrap().outcome, VERIFIED);
        assert_eq!(mac.own_state(), before);
    }
}

#[test]
fn a_crash_during_the_removal_leaves_a_record_that_can_be_forgotten() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    add(&mut manager).unwrap();
    mac.world().remove = Write::Crash;
    assert!(catch_unwind(AssertUnwindSafe(|| remove(&mut manager))).is_err());
    drop(manager);
    // macOS finishes on its own.
    mac.world().en90().ipv4.truncate(1);
    let mut manager = mac.open();
    assert_eq!(manager.state().ownership, Some(Ownership::NotFound));
    manager.forget().unwrap();
    assert_eq!(manager.forget(), Err(SecondaryError::NothingAdded));
    assert_eq!(mac.open_again(manager).state().record, None);
}

impl Mac {
    fn open_again(&self, manager: SecondaryManager<Mac>) -> SecondaryManager<Mac> {
        drop(manager);
        self.open()
    }
}

#[test]
fn with_unclear_ownership_nothing_is_ever_removed() {
    fn mine(w: &mut World) -> &mut NetworkService {
        w.en90().services.last_mut().unwrap()
    }
    let cases: [(Event, Ownership); 12] = [
        (
            |w| mine(w).static_ipv4[0].address = [2, 0, 0, 54].into(),
            Ownership::Changed,
        ),
        (
            |w| mine(w).static_ipv4[0].prefix = Some(16),
            Ownership::Changed,
        ),
        (
            |w| mine(w).static_ipv4.push(assigned([2, 0, 0, 54].into(), 24)),
            Ownership::Changed,
        ),
        (
            |w| mine(w).static_router = Some([2, 0, 0, 1].into()),
            Ownership::Changed,
        ),
        (
            |w| mine(w).ipv4_method = Ipv4Method::Dhcp,
            Ownership::Changed,
        ),
        (
            |w| w.details.last_mut().unwrap().unsupported = vec!["DestAddresses".into()],
            Ownership::Changed,
        ),
        // The same address from another service, or the service on another interface.
        (|w| mine(w).id = "SOMEBODY".into(), Ownership::Changed),
        (
            |w| {
                let service = w.en90().services.pop().unwrap();
                w.adapters[1].services.push(service);
            },
            Ownership::Changed,
        ),
        (
            |w| w.en90().fingerprint = Some(OTHER_MAC.into()),
            Ownership::AdapterChanged,
        ),
        (|w| w.unplug(), Ownership::AdapterMissing),
        (
            |w| w.en90().kind = AdapterKind::Virtual,
            Ownership::AdapterChanged,
        ),
        (|w| w.unreadable = true, Ownership::Unknown),
    ];
    for (index, (event, ownership)) in cases.into_iter().enumerate() {
        let mac = Mac::new(Ipv4Method::Static);
        let mut manager = mac.open();
        add(&mut manager).unwrap();
        let mut manager = mac.open_again(manager);
        event(&mut mac.world());
        assert_eq!(manager.state().ownership, Some(ownership), "case {index}");
        let removal = manager.plan_remove();
        if ownership == Ownership::Unknown {
            let reason = InventoryError::NetworkStateUnavailable;
            assert_eq!(
                removal,
                Err(ChangeError::StateUnavailable { reason }.into())
            );
            assert_eq!(
                manager.forget(),
                Err(SecondaryError::NotOwned { ownership })
            );
        } else {
            let expected = Err(SecondaryError::NotOwned { ownership });
            assert_eq!(removal, expected, "case {index}");
            assert_eq!(manager.forget(), Ok(()), "case {index}");
        }
        assert_eq!(mac.log().len(), 1);
    }
}

/// Renaming or switching off the service in System Settings does not make it unclear.
#[test]
fn a_renamed_or_disabled_service_is_still_owned() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    add(&mut manager).unwrap();
    {
        let mut world = mac.world();
        let service = world.en90().services.last_mut().unwrap();
        service.name = Some("Disguise".into());
        service.enabled = false;
        world.en90().ipv4.truncate(1);
        world.en90().link = LinkState::Down;
    }
    assert_eq!(manager.state().ownership, Some(Ownership::NotInUse));
    assert_eq!(manager.forget(), Err(SecondaryError::StillOwned));
    assert_eq!(remove(&mut manager).unwrap().outcome, VERIFIED);
}

#[test]
fn a_remote_session_also_stops_a_removal() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    add(&mut manager).unwrap();
    mac.world().remote_session = Some(true);
    let expected = Err(ChangeError::RemoteSession.into());
    assert_eq!(manager.plan_remove(), expected);
}

#[test]
fn a_record_is_checked_before_it_is_trusted() {
    let mac = Mac::new(Ipv4Method::Static);
    let mut manager = mac.open();
    add(&mut manager).unwrap();
    let path = mac.world().dir.join("secondary-address.json");
    let good = fs::read_to_string(&path).unwrap();
    let mut manager = Some(manager);
    for (from, to) in [
        // The adapter's own service can never be taken for TRACE's.
        (NEW_ID, "SERVICE"),
        ("2.0.0.53/24", "2.0.0.0/24"),
        ("\"ADDED\"", "\"OTHER\""),
        ("{", "["),
    ] {
        drop(manager.take());
        fs::write(&path, good.replace(from, to)).unwrap();
        let mut opened = mac.open();
        let state = opened.state();
        assert_eq!(state.record, None, "{from}");
        assert!(state.damaged_record.unwrap().contains("damaged"));
        let remove = opened.plan_remove();
        assert_eq!(remove, Err(SecondaryError::NothingAdded));
        manager = Some(opened);
    }
    drop(manager.take());
    fs::write(
        &path,
        good.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2"),
    )
    .unwrap();
    let dir = mac.world().dir.clone();
    let newer = SecondaryManager::open(mac.clone(), &dir).err();
    assert_eq!(newer, Some(StorageError::UnsupportedVersion { found: 2 }));
    fs::write(&path, good).unwrap();
    let _first = mac.open();
    let second = SecondaryManager::open(mac.clone(), &dir).err();
    assert_eq!(second, Some(StorageError::StoreInUse));
}

#[test]
fn a_result_that_cannot_be_stored_is_still_reported() {
    let mac = Mac::new(Ipv4Method::Static);
    mac.world().add = Write::Then(|w| {
        fs::create_dir(w.dir.join("secondary-address.json.tmp")).unwrap();
    });
    let mut manager = mac.open();
    let report = add(&mut manager).unwrap();
    assert_eq!(report.outcome, SecondaryOutcome::Added);
    assert!(report.record_error.is_some());
    assert_eq!(mac.record_state(), "PENDING", "still on record as TRACE's");
}
