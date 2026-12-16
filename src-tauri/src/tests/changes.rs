//! Adapter changes through the real commands, against a simulated Mac. Captures are real
//! and listen on 127.0.0.1.

use std::fs;
use std::net::{Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use trace_net::change::{
    AdapterIdentity, AdapterManager, AdapterSystem, Ipv4Settings, Observation, Refusal,
    ServiceDetails, WriteError,
};
use trace_net::inventory::{
    Adapter, AdapterKind, InventoryError, Ipv4Assignment, Ipv4Method, LinkState, NetworkService,
    NicInventory,
};
use trace_net::secondary::{NewService, OwnedService, SecondarySystem};

use super::{TempDir, TestApp};

/// Has one Ethernet adapter. It is called lo0, so that a capture on loopback uses it.
#[derive(Clone)]
pub struct FakeMac(Arc<Mutex<World>>);

struct World {
    now: Duration,
    address: Ipv4Addr,
    authorization: Result<(), Refusal>,
    /// Reports success, but the settings are never used.
    broken: bool,
    /// The permission has not been given back.
    permitted: bool,
    writes: Vec<Ipv4Settings>,
    /// Address of the service that TRACE added.
    secondary: Option<Ipv4Addr>,
    /// Runs at each write.
    probe: Option<Box<dyn FnMut() + Send>>,
}

impl Default for FakeMac {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(World {
            now: Duration::ZERO,
            address: OLD,
            authorization: Ok(()),
            broken: false,
            permitted: false,
            writes: Vec::new(),
            secondary: None,
            probe: None,
        })))
    }
}

const OLD: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 10);

impl FakeMac {
    /// Runs at each write from now on.
    pub fn on_write(&self, probe: impl FnMut() + Send + 'static) {
        self.0.lock().unwrap().probe = Some(Box::new(probe));
    }
}

impl AdapterSystem for FakeMac {
    fn now(&self) -> Duration {
        self.0.lock().unwrap().now
    }

    fn wait(&mut self, time: Duration) {
        self.0.lock().unwrap().now += time;
    }

    fn observe(&mut self) -> Result<Observation, InventoryError> {
        let assigned = |address| {
            vec![Ipv4Assignment {
                address,
                prefix: Some(24),
            }]
        };
        let world = self.0.lock().unwrap();
        let in_use = if world.broken { OLD } else { world.address };
        let service = |id: &str, address| NetworkService {
            id: id.into(),
            name: Some("Stage LAN".into()),
            enabled: true,
            ipv4_method: Ipv4Method::Static,
            static_ipv4: assigned(address),
            static_router: None,
        };
        let details = |id: &str| ServiceDetails {
            service_id: id.into(),
            dhcp_client_id: None,
            dhcp_lease: Some(false),
            unsupported: Vec::new(),
        };
        let mut services = vec![service("SERVICE", world.address)];
        let mut ipv4 = assigned(in_use);
        if let Some(address) = world.secondary {
            services.push(service("SECONDARY", address));
            ipv4.extend(assigned(address));
        }
        let adapter = Adapter {
            bsd_name: Some("lo0".into()),
            present: true,
            hardware_name: None,
            kind: AdapterKind::Ethernet,
            mac: None,
            hardware_mac: None,
            link: LinkState::Up,
            speed_bps: None,
            ipv4,
            gateway: None,
            default_route: false,
            fingerprint: Some("ethernet/02:00:00:00:00:01".into()),
            services,
        };
        Ok(Observation {
            inventory: NicInventory {
                adapters: vec![adapter],
            },
            routes: Vec::new(),
            services: vec![details("SERVICE"), details("SECONDARY")],
            remote_session: None,
            name_servers: None,
        })
    }

    fn authorize(&mut self) -> Result<(), Refusal> {
        let mut world = self.0.lock().unwrap();
        world.permitted = world.authorization.is_ok();
        world.authorization
    }

    fn release(&mut self) {
        self.0.lock().unwrap().permitted = false;
    }

    fn write(&mut self, _: &AdapterIdentity, settings: &Ipv4Settings) -> Result<(), WriteError> {
        let mut world = self.0.lock().unwrap();
        if let Some(probe) = &mut world.probe {
            probe();
        }
        assert!(world.permitted);
        world.writes.push(settings.clone());
        let Ipv4Settings::Static { address, .. } = settings else {
            panic!("no test asks for DHCP");
        };
        world.address = address.address();
        Ok(())
    }
}

