//! The adapter change transaction against a simulated Mac with its own clock. No setting
//! of this host is read or changed.

use std::cell::{RefCell, RefMut};
use std::collections::VecDeque;
use std::fs;
use std::net::Ipv4Addr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use trace_core::ipv4::{CidrError, Ipv4Cidr};
use trace_core::storage::StorageError;
use trace_net::change::*;
use trace_net::inventory::*;

const MAC: &str = "ethernet/02:00:00:00:00:01";
const OTHER_MAC: &str = "ethernet/02:00:00:00:00:02";

/// How the simulated OS treats one write. Writes beyond the script succeed.
#[derive(Clone)]
enum Write {
    /// Saved at once, in use after this time.
    AfterDelay(Duration),
    Refuse(Refusal),
    /// Fails before anything is saved.
    Fail,
    /// Saves, then fails to apply.
    FailAfterSaving,
    /// Reports success, but the adapter keeps its address.
    NeverUsed,
    /// Reports success, but the adapter falls back to an address it gives itself.
    SelfAssigned,
    /// Reports success and saves nothing.
    Ignore,
    Unplug,
    Swap,
    /// Succeeds, and the state cannot be read afterwards.
    Blind,
    /// Another program saves other settings right after the write.
    Overwritten,
    /// The app dies after the settings were saved.
    Crash,
}

struct World {
    now: Duration,
    adapter: Adapter,
    others: Vec<Adapter>,
    details: Vec<ServiceDetails>,
    routes: Vec<Route>,
    remote_session: Option<bool>,
    unreadable: bool,
    /// Whether a DHCP server answers.
    dhcp_server: bool,
    /// Effect that becomes visible later.
    later: Option<(Duration, Ipv4Settings)>,
    script: VecDeque<Write>,
    writes: Vec<Ipv4Settings>,
    authorization: Result<(), Refusal>,
    /// Between the authorization and its return.
    authorized: bool,
    releases: usize,
    /// What happens while the administrator dialog is open.
    during_authorization: Option<fn(&mut World)>,
    /// Record file as it was when each write began.
    records: Vec<Value>,
    dir: PathBuf,
}

#[derive(Clone)]
struct Mac(Rc<RefCell<World>>);

impl World {
    fn use_settings(&mut self, settings: &Ipv4Settings) {
        let (address, prefix, gateway) = match *settings {
            Ipv4Settings::Static { address, router } => {
                (address.address(), address.prefix(), router)
            }
            Ipv4Settings::Dhcp { .. } => ([10, 9, 0, 50].into(), 24, Some([10, 9, 0, 1].into())),
        };
        let dhcp = matches!(settings, Ipv4Settings::Dhcp { .. });
        self.details[0].dhcp_lease = Some(dhcp && self.dhcp_server);
        if dhcp && !self.dhcp_server {
            // The old address can stay for a while.
            return;
        }
        self.adapter.ipv4 = vec![assigned(address, prefix)];
        self.adapter.gateway = gateway;
    }

    fn save(&mut self, settings: &Ipv4Settings) {
        let service = &mut self.adapter.services[0];
        match settings {
            Ipv4Settings::Dhcp { client_id } => {
                service.ipv4_method = Ipv4Method::Dhcp;
                service.static_ipv4.clear();
                service.static_router = None;
                self.details[0].dhcp_client_id.clone_from(client_id);
            }
            Ipv4Settings::Static { address, router } => {
                service.ipv4_method = Ipv4Method::Static;
                service.static_ipv4 = vec![assigned(address.address(), address.prefix())];
                service.static_router = *router;
                self.details[0].dhcp_client_id = None;
            }
        }
    }

    fn set(&mut self, settings: &Ipv4Settings) {
        self.save(settings);
        self.use_settings(settings);
    }

    fn unplug(&mut self) {
        self.adapter.present = false;
        self.adapter.fingerprint = None;
        self.adapter.ipv4.clear();
    }
}

impl AdapterSystem for Mac {
    fn now(&self) -> Duration {
        self.0.borrow().now
    }

    fn wait(&mut self, time: Duration) {
        let mut world = self.world();
        world.now += time;
        let now = world.now;
        if let Some((_, settings)) = world.later.take_if(|(at, _)| *at <= now) {
            world.use_settings(&settings);
        }
    }