impl SecondarySystem for FakeMac {
    fn add_service(
        &mut self,
        _: &AdapterIdentity,
        service: &NewService,
        own: &mut dyn FnMut(&str) -> bool,
    ) -> Result<(), WriteError> {
        let mut world = self.0.lock().unwrap();
        assert!(world.permitted);
        assert!(own("SECONDARY"));
        world.secondary = Some(service.address.address());
        Ok(())
    }

    fn remove_service(&mut self, owned: &OwnedService) -> Result<(), WriteError> {
        let mut world = self.0.lock().unwrap();
        assert!(world.permitted);
        assert_eq!(owned.service_id, "SECONDARY");
        if let Some(probe) = &mut world.probe {
            probe();
        }
        world.secondary = None;
        Ok(())
    }
}

impl TestApp {
    pub fn writes(&self) -> usize {
        self.mac.0.lock().unwrap().writes.len()
    }

    pub fn plan(&self, address: &str) -> Result<Value, Value> {
        let settings = json!({ "method": "STATIC", "address": address, "router": null });
        let request = json!({ "interface": "lo0", "settings": settings });
        self.call("plan_change", json!({ "request": request }))
    }

    pub fn apply(&self, plan: &Value) -> Result<Value, Value> {
        let args = json!({ "token": plan["token"], "defaultRouteApproved": false });
        self.call("apply_change", args)
    }

    /// The batches so far, all acknowledged.
    pub fn take_batches(&self) -> Vec<Value> {
        let batches: Vec<_> = self.batches.try_iter().collect();
        for batch in &batches {
            self.ack(batch);
        }
        batches
    }

    pub fn batch_with(&self, wanted: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..50 {
            let batch = self.batch();
            self.ack(&batch);
            if wanted(&batch) {
                return batch;
            }
        }
        panic!("no such batch");
    }
}

#[test]
fn a_change_needs_a_plan_and_works_once() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let nothing = json!({ "recovery": null, "lastChange": null, "damagedRecord": null });
    assert_eq!(app.call("change_state", json!({})), Ok(nothing));
    let required = Err(json!({ "code": "PLAN_REQUIRED" }));
    assert_eq!(app.apply(&json!({ "token": "" })), required);

    let plan = app.plan("10.20.0.5/24").unwrap();
    assert_eq!(plan["kind"], "CHANGE");
    assert_eq!(
        plan["warnings"],
        json!([{ "code": "REMOTE_SESSION_UNKNOWN" }])
    );
    assert_eq!(app.writes(), 0);
    let report = app.apply(&plan).unwrap();
    assert_eq!(report["outcome"], "STATIC_IN_USE");
    assert!(!app.mac.0.lock().unwrap().permitted);
    assert_eq!(report["observed"]["addresses"][0]["address"], "10.20.0.5");
    assert_eq!(app.apply(&plan), required);
    assert_eq!(app.writes(), 1);

    let state = app.call("change_state", json!({})).unwrap();
    assert_eq!(state["lastChange"]["original"]["address"], "192.0.2.10/24");
    assert_eq!(state["recovery"], Value::Null);
}

/// The UI disables its button, but the decision is made here.
#[test]
fn an_effect_on_the_default_route_needs_its_own_approval() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let settings = json!({ "method": "STATIC", "address": "10.20.0.5/24", "router": "10.20.0.1" });
    let request = json!({ "interface": "lo0", "settings": settings });
    let plan = app
        .call("plan_change", json!({ "request": request }))
        .unwrap();
    assert_eq!(plan["defaultRoute"], "MAY_BE_ADDED");
    assert_eq!(
        app.apply(&plan),
        Err(json!({ "code": "DEFAULT_ROUTE_APPROVAL_REQUIRED" }))
    );
    assert_eq!(app.writes(), 0);
    let args = json!({ "token": plan["token"], "defaultRouteApproved": true });
    app.call("apply_change", args).unwrap();
    assert!(app.writes() > 0);
}

#[test]
fn a_failed_change_waits_for_the_decision_of_the_user() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let nothing = Err(json!({ "code": "NOTHING_TO_RECOVER" }));
    assert_eq!(app.call("plan_recovery", json!({})), nothing);
    assert_eq!(app.call("dismiss_recovery", json!({})), nothing);

    // The record of an app that died right after the write.
    let dir = TempDir::new();
    let request = json!({
        "interface": "lo0", "settings": { "method": "STATIC", "address": "10.20.0.5/24" }
    });
    let mut manager = AdapterManager::open(FakeMac::default(), &dir.0).unwrap();
    let plan = manager
        .plan(&serde_json::from_value(request).unwrap())
        .unwrap();
    manager.apply(&plan.token, false).unwrap();
    drop(manager);
    let file = dir.0.join("adapter-change.json");
    let applied = fs::read_to_string(&file).unwrap();
    fs::write(&file, applied.replace("APPLIED", "PENDING")).unwrap();

    let app = TestApp::with_profiles(&dir.0);
    app.mac.0.lock().unwrap().address = [10, 20, 0, 5].into();
    let state = app.call("change_state", json!({})).unwrap();
    assert_eq!(state["recovery"]["current"], "DESIRED");
    assert_eq!(
        app.plan("10.21.0.5/24"),
        Err(json!({ "code": "RECOVERY_PENDING" }))
    );
    let plan = app.call("plan_recovery", json!({})).unwrap();
    assert_eq!(plan["kind"], "RECOVERY");
    assert_eq!(app.writes(), 0);
    let report = app.apply(&plan).unwrap();
    assert_eq!(report["outcome"], "RECOVERY");
    assert_eq!(report["result"]["status"], "VERIFIED");
}

#[test]
fn without_a_usable_record_no_change_is_possible() {
    let dir = TempDir::new();
    let other_instance = AdapterManager::open(FakeMac::default(), &dir.0).unwrap();
    let app = TestApp::with_profiles(&dir.0);
    let reason = json!({ "code": "STORE_IN_USE" });
    let unavailable = Err(json!({ "code": "RECORD_UNAVAILABLE", "reason": reason }));
    assert_eq!(app.plan("10.20.0.5/24"), unavailable);
    drop(other_instance);
    assert!(app.plan("10.20.0.5/24").is_ok());
}

/// Nothing but an IPv4 address, a prefix and a router gets past the command.
#[test]
fn no_text_from_the_ui_reaches_the_write() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    for text in [
        "10.20.0.5/24; id",
        "10.20.0.5/24 -setdhcp",
        "$(id)",
        "10.20.0.5/24\n10.20.0.6/24",
        "../../etc",
        "",
    ] {
        let error = app.plan(text).unwrap_err();
        assert_eq!(error["code"], "INVALID_ADDRESS", "{text}");
    }
    let good = json!({ "method": "STATIC", "address": "10.20.0.5/24", "router": null });
    for (key, value) in [
        ("router", json!("10.20.0.1; id")),
        ("router", json!("`id`")),
        ("clientId", json!("id")),
        ("dns", json!("10.20.0.1")),
        ("argv", json!(["id"])),
    ] {
        let mut settings = good.clone();
        settings[key] = value;
        let request = json!({ "interface": "lo0", "settings": settings });
        assert!(
            app.call("plan_change", json!({ "request": request }))
                .is_err(),
            "{settings}"
        );
    }
    for settings in [
        json!({ "method": "DHCP", "clientId": "id" }),
        json!({ "method": "EXEC" }),
        json!("DHCP"),
    ] {
        let request = json!({ "interface": "lo0", "settings": settings });
        let error = app
            .call("plan_change", json!({ "request": request }))
            .unwrap_err();
        assert!(error.as_str().unwrap().starts_with("invalid args"));
    }
    for interface in ["lo0; id", "-a", "SERVICE", ""] {
        let request = json!({ "interface": interface, "settings": good });
        assert_eq!(
            app.call("plan_change", json!({ "request": request })),
            Err(json!({ "code": "ADAPTER_NOT_FOUND" }))
        );
    }
    // The confirmation carries no settings at all.
    app.plan("10.20.0.5/24").unwrap();
    let swapped = json!({ "token": "0", "defaultRouteApproved": true, "settings": good });
    assert_eq!(
        app.call("apply_change", swapped),
        Err(json!({ "code": "PLAN_REQUIRED" }))
    );
    assert_eq!(app.writes(), 0);
}

pub fn source_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            source_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