    fn observe(&mut self) -> Result<Observation, InventoryError> {
        let world = self.world();
        if world.unreadable {
            return Err(InventoryError::NetworkStateUnavailable);
        }
        let adapters = std::iter::once(&world.adapter).chain(&world.others);
        Ok(Observation {
            inventory: NicInventory {
                adapters: adapters.cloned().collect(),
            },
            routes: world.routes.clone(),
            services: world.details.clone(),
            remote_session: world.remote_session,
            name_servers: None,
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
        let mut world = self.world();
        world.authorized = false;
        world.releases += 1;
    }

    fn write(
        &mut self,
        adapter: &AdapterIdentity,
        settings: &Ipv4Settings,
    ) -> Result<(), WriteError> {
        let mut world = self.world();
        assert_eq!(adapter.interface, "en90");
        assert_eq!(adapter.fingerprint, MAC);
        assert_eq!(adapter.service_id, "SERVICE");
        assert!(world.authorized, "a write without permission");
        let record = fs::read(world.dir.join("adapter-change.json")).unwrap();
        world.records.push(serde_json::from_slice(&record).unwrap());
        world.writes.push(settings.clone());
        let failure = Err(WriteError::Failed { os_error: Some(5) });
        match world.script.pop_front() {
            None => world.set(settings),
            Some(Write::AfterDelay(delay)) => {
                world.save(settings);
                world.later = Some((world.now + delay, settings.clone()));
            }
            Some(Write::Refuse(reason)) => return Err(WriteError::Refused(reason)),
            Some(Write::Fail) => return failure,
            Some(Write::FailAfterSaving) => {
                world.save(settings);
                return failure;
            }
            Some(Write::NeverUsed) => world.save(settings),
            Some(Write::SelfAssigned) => {
                world.save(settings);
                world.adapter.ipv4 = vec![assigned([169, 254, 7, 7].into(), 16)];
                world.details[0].dhcp_lease = Some(true);
            }
            Some(Write::Ignore) => {}
            Some(Write::Unplug) => {
                world.save(settings);
                world.unplug();
            }
            Some(Write::Swap) => {
                world.set(settings);
                world.adapter.fingerprint = Some(OTHER_MAC.into());
            }
            Some(Write::Blind) => {
                world.set(settings);
                world.unreadable = true;
            }
            Some(Write::Overwritten) => world.set(&fixed("198.51.100.9/24", None)),
            Some(Write::Crash) => {
                world.save(settings);
                drop(world);
                panic!("simulated crash");
            }
        }
        Ok(())
    }
}

impl Mac {
    /// en90 with the given settings in use, and Wi-Fi with the default route.
    fn new(settings: &Ipv4Settings) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "trace-change-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let mut wifi = adapter("en91", AdapterKind::Wifi, "wifi/02:00:00:00:00:91", "WIFI");
        wifi.ipv4 = vec![assigned([172, 16, 0, 5].into(), 24)];
        wifi.default_route = true;
        let mut world = World {
            now: Duration::from_secs(1000),
            adapter: adapter("en90", AdapterKind::Ethernet, MAC, "SERVICE"),
            others: vec![wifi],
            details: vec![ServiceDetails {
                service_id: "SERVICE".into(),
                dhcp_client_id: None,
                dhcp_lease: Some(false),
                unsupported: Vec::new(),
            }],
            routes: Vec::new(),
            remote_session: Some(false),
            unreadable: false,
            dhcp_server: true,
            later: None,
            script: VecDeque::new(),
            writes: Vec::new(),
            authorization: Ok(()),
            authorized: false,
            releases: 0,
            during_authorization: None,
            records: Vec::new(),
            dir: std::env::temp_dir().join(name),
        };
        world.set(settings);
        Self(Rc::new(RefCell::new(world)))
    }

    fn world(&self) -> RefMut<'_, World> {
        self.0.borrow_mut()
    }

    fn scripted(settings: &Ipv4Settings, script: &[Write]) -> Self {
        let mac = Self::new(settings);
        mac.world().script = script.iter().cloned().collect();
        mac
    }

    fn open(&self) -> AdapterManager<Mac> {
        let dir = self.world().dir.clone();
        AdapterManager::open(self.clone(), &dir).unwrap()
    }

    fn writes(&self) -> Vec<Ipv4Settings> {
        self.world().writes.clone()
    }