#[test]
fn the_app_starts_no_program_and_has_one_place_that_writes_settings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for dir in [
        "crates/trace-core/src",
        "crates/trace-net/src",
        "crates/trace-capture/src",
        "src-tauri/src",
    ] {
        source_files(&root.join(dir), &mut files);
    }
    files.retain(|file| !file.components().any(|part| part.as_os_str() == "tests"));
    assert!(files.len() > 15);

    let uses = |word: &str| -> Vec<_> {
        files
            .iter()
            .filter(|file| fs::read_to_string(file).unwrap().contains(word))
            .map(|file| file.file_name().unwrap().to_str().unwrap())
            .collect()
    };
    for word in [
        "std::process::Command",
        "process::{",
        "Command::new",
        "posix_spawn",
        "execv",
        "fork(",
        "libc::system",
        "popen",
        "AuthorizationExecuteWithPrivileges",
        "networksetup",
        "setuid",
        "SIOCAIFADDR",
        "RTM_ADD",
        "RTM_DELETE",
    ] {
        assert!(uses(word).is_empty(), "{word}: {:?}", uses(word));
    }
    for word in [
        "SCPreferencesCommitChanges",
        "SCPreferencesApplyChanges",
        "SCNetworkProtocolSetConfiguration",
        "SCNetworkServiceCreate",
        "SCNetworkServiceRemove",
        "SCNetworkSetAddService",
        "SCNetworkSetSetServiceOrder",
        "AuthorizationCreate",
    ] {
        assert_eq!(uses(word), ["system.rs"], "{word}");
    }
}

fn udp(port: u16, interface: Value) -> Value {
    json!({
        "provider": "DIRECT_UDP", "address": "127.0.0.1", "port": port, "interface": interface
    })
}

/// A loopback port that was free a moment ago.
pub fn free_port() -> u16 {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.local_addr().unwrap().port()
}

#[test]
fn a_capture_on_the_adapter_is_held_during_the_write_and_goes_on_with_a_gap() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let port = free_port();
    let id = app.start(udp(port, json!("lo0"))).unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    for _ in 0..3 {
        sender.send_to(b"before", ("127.0.0.1", port)).unwrap();
    }
    app.batch_with(|batch| batch["stats"]["receivedPackets"] == 3);

    let released = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&released);
    app.mac.0.lock().unwrap().probe = Some(Box::new(move || {
        // Free for anybody while the settings change.
        seen.lock()
            .unwrap()
            .push(UdpSocket::bind(("127.0.0.1", port)).is_ok());
        std::thread::sleep(Duration::from_millis(250));
    }));
    let plan = app.plan("10.20.0.5/24").unwrap();
    assert!(
        app.take_batches()
            .iter()
            .all(|batch| batch["gaps"] == json!([])),
        "a plan holds nothing"
    );
    app.apply(&plan).unwrap();
    assert_eq!(*released.lock().unwrap(), [true]);

    let held = app.batch_with(|batch| batch["stats"]["state"] == "PAUSED");
    assert_eq!(held["gaps"][0]["toMs"], Value::Null);
    let resumed =
        app.batch_with(|batch| batch["stats"]["state"] == "RUNNING" && batch["gaps"] != json!([]));
    let gap = &resumed["gaps"][0];
    let length = gap["toMs"].as_f64().unwrap() - gap["fromMs"].as_f64().unwrap();
    assert!((250.0..5000.0).contains(&length), "{length}");

    sender.send_to(b"after", ("127.0.0.1", port)).unwrap();
    let after = app.batch_with(|batch| batch["stats"]["receivedPackets"] == 4);
    assert_eq!(after["stats"]["sessionId"], id);
    assert_eq!(after["packets"][0]["seq"], 4);
    assert!(after["packets"][0]["atMs"].as_f64() > gap["toMs"].as_f64());
    assert_eq!(after["gaps"].as_array().unwrap().len(), 1);
}

#[test]
fn a_rollback_is_part_of_the_same_gap() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    app.mac.0.lock().unwrap().broken = true;
    app.start(udp(free_port(), json!("lo0"))).unwrap();
    let plan = app.plan("10.20.0.5/24").unwrap();
    let report = app.apply(&plan).unwrap();
    assert_eq!(report["outcome"], "FAILED");
    assert_eq!(report["rollback"]["status"], "VERIFIED");
    assert_eq!(app.writes(), 2);
    let after = app.batch_with(|batch| !batch["gaps"][0]["toMs"].is_null());
    assert_eq!(after["gaps"].as_array().unwrap().len(), 1);
}

#[test]
fn other_captures_and_refused_changes_make_no_gap() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    // Listens on 127.0.0.1 without naming the adapter, so no other adapter can reach it.
    app.start(udp(free_port(), Value::Null)).unwrap();
    let plan = app.plan("10.20.0.5/24").unwrap();
    app.apply(&plan).unwrap();

    app.start(udp(free_port(), json!("lo0"))).unwrap();
    app.mac.0.lock().unwrap().authorization = Err(Refusal::PermissionDenied);
    let plan = app.plan("10.20.0.6/24").unwrap();
    assert_eq!(
        app.apply(&plan),
        Err(json!({ "code": "REFUSED", "reason": "PERMISSION_DENIED" }))
    );
    std::thread::sleep(Duration::from_millis(250));
    let batches = app.take_batches();
    assert!(batches.len() >= 4);
    assert!(batches.iter().all(|batch| batch["gaps"] == json!([])));
    assert_eq!(app.writes(), 1);
}

#[test]
fn a_capture_that_cannot_open_its_port_again_says_why() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let port = free_port();
    app.start(udp(port, json!("lo0"))).unwrap();
    let taken = Arc::new(Mutex::new(None));
    let keep = Arc::clone(&taken);
    app.mac.0.lock().unwrap().probe = Some(Box::new(move || {
        *keep.lock().unwrap() = Some(UdpSocket::bind(("127.0.0.1", port)).unwrap());
    }));
    let plan = app.plan("10.20.0.5/24").unwrap();
    app.apply(&plan).unwrap();
    let last = app.batch_with(|batch| batch["last"] == true);
    assert_eq!(last["stats"]["state"], "FAILED");
    assert_eq!(last["stats"]["error"]["reason"], "ADDRESS_IN_USE");
    assert_eq!(last["gaps"][0]["toMs"], Value::Null, "it never went on");
}

#[test]
fn a_held_capture_can_be_stopped() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let id = app.start(udp(free_port(), json!("lo0"))).unwrap();
    app.sessions().hold("lo0");
    app.batch_with(|batch| batch["stats"]["state"] == "PAUSED");
    let stats = app
        .call("stop_capture", json!({ "sessionId": id }))
        .unwrap();
    assert_eq!(stats["state"], "STOPPED");
    app.sessions().hold("lo0");
    app.sessions().resume();
}

#[test]
fn a_hold_right_after_the_last_one_does_not_wait_forever() {
    let app = TestApp::new();
    app.start(udp(free_port(), json!("lo0"))).unwrap();
    let sessions = app.sessions();
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        sessions.hold("lo0");
        for _ in 0..20 {
            // The capture has no time to go on in between.
            sessions.resume();
            sessions.hold("lo0");
        }
        sessions.resume();
        done.send(()).unwrap();
    });
    let ended = ended.recv_timeout(Duration::from_secs(10));
    // Not through a panic while the sessions are locked: the end of the app would wait too.
    if ended.is_err() {
        eprintln!("the hold never ended");
        std::process::exit(1);
    }
    app.batch_with(|batch| batch["stats"]["state"] == "RUNNING" && batch["gaps"] != json!([]));
}

impl TestApp {
    pub fn plan_secondary(&self, address: &str) -> Result<Value, Value> {
        let request = json!({ "interface": "lo0", "address": address, "target": null });
        self.call("plan_secondary", json!({ "request": request }))
    }

    pub fn apply_secondary(&self, plan: &Value) -> Result<Value, Value> {
        self.call("apply_secondary", json!({ "token": plan["token"] }))
    }

    fn secondary(&self) -> Option<Ipv4Addr> {
        self.mac.0.lock().unwrap().secondary
    }

    /// A new app on the same Mac with the same records. They are copied, because the
    /// dropped test app does not close its files as a process does.
    fn after_restart(self, dir: &TempDir) -> (Self, TempDir) {
        let copy = TempDir::new();
        for name in ["adapter-change.json", "secondary-address.json"] {
            let file = dir.0.join(name);
            if file.exists() {
                fs::copy(file, copy.0.join(name)).unwrap();
            }
        }
        (Self::with_mac(&copy.0, self.mac.clone()), copy)
    }
}