    fn saved(&self) -> Value {
        let path = self.world().dir.join("adapter-change.json");
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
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

fn fixed(address: &str, router: Option<&str>) -> Ipv4Settings {
    Ipv4Settings::Static {
        address: Ipv4Cidr::parse(address).unwrap(),
        router: router.map(|router| router.parse().unwrap()),
    }
}

fn dhcp() -> Ipv4Settings {
    Ipv4Settings::Dhcp { client_id: None }
}

fn to_static(address: &str, router: Option<&str>) -> ChangeRequest {
    ChangeRequest {
        interface: "en90".into(),
        settings: RequestedSettings::Static {
            address: address.into(),
            router: router.map(str::to_owned),
        },
    }
}

fn to_dhcp() -> ChangeRequest {
    ChangeRequest {
        interface: "en90".into(),
        settings: RequestedSettings::Dhcp {},
    }
}

fn old() -> Ipv4Settings {
    fixed("192.0.2.10/24", None)
}

/// The change most tests make: from `old` to another subnet, without a router.
fn request() -> ChangeRequest {
    to_static("10.20.0.5/16", None)
}

fn new() -> Ipv4Settings {
    fixed("10.20.0.5/16", None)
}

/// Plans, confirms and runs a change with every approval.
fn run(mac: &Mac, request: &ChangeRequest) -> ChangeReport {
    let mut manager = mac.open();
    let plan = manager.plan(request).unwrap();
    manager.apply(&plan.token, true).unwrap()
}

fn failed(cause: Failure, rollback: Restoration) -> ChangeOutcome {
    ChangeOutcome::Failed { cause, rollback }
}

const IO_ERROR: Failure = Failure::WriteFailed { os_error: Some(5) };

#[test]
fn a_plan_shows_the_change_and_writes_nothing() {
    let mac = Mac::new(&fixed("192.0.2.10/24", Some("192.0.2.1")));
    let mut manager = mac.open();
    let plan = manager.plan(&to_static("203.0.113.5/29", None)).unwrap();
    let mut json = serde_json::to_value(&plan).unwrap();
    assert_eq!(
        json.as_object_mut().unwrap().remove("token"),
        Some(json!(plan.token))
    );
    assert_eq!(
        json,
        json!({
            "expiresInSeconds": 60,
            "kind": "CHANGE",
            "adapter": { "interface": "en90", "fingerprint": MAC, "serviceId": "SERVICE" },
            "serviceName": "SERVICE name",
            "before": {
                "settings": {
                    "method": "STATIC", "address": "192.0.2.10/24", "router": "192.0.2.1"
                },
                "addresses": [{ "address": "192.0.2.10", "prefix": 24 }],
                "gateway": "192.0.2.1",
                "defaultRoute": false,
                "dhcpLease": false
            },
            "desired": { "method": "STATIC", "address": "203.0.113.5/29", "router": null },
            "defaultRoute": "MAY_BE_REMOVED",
            "warnings": [{ "code": "PUBLIC_ADDRESS" }]
        })
    );
    assert!(mac.writes().is_empty());
    assert!(manager.last_change().is_none());
    assert!(!mac.world().dir.join("adapter-change.json").exists());
}

#[test]
fn a_static_change_is_confirmed_by_what_the_os_reports() {
    let delay = Duration::from_secs(3);
    let mac = Mac::scripted(&old(), &[Write::AfterDelay(delay)]);
    let mut manager = mac.open();
    let plan = manager.plan(&request()).unwrap();
    assert_eq!(plan.change.default_route, None);
    // No default route is involved, so no approval for it is needed.
    let report = manager.apply(&plan.token, false).unwrap();
    assert_eq!(report.outcome, ChangeOutcome::StaticInUse);
    assert_eq!(report.record_error, None);
    let observed = report.observed.unwrap();
    assert_eq!(observed.settings, Some(new()));
    assert_eq!(observed.addresses, [assigned([10, 20, 0, 5].into(), 16)]);
    assert_eq!(mac.writes(), [new()]);
    assert_eq!(mac.world().now, Duration::from_secs(1003));

    let record = manager.last_change().unwrap();
    assert_eq!(record.transaction_id, report.transaction_id);
    assert_eq!(record.state, RecordState::Applied);
    assert_eq!(record.original, old());
    assert!(manager.recovery().is_none());
}

#[test]
fn the_original_settings_are_on_disk_before_the_write() {
    let before = fixed("192.0.2.10/24", Some("192.0.2.1"));
    let mac = Mac::new(&before);
    run(&mac, &request());
    let record = &mac.world().records[0];
    assert_eq!(record["schemaVersion"], 1);
    let change = &record["change"];
    assert_eq!(change["state"], "PENDING");
    let original = json!({ "method": "STATIC", "address": "192.0.2.10/24", "router": "192.0.2.1" });
    assert_eq!(change["original"], original);
    assert_eq!(change["before"]["gateway"], "192.0.2.1");
    assert_eq!(change["adapter"]["fingerprint"], MAC);
    assert!(change["unixMillis"].as_u64().unwrap() > 1_700_000_000_000);
}

#[test]
fn without_a_stored_snapshot_nothing_is_written() {
    let mac = Mac::new(&old());
    let mut manager = mac.open();
    let plan = manager.plan(&request()).unwrap();
    // A directory in the place of the temporary file.
    let dir = mac.world().dir.clone();
    fs::create_dir(dir.join("adapter-change.json.tmp")).unwrap();
    let error = manager.apply(&plan.token, true).unwrap_err();
    assert!(matches!(
        error,
        ChangeError::SnapshotFailed {
            reason: StorageError::StorageFailed { os_error: Some(_) }
        }
    ));
    assert!(mac.writes().is_empty());
    assert!(manager.last_change().is_none());
}

#[test]
fn invalid_settings_are_refused() {
    let mac = Mac::new(&old());
    let mut manager = mac.open();
    for (address, reason) in [
        ("", CidrError::InvalidAddress),
        ("10.0.0", CidrError::InvalidAddress),
        ("10.0.0.5", CidrError::InvalidPrefix),
        ("10.0.0.5/0", CidrError::InvalidPrefix),
        ("10.0.0.5/33", CidrError::InvalidPrefix),
        ("10.0.0.0/24", CidrError::UnusableHost),
        ("10.0.0.255/24", CidrError::UnusableHost),
        ("127.0.0.2/8", CidrError::UnusableHost),
        ("169.254.1.1/16", CidrError::UnusableHost),
        ("224.0.0.5/24", CidrError::UnusableHost),
    ] {
        assert_eq!(
            manager.plan(&to_static(address, None)),
            Err(ChangeError::InvalidAddress { reason }),
            "{address}"
        );
    }
    for router in [
        "x",
        "",
        "10.0.1.1",
        "10.0.0.5",
        "10.0.0.0",
        "10.0.0.255",
        "0.0.0.0",
    ] {
        assert_eq!(
            manager.plan(&to_static("10.0.0.5/24", Some(router))),
            Err(ChangeError::InvalidRouter),
            "{router}"
        );
    }
    assert_eq!(
        manager.plan(&to_static("192.0.2.10/24", None)),
        Err(ChangeError::NoChange)
    );
    let parse = serde_json::from_value::<ChangeRequest>;
    let good = json!({ "interface": "en90", "settings": { "method": "DHCP" } });
    assert_eq!(parse(good).unwrap(), to_dhcp());
    for settings in [
        json!({ "method": "DHCP", "address": "10.0.0.5/24" }),
        json!({ "method": "STATIC", "address": "10.0.0.5/24", "dns": "10.0.0.1" }),
        json!({ "method": "STATIC" }),
        json!({ "method": "OFF" }),
    ] {
        let request = json!({ "interface": "en90", "settings": settings });
        assert!(parse(request.clone()).is_err(), "{request}");
    }
    assert!(mac.writes().is_empty());
}

/// Plans on a Mac that differs from the usual one.
fn plan_with(
    settings: &Ipv4Settings,
    request: &ChangeRequest,
    prepare: impl FnOnce(&mut World),
) -> Result<ChangePlan, ChangeError> {
    let mac = Mac::new(settings);
    prepare(&mut mac.world());
    let result = mac.open().plan(request);
    assert!(mac.writes().is_empty());
    result
}

#[test]
fn only_one_unambiguous_physical_ethernet_adapter_can_be_changed() {
    let refused = |prepare: fn(&mut World)| plan_with(&old(), &request(), prepare).unwrap_err();
    for kind in [AdapterKind::Wifi, AdapterKind::Vpn, AdapterKind::Virtual] {
        let result = plan_with(&old(), &request(), |world| world.adapter.kind = kind);
        assert_eq!(result, Err(ChangeError::NotEthernet { kind }));
    }
    for link in [LinkState::Down, LinkState::Unknown] {
        let result = plan_with(&old(), &request(), |world| world.adapter.link = link);
        assert_eq!(result, Err(ChangeError::LinkNotUp { link }));
    }
    assert_eq!(
        refused(|world| world.adapter.fingerprint = None),
        ChangeError::NoIdentity
    );
    assert_eq!(refused(World::unplug), ChangeError::AdapterNotFound);
    assert_eq!(
        refused(|world| world.adapter.bsd_name = Some("en92".into())),
        ChangeError::AdapterNotFound
    );
    assert_eq!(
        refused(|world| world.unreadable = true),
        ChangeError::StateUnavailable {
            reason: InventoryError::NetworkStateUnavailable
        }
    );
    assert_eq!(
        refused(|world| world.remote_session = Some(true)),
        ChangeError::RemoteSession
    );
    assert_eq!(
        refused(|world| world.adapter.services[0].enabled = false),
        ChangeError::AmbiguousService { enabled: 0 }
    );
    assert_eq!(
        refused(|world| {
            let second = world.adapter.services[0].clone();
            world.adapter.services.push(second);
        }),
        ChangeError::AmbiguousService { enabled: 2 }
    );
    let disabled = plan_with(&old(), &request(), |world| {
        let mut second = world.adapter.services[0].clone();
        second.enabled = false;
        world.adapter.services.insert(0, second);
    });
    assert!(disabled.is_ok(), "a disabled service has no effect");
}

#[test]
fn settings_that_could_not_be_restored_are_refused() {
    let second = || assigned([192, 0, 2, 11].into(), 24);
    let refused = |prepare: &dyn Fn(&mut World)| {
        plan_with(&old(), &request(), |world| prepare(world)).unwrap_err()
    };
    assert_eq!(
        refused(&|world| world.adapter.ipv4.push(second())),
        ChangeError::SeveralAddresses
    );
    assert_eq!(
        refused(&|world| world.adapter.services[0].static_ipv4.push(second())),
        ChangeError::SeveralAddresses
    );
    for method in [Ipv4Method::Other, Ipv4Method::Unknown] {
        assert_eq!(
            refused(&|world| world.adapter.services[0].ipv4_method = method),
            ChangeError::UnsupportedSettings
        );
    }
    assert_eq!(
        refused(&|world| world.details[0].unsupported = vec!["AdditionalRoutes".into()]),
        ChangeError::UnsupportedSettings
    );
    assert_eq!(
        refused(&|world| world.details.clear()),
        ChangeError::UnsupportedSettings
    );
    let far = Some([10, 0, 0, 1].into());
    assert_eq!(
        refused(&|world| world.adapter.services[0].static_router = far),
        ChangeError::UnsupportedSettings,
        "a saved router outside the subnet"
    );
    for prepare in [
        (|world: &mut World| world.adapter.ipv4.clear()) as fn(&mut World),
        |world| world.adapter.ipv4[0].prefix = Some(25),
        |world| world.adapter.ipv4[0].address = [192, 0, 2, 12].into(),
        |world| world.adapter.gateway = Some([192, 0, 2, 1].into()),
    ] {
        assert_eq!(refused(&prepare), ChangeError::SettingsNotInUse);
    }
    let routed = fixed("192.0.2.10/24", Some("192.0.2.1"));
    let unused = plan_with(&routed, &request(), |world| world.adapter.gateway = None);
    assert_eq!(unused, Err(ChangeError::SettingsNotInUse));
    // macOS may name the own address when there is no router.
    let own = plan_with(&old(), &request(), |world| {
        world.adapter.gateway = Some([192, 0, 2, 10].into());
    });
    assert!(own.is_ok());
}

#[test]
fn a_subnet_that_another_adapter_or_a_vpn_uses_is_refused() {
    let overlap = |name: &str| {
        Err(ChangeError::SubnetOverlap {
            interface: name.into(),
        })
    };
    let plan = |address: &str, prepare: &dyn Fn(&mut World)| {
        plan_with(&old(), &to_static(address, None), |world| prepare(world)).map(drop)
    };
    let nothing: &dyn Fn(&mut World) = &|_| {};
    assert_eq!(plan("172.16.0.9/24", nothing), overlap("en91"));
    assert_eq!(plan("172.16.9.9/16", nothing), overlap("en91"));
    // The other way round: 172.16.0.4/30 lies inside the subnet of en91.
    assert_eq!(plan("172.16.0.6/30", nothing), overlap("en91"));
    assert_eq!(plan("172.16.1.9/24", nothing), Ok(()));
    let no_prefix: &dyn Fn(&mut World) = &|world| world.others[0].ipv4[0].prefix = None;
    assert_eq!(plan("172.16.0.9/24", no_prefix), overlap("en91"));

    let route = |destination: [u8; 4], prefix, interface: &str| {
        let route = Route {
            destination: destination.into(),
            prefix,
            interface: interface.into(),
        };
        plan("10.20.0.5/16", &move |world| {
            world.routes = vec![route.clone()];
        })
    };
    assert_eq!(route([10, 0, 0, 0], 8, "utun4"), overlap("utun4"));
    assert_eq!(route([10, 20, 7, 7], 32, "utun4"), overlap("utun4"));
    assert_eq!(route([10, 21, 0, 0], 16, "utun4"), Ok(()));
    assert_eq!(route([10, 20, 0, 0], 16, "en90"), Ok(()), "its own route");
    assert_eq!(route([0, 0, 0, 0], 0, "utun4"), Ok(()), "default route");
    assert_eq!(route([0, 0, 0, 0], 1, "utun4"), Ok(()), "half of one");
    let upper_half = plan_with(&old(), &to_static("172.20.0.5/16", None), |world| {
        world.routes = vec![Route {
            destination: [128, 0, 0, 0].into(),
            prefix: 1,
            interface: "utun4".into(),
        }];
    });
    assert!(upper_half.is_ok());
    let multicast = plan_with(&old(), &to_static("200.0.0.5/2", None), |world| {
        world.routes = vec![Route {
            destination: [224, 0, 0, 0].into(),
            prefix: 4,
            interface: "en91".into(),
        }];
    });
    assert!(multicast.is_ok());
}

#[test]
fn saved_settings_of_an_unplugged_adapter_are_a_warning() {
    let mut unplugged = adapter("en92", AdapterKind::Ethernet, OTHER_MAC, "SPARE");
    unplugged.present = false;
    unplugged.services[0].static_ipv4 = vec![assigned([10, 20, 0, 9].into(), 24)];
    let warnings = |address, enabled, remote_session| {
        plan_with(&old(), &to_static(address, None), |world| {
            unplugged.services[0].enabled = enabled;
            world.others.push(unplugged.clone());
            world.remote_session = remote_session;
        })
        .unwrap()
        .change
        .warnings
    };
    let mut warnings = warnings;
    let overlap = Warning::SavedSubnetOverlap {
        service: "SPARE name".into(),
    };
    assert_eq!(warnings("10.20.0.5/16", true, Some(false)), [overlap]);
    assert_eq!(warnings("10.20.0.5/16", false, Some(false)), []);
    assert_eq!(warnings("10.21.0.5/16", true, Some(false)), []);
    assert_eq!(
        warnings("192.0.2.20/24", true, Some(false)),
        [Warning::PublicAddress],
        "the adapter does not collide with itself"
    );
    assert_eq!(
        warnings("10.21.0.5/16", true, None),
        [Warning::RemoteSessionUnknown]
    );
}

#[test]
fn an_effect_on_the_default_route_needs_its_own_approval() {
    let routed = fixed("192.0.2.10/24", Some("192.0.2.1"));
    let with_router = to_static("10.20.0.5/16", Some("10.20.0.1"));
    for (from, to, effect) in [
        (&old(), request(), None),
        (
            &old(),
            with_router.clone(),
            Some(DefaultRouteEffect::MayBeAdded),
        ),
        (&old(), to_dhcp(), Some(DefaultRouteEffect::MayBeAdded)),
        (&routed, request(), Some(DefaultRouteEffect::MayBeRemoved)),
        (&routed, with_router, Some(DefaultRouteEffect::MayChange)),
        (&routed, to_dhcp(), Some(DefaultRouteEffect::MayChange)),
        (&dhcp(), request(), Some(DefaultRouteEffect::MayBeRemoved)),
    ] {
        let mac = Mac::new(from);
        let mut manager = mac.open();
        let plan = manager.plan(&to).unwrap();
        assert_eq!(plan.change.default_route, effect, "{from:?} to {to:?}");
        if effect.is_some() {
            assert_eq!(
                manager.apply(&plan.token, false),
                Err(ChangeError::DefaultRouteApprovalRequired)
            );
            assert!(mac.writes().is_empty());
        }
        // The same plan is still there for the approval.
        manager.apply(&plan.token, true).unwrap();
        assert_eq!(mac.writes().len(), 1);
    }
    // macOS uses the adapter as primary although it reports no router.
    let primary = plan_with(&old(), &request(), |world| {
        world.adapter.default_route = true;
    });
    let effect = primary.unwrap().change.default_route;
    assert_eq!(effect, Some(DefaultRouteEffect::MayBeRemoved));
}

#[test]
fn a_plan_works_once_and_only_for_60_seconds() {
    let mac = Mac::new(&old());
    let mut manager = mac.open();
    assert_eq!(manager.apply("", true), Err(ChangeError::PlanRequired));
    let replaced = manager.plan(&request()).unwrap();
    let plan = manager.plan(&request()).unwrap();
    for token in [replaced.token.as_str(), "", "0000000000000000"] {
        assert_eq!(manager.apply(token, true), Err(ChangeError::PlanRequired));
    }
    mac.world().now += Duration::from_secs(60);
    assert_eq!(
        manager.apply(&plan.token, true),
        Err(ChangeError::PlanExpired)
    );
    assert_eq!(
        manager.apply(&plan.token, true),
        Err(ChangeError::PlanRequired)
    );
    // A request that is refused withdraws the earlier plan as well.
    let withdrawn = manager.plan(&request()).unwrap();
    manager.plan(&to_static("x", None)).unwrap_err();
    assert_eq!(
        manager.apply(&withdrawn.token, true),
        Err(ChangeError::PlanRequired)
    );
    assert!(mac.writes().is_empty());

    let plan = manager.plan(&request()).unwrap();
    mac.world().now += Duration::from_millis(59_999);
    manager.apply(&plan.token, true).unwrap();
    assert_eq!(
        manager.apply(&plan.token, true),
        Err(ChangeError::PlanRequired)
    );
    assert_eq!(mac.writes(), [new()]);
}

#[test]
fn a_refused_authorization_writes_nothing() {
    for reason in [Refusal::PermissionDenied, Refusal::SettingsBusy] {
        let mac = Mac::new(&old());
        mac.world().authorization = Err(reason);
        let mut manager = mac.open();
        let plan = manager.plan(&request()).unwrap();
        assert_eq!(
            manager.apply(&plan.token, true),
            Err(ChangeError::Refused { reason })
        );
        assert!(mac.writes().is_empty());
        assert!(manager.last_change().is_none());
        assert_eq!(
            manager.apply(&plan.token, true),
            Err(ChangeError::PlanRequired)
        );
    }
}

/// The events happen while the administrator dialog is open, the latest moment at which
/// the transaction can still notice them before it writes.
#[test]
fn whatever_changed_since_the_plan_stops_it() {
    type Case = (fn(&mut World), ChangeError);
    let cases: [Case; 9] = [
        (
            |world| world.adapter.fingerprint = Some(OTHER_MAC.into()),
            ChangeError::AdapterChanged,
        ),
        (
            |world| {
                world.adapter.services[0].id = "OTHER".into();
                world.details[0].service_id = "OTHER".into();
            },
            ChangeError::AdapterChanged,
        ),
        (World::unplug, ChangeError::AdapterNotFound),
        (
            |world| world.adapter.link = LinkState::Down,
            ChangeError::LinkNotUp {
                link: LinkState::Down,
            },
        ),
        (
            |world| world.set(&fixed("192.0.2.77/24", None)),
            ChangeError::StalePlan,
        ),
        (
            |world| world.adapter.default_route = true,
            ChangeError::StalePlan,
        ),
        (
            |world| world.remote_session = Some(true),
            ChangeError::RemoteSession,
        ),
        (
            |world| {
                world.routes.push(Route {
                    destination: [10, 0, 0, 0].into(),
                    prefix: 8,
                    interface: "utun4".into(),
                });
            },
            ChangeError::SubnetOverlap {
                interface: "utun4".into(),
            },
        ),
        (
            |world| world.unreadable = true,
            ChangeError::StateUnavailable {
                reason: InventoryError::NetworkStateUnavailable,
            },
        ),
    ];
    for (index, (event, expected)) in cases.into_iter().enumerate() {
        let mac = Mac::new(&old());
        mac.world().during_authorization = Some(event);
        let mut manager = mac.open();
        let plan = manager.plan(&request()).unwrap();
        assert_eq!(
            manager.apply(&plan.token, true),
            Err(expected),
            "case {index}"
        );
        assert!(mac.writes().is_empty(), "case {index}");
        assert!(manager.last_change().is_none(), "case {index}");
    }
}

#[test]
fn a_write_that_changed_nothing_needs_no_rollback() {
    for (write, cause) in [
        (
            Write::Refuse(Refusal::AdapterChanged),
            Failure::Refused {
                reason: Refusal::AdapterChanged,
            },
        ),
        (
            Write::Refuse(Refusal::PermissionDenied),
            Failure::Refused {
                reason: Refusal::PermissionDenied,
            },
        ),
        (Write::Fail, IO_ERROR),
    ] {
        let mac = Mac::scripted(&old(), &[write]);
        let report = run(&mac, &request());
        assert_eq!(report.outcome, ChangeOutcome::NotApplied { cause });
        assert_eq!(report.observed.unwrap().settings, Some(old()));
        assert_eq!(mac.writes(), [new()], "only the change itself");
        assert_eq!(mac.saved()["change"]["state"], "NOT_APPLIED");
    }
}

#[test]
fn a_change_that_cannot_be_confirmed_is_taken_back() {
    let routed = fixed("192.0.2.10/24", Some("192.0.2.1"));
    let client = Ipv4Settings::Dhcp {
        client_id: Some("rack 4".into()),
    };
    for original in [&old(), &routed, &client] {
        for (write, cause) in [
            (Write::FailAfterSaving, IO_ERROR),
            (Write::NeverUsed, Failure::NotInUse),
            (Write::Ignore, Failure::NotSaved),
        ] {
            let mac = Mac::scripted(original, &[write]);
            let report = run(&mac, &request());
            assert_eq!(report.outcome, failed(cause, Restoration::Verified));
            assert_eq!(report.observed.unwrap().settings.as_ref(), Some(original));
            assert_eq!(mac.writes(), [new(), original.clone()]);
            assert_eq!(mac.saved()["change"]["state"], "RESTORED");
            assert!(mac.open().recovery().is_none());
        }
    }
    let mac = Mac::scripted(&old(), &[Write::NeverUsed]);
    run(&mac, &request());
    assert_eq!(mac.world().now, Duration::from_secs(1015), "one timeout");
}

#[test]
fn a_rollback_that_fails_is_reported_and_stays_open() {
    let refused = Failure::Refused {
        reason: Refusal::PermissionDenied,
    };
    for (rollback, cause) in [
        (Write::Fail, IO_ERROR),
        (Write::Refuse(Refusal::PermissionDenied), refused),
        (Write::Ignore, Failure::NotSaved),
    ] {
        let mac = Mac::scripted(&old(), &[Write::NeverUsed, rollback]);
        let report = run(&mac, &request());
        assert_eq!(
            report.outcome,
            failed(Failure::NotInUse, Restoration::Failed { cause })
        );
        assert_eq!(report.observed.unwrap().settings, Some(new()));
        assert_eq!(mac.writes(), [new(), old()], "no second attempt");
        assert_eq!(mac.saved()["change"]["state"], "PENDING");

        let mut manager = mac.open();
        assert_eq!(manager.recovery().unwrap().current, CurrentState::Desired);
        assert_eq!(manager.plan(&request()), Err(ChangeError::RecoveryPending));
    }
}

#[test]
fn a_rollback_that_cannot_be_judged_is_unknown() {
    let unreadable = Failure::StateUnavailable {
        reason: InventoryError::NetworkStateUnavailable,
    };
    let lost = Failure::AdapterLost;
    for (script, cause, rollback, writes) in [
        // Without a certain identity, no second write.
        (vec![Write::Unplug], lost, lost, 1),
        (vec![Write::Swap], lost, lost, 1),
        (vec![Write::Blind], unreadable, unreadable, 1),
        (
            vec![Write::Overwritten],
            Failure::NotSaved,
            Failure::ChangedElsewhere,
            1,
        ),
        (
            vec![Write::NeverUsed, Write::Unplug],
            Failure::NotInUse,
            lost,
            2,
        ),
        (
            vec![Write::NeverUsed, Write::Blind],
            Failure::NotInUse,
            unreadable,
            2,
        ),
    ] {
        let mac = Mac::scripted(&old(), &script);
        let report = run(&mac, &request());
        let rollback = Restoration::Unknown { cause: rollback };
        assert_eq!(report.outcome, failed(cause, rollback));
        assert_eq!(mac.writes().len(), writes);
        assert_eq!(mac.saved()["change"]["state"], "PENDING");
    }
    // The original is saved again, but the adapter does not take it up.
    let mac = Mac::scripted(&old(), &[Write::SelfAssigned, Write::NeverUsed]);
    let report = run(&mac, &request());
    let cause = Failure::NotInUse;
    let unknown = Restoration::Unknown { cause };
    assert_eq!(report.outcome, failed(cause, unknown));
    assert_eq!(report.observed.unwrap().settings, Some(old()));
}

#[test]
fn an_adapter_lost_during_the_change_ends_it_at_once() {
    let mac = Mac::scripted(&old(), &[Write::Unplug]);
    let report = run(&mac, &request());
    assert_eq!(report.observed, None);
    assert_eq!(mac.world().now, Duration::from_secs(1000));
    let current = mac.open().recovery().unwrap().current;
    assert_eq!(current, CurrentState::AdapterMissing);
}

#[test]
fn dhcp_without_a_lease_is_set_but_not_called_connected() {
    let mac = Mac::new(&old());
    mac.world().dhcp_server = false;
    let report = run(&mac, &to_dhcp());
    assert_eq!(report.outcome, ChangeOutcome::DhcpWithoutLease);
    let observed = report.observed.unwrap();
    assert_eq!(observed.settings, Some(dhcp()));
    // The old address is still there and must not pass for a lease.
    assert_eq!(observed.addresses, [assigned([192, 0, 2, 10].into(), 24)]);
    assert_eq!(observed.dhcp_lease, Some(false));
    assert_eq!(mac.writes(), [dhcp()], "no rollback");
    assert_eq!(mac.world().now, Duration::from_secs(1015));
    assert_eq!(mac.saved()["change"]["state"], "APPLIED");

    let mac = Mac::scripted(&old(), &[Write::AfterDelay(Duration::from_secs(4))]);
    let report = run(&mac, &to_dhcp());
    assert_eq!(report.outcome, ChangeOutcome::DhcpWithLease);

    let mac = Mac::scripted(&old(), &[Write::SelfAssigned]);
    let report = run(&mac, &to_dhcp());
    assert_eq!(report.outcome, ChangeOutcome::DhcpWithoutLease);

    let client_id = Some("rack 4".into());
    for current in [dhcp(), Ipv4Settings::Dhcp { client_id }] {
        let again = plan_with(&current, &to_dhcp(), |_| {});
        assert_eq!(again, Err(ChangeError::NoChange));
    }
    let away = plan_with(&dhcp(), &request(), |_| {}).unwrap();
    assert_eq!(away.change.warnings, [Warning::DnsMayChange]);
}

#[test]
fn a_rollback_to_dhcp_needs_a_lease_only_if_there_was_one() {
    for (lease_before, rollback) in [
        (Some(false), Restoration::Verified),
        (
            Some(true),
            Restoration::Unknown {
                cause: Failure::NotInUse,
            },
        ),
        (
            None,
            Restoration::Unknown {
                cause: Failure::NotInUse,
            },
        ),
    ] {
        let mac = Mac::scripted(&dhcp(), &[Write::NeverUsed]);
        mac.world().details[0].dhcp_lease = lease_before;
        mac.world().dhcp_server = false;
        let report = run(&mac, &request());
        assert_eq!(report.outcome, failed(Failure::NotInUse, rollback));
    }
}

/// Runs a change in which the app dies after the settings were saved.
fn crash(original: &Ipv4Settings) -> Mac {
    let mac = Mac::scripted(original, &[Write::Crash]);
    let mut manager = mac.open();
    let plan = manager.plan(&request()).unwrap();
    let result = catch_unwind(AssertUnwindSafe(|| manager.apply(&plan.token, true)));
    assert!(result.is_err());
    mac
}

#[test]
fn after_a_crash_recovery_is_only_offered() {
    let mac = crash(&old());
    let mut manager = mac.open();
    let offer = manager.recovery().unwrap();
    assert_eq!(offer.record.original, old());
    assert_eq!(offer.record.desired, new());
    assert_eq!(offer.current, CurrentState::Desired);
    assert_eq!(mac.writes(), [new()], "opening writes nothing");
    assert_eq!(manager.plan(&request()), Err(ChangeError::RecoveryPending));

    let plan = manager.plan_recovery().unwrap();
    assert_eq!(plan.change.kind, ChangeKind::Recovery);
    assert_eq!(plan.change.desired, old());
    assert_eq!(plan.change.before.settings, Some(new()));
    assert_eq!(mac.writes(), [new()], "nor does the plan");

    let report = manager.apply(&plan.token, true).unwrap();
    let result = Restoration::Verified;
    assert_eq!(report.outcome, ChangeOutcome::Recovery { result });
    assert_eq!(mac.writes(), [new(), old()]);
    assert_eq!(manager.last_change().unwrap().state, RecordState::Restored);
    assert!(manager.recovery().is_none());
    assert_eq!(manager.plan_recovery(), Err(ChangeError::NothingToRecover));
    assert_eq!(
        manager.dismiss_recovery(),
        Err(ChangeError::NothingToRecover)
    );
    drop(manager);
    assert!(mac.open().recovery().is_none());
}

#[test]
fn a_recovery_is_bound_to_the_adapter_and_the_plan() {
    let mac = crash(&old());
    mac.world().adapter.fingerprint = Some(OTHER_MAC.into());
    let mut manager = mac.open();
    let current = manager.recovery().unwrap().current;
    assert_eq!(current, CurrentState::AdapterMissing);
    assert_eq!(manager.plan_recovery(), Err(ChangeError::AdapterChanged));

    mac.world().adapter.fingerprint = Some(MAC.into());
    mac.world().adapter.services[0].id = "OTHER".into();
    let current = manager.recovery().unwrap().current;
    assert_eq!(current, CurrentState::AdapterMissing, "another service");
    assert_eq!(manager.plan_recovery(), Err(ChangeError::AdapterChanged));
    mac.world().adapter.services[0].id = "SERVICE".into();

    mac.world().details[0].unsupported = vec!["AdditionalRoutes".into()];
    assert_eq!(
        manager.plan_recovery(),
        Err(ChangeError::UnsupportedSettings)
    );
    mac.world().details[0].unsupported.clear();
    mac.world().unreadable = true;
    assert_eq!(manager.recovery().unwrap().current, CurrentState::Unknown);
    mac.world().unreadable = false;

    // Wi-Fi joined the original subnet in the meantime.
    mac.world().others[0].ipv4 = vec![assigned([192, 0, 2, 99].into(), 24)];
    let plan = manager.plan_recovery().unwrap();
    let interface = "en91".into();
    let overlap = Warning::SubnetOverlap { interface };
    assert_eq!(plan.change.warnings, [Warning::PublicAddress, overlap]);
    mac.world().adapter.gateway = Some([10, 20, 0, 1].into());
    assert_eq!(
        manager.apply(&plan.token, true),
        Err(ChangeError::StalePlan)
    );
    assert_eq!(mac.writes(), [new()]);
    assert_eq!(manager.last_change().unwrap().state, RecordState::Pending);

    mac.world().script = [Write::Fail].into();
    let plan = manager.plan_recovery().unwrap();
    let report = manager.apply(&plan.token, true).unwrap();
    let result = Restoration::Failed { cause: IO_ERROR };
    assert_eq!(report.outcome, ChangeOutcome::Recovery { result });
    assert!(manager.recovery().is_some(), "still offered");
}

#[test]
fn a_recovery_can_be_dismissed() {
    let mac = crash(&old());
    mac.world().set(&fixed("198.51.100.9/24", None));
    let mut manager = mac.open();
    assert_eq!(manager.recovery().unwrap().current, CurrentState::Other);
    // Restored by hand, so there is nothing left to write.
    mac.world().set(&old());
    assert_eq!(manager.recovery().unwrap().current, CurrentState::Original);
    assert_eq!(manager.plan_recovery(), Err(ChangeError::NoChange));
    manager.dismiss_recovery().unwrap();
    assert!(manager.recovery().is_none());
    assert_eq!(mac.writes(), [new()]);
    assert_eq!(mac.saved()["change"]["state"], "DISMISSED");
    manager.plan(&request()).unwrap();
}

#[test]
fn a_result_that_cannot_be_stored_is_still_reported() {
    let mac = Mac::new(&old());
    let dir = mac.world().dir.clone();
    let mut manager = AdapterManager::open(BlockedAfterWrite(mac), &dir).unwrap();
    let plan = manager.plan(&request()).unwrap();
    let report = manager.apply(&plan.token, true).unwrap();
    assert_eq!(report.outcome, ChangeOutcome::StaticInUse);
    assert!(matches!(
        report.record_error,
        Some(StorageError::StorageFailed { .. })
    ));
    assert_eq!(manager.recovery().unwrap().current, CurrentState::Desired);
}

/// Makes the record file irreplaceable with the first write.
struct BlockedAfterWrite(Mac);

impl AdapterSystem for BlockedAfterWrite {
    fn now(&self) -> Duration {
        self.0.now()
    }
    fn wait(&mut self, time: Duration) {
        self.0.wait(time);
    }
    fn observe(&mut self) -> Result<Observation, InventoryError> {
        self.0.observe()
    }
    fn authorize(&mut self) -> Result<(), Refusal> {
        self.0.authorize()
    }
    fn release(&mut self) {
        self.0.release();
    }
    fn write(
        &mut self,
        adapter: &AdapterIdentity,
        settings: &Ipv4Settings,
    ) -> Result<(), WriteError> {
        let dir = self.0.world().dir.clone();
        fs::create_dir(dir.join("adapter-change.json.tmp")).unwrap();
        self.0.write(adapter, settings)
    }
}

fn reopen(mac: &Mac, content: &str) -> Result<AdapterManager<Mac>, StorageError> {
    let dir = mac.world().dir.clone();
    fs::write(dir.join("adapter-change.json"), content).unwrap();
    AdapterManager::open(mac.clone(), &dir)
}

#[test]
fn a_record_is_checked_before_it_is_trusted() {
    let mac = crash(&old());
    let good = fs::read_to_string(mac.world().dir.join("adapter-change.json")).unwrap();
    assert!(reopen(&mac, &good).unwrap().recovery().is_some());

    let bad_address = good.replace("192.0.2.10/24", "192.0.2.255/24");
    let extra = good.replacen("\"state\"", "\"command\": \"x\", \"state\"", 1);
    assert!(bad_address != good && extra != good);
    let cut = &good[..good.len() / 2];
    for (index, content) in ["", cut, &bad_address, &extra].into_iter().enumerate() {
        let mut manager = reopen(&mac, content).unwrap();
        assert!(manager.recovery().is_none());
        let kept: &Path = manager.damaged_record().unwrap();
        let name = format!("adapter-change.damaged-{}.json", index + 1);
        assert!(kept.ends_with(name));
        assert_eq!(fs::read_to_string(kept).unwrap(), content);
    }
    let newer = good.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2");
    assert_eq!(
        reopen(&mac, &newer).err(),
        Some(StorageError::UnsupportedVersion { found: 2 })
    );
    assert_eq!(mac.writes(), [new()]);
}

#[test]
fn a_second_instance_cannot_change_adapters() {
    let mac = Mac::new(&old());
    let manager = mac.open();
    let dir = mac.world().dir.clone();
    let second = AdapterManager::open(mac.clone(), &dir);
    assert_eq!(second.err(), Some(StorageError::StoreInUse));
    drop(manager);
    mac.open();
}

#[test]
fn results_serialize_with_stable_names() {
    let rollback = Restoration::Unknown {
        cause: Failure::AdapterLost,
    };
    let report = ChangeReport {
        transaction_id: "00".into(),
        outcome: failed(IO_ERROR, rollback),
        observed: None,
        record_error: Some(StorageError::StorageFull),
    };
    assert_eq!(
        serde_json::to_value(report).unwrap(),
        json!({
            "transactionId": "00",
            "outcome": "FAILED",
            "cause": { "code": "WRITE_FAILED", "osError": 5 },
            "rollback": { "status": "UNKNOWN", "cause": { "code": "ADAPTER_LOST" } },
            "observed": null,
            "recordError": { "code": "STORAGE_FULL" }
        })
    );
    assert_eq!(
        serde_json::to_value(ChangeError::Refused {
            reason: Refusal::PermissionDenied
        })
        .unwrap(),
        json!({ "code": "REFUSED", "reason": "PERMISSION_DENIED" })
    );
}

#[test]
fn the_permission_is_given_back_after_every_change() {
    let refused = |world: &mut World| world.authorization = Err(Refusal::PermissionDenied);
    let stale = |world: &mut World| world.during_authorization = Some(World::unplug);
    type Case<'a> = (&'a dyn Fn(&mut World), usize);
    let cases: [Case; 4] = [
        (&|_| {}, 1),
        (&refused, 0),
        (&stale, 0),
        // With a rollback.
        (&|world| world.script = [Write::NeverUsed].into(), 2),
    ];
    for (index, (prepare, writes)) in cases.into_iter().enumerate() {
        let mac = Mac::new(&old());
        prepare(&mut mac.world());
        let mut manager = mac.open();
        let plan = manager.plan(&request()).unwrap();
        let _ = manager.apply(&plan.token, true);
        assert_eq!(mac.writes().len(), writes, "case {index}");
        assert!(!mac.world().authorized, "case {index}");
        assert_eq!(mac.world().releases, 1, "case {index}");
    }
}

#[test]
fn a_client_id_that_could_not_be_written_back_is_refused() {
    for id in ["", "a\nb", &"a".repeat(255)] {
        let client_id = Some(id.to_owned());
        let result = plan_with(&Ipv4Settings::Dhcp { client_id }, &request(), |_| {});
        assert_eq!(result, Err(ChangeError::UnsupportedSettings));
    }
}