#[test]
fn a_secondary_address_waits_for_a_confirmed_change_and_survives_a_restart() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    assert_eq!(
        app.call("secondary_state", json!({})),
        Ok(json!({
            "record": null, "ownership": null, "damagedRecord": null, "writeVerified": false
        }))
    );
    let plan = app.plan_secondary("2.0.0.53/24").unwrap();
    let locked = Err(json!({ "code": "WRITE_LOCKED" }));
    assert_eq!(app.apply_secondary(&plan), locked);
    assert_eq!(app.secondary(), None);

    // A change that did not work proves nothing.
    app.mac.0.lock().unwrap().broken = true;
    let failed = app.plan("10.20.0.5/24").unwrap();
    assert_eq!(app.apply(&failed).unwrap()["outcome"], "FAILED");
    let plan = app.plan_secondary("2.0.0.53/24").unwrap();
    assert_eq!(app.apply_secondary(&plan), locked);
    app.mac.0.lock().unwrap().broken = false;

    let change = app.plan("10.20.0.5/24").unwrap();
    app.apply(&change).unwrap();
    let state = app.call("secondary_state", json!({})).unwrap();
    assert_eq!(state["writeVerified"], true);
    let plan = app.plan_secondary("2.0.0.53/24").unwrap();
    assert_eq!(app.apply_secondary(&plan).unwrap()["outcome"], "ADDED");
    assert_eq!(app.secondary(), Some([2, 0, 0, 53].into()));
    let ambiguous = Err(json!({ "code": "AMBIGUOUS_SERVICE", "enabled": 2 }));
    assert_eq!(app.plan("10.20.0.6/24"), ambiguous);

    let (app, _dir) = app.after_restart(&dir);
    let state = app.call("secondary_state", json!({})).unwrap();
    assert_eq!(state["ownership"], "IN_USE");
    let owned = Err(json!({ "code": "STILL_OWNED" }));
    assert_eq!(app.call("forget_secondary", json!({})), owned);
    let plan = app.call("plan_secondary_removal", json!({})).unwrap();
    assert_eq!(plan["kind"], "REMOVE");
    let report = app.apply_secondary(&plan).unwrap();
    assert_eq!(report["result"]["status"], "VERIFIED");
    assert_eq!(app.secondary(), None);
    let nothing = Err(json!({ "code": "NOTHING_ADDED" }));
    assert_eq!(app.call("plan_secondary_removal", json!({})), nothing);
}

#[test]
fn no_text_from_the_ui_reaches_a_secondary_service() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    for text in [
        "2.0.0.53",
        "2.0.0.53/24; id",
        "$(id)",
        "",
        "2.0.0.53/24 alias",
    ] {
        let error = app.plan_secondary(text).unwrap_err();
        assert_eq!(error["code"], "INVALID_ADDRESS", "{text}");
    }
    for (key, value) in [
        ("name", "id"),
        ("router", "2.0.0.1"),
        ("serviceId", "SERVICE"),
    ] {
        let mut request = json!({ "interface": "lo0", "address": "2.0.0.53/24" });
        request[key] = value.into();
        let result = app.call("plan_secondary", json!({ "request": request }));
        assert!(
            result
                .unwrap_err()
                .as_str()
                .unwrap()
                .starts_with("invalid args")
        );
    }
    let plan = app.plan_secondary("2.0.0.53/24").unwrap();
    assert_eq!(plan["service"]["name"], "OLKIV TRACE 2.0.0.53");
}

#[test]
fn a_change_to_be_recovered_comes_before_a_secondary_address() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let plan = app.plan("10.20.0.5/24").unwrap();
    app.apply(&plan).unwrap();
    let file = dir.0.join("adapter-change.json");
    let applied = fs::read_to_string(&file).unwrap();
    fs::write(&file, applied.replace("APPLIED", "PENDING")).unwrap();
    let (app, _dir) = app.after_restart(&dir);
    let pending = Err(json!({ "code": "RECOVERY_PENDING" }));
    assert_eq!(app.plan_secondary("2.0.0.53/24"), pending);
}

#[test]
fn a_capture_is_held_while_an_address_is_added_or_removed() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let change = app.plan("10.20.0.5/24").unwrap();
    app.apply(&change).unwrap();
    app.start(udp(free_port(), json!("lo0"))).unwrap();
    let plan = app.plan_secondary("2.0.0.53/24").unwrap();
    app.apply_secondary(&plan).unwrap();
    let after = app.batch_with(|batch| !batch["gaps"][0]["toMs"].is_null());
    assert_eq!(after["gaps"].as_array().unwrap().len(), 1);
    assert_eq!(after["stats"]["state"], "RUNNING");
    let plan = app.call("plan_secondary_removal", json!({})).unwrap();
    app.apply_secondary(&plan).unwrap();
    app.batch_with(|batch| !batch["gaps"][1]["toMs"].is_null());
}
