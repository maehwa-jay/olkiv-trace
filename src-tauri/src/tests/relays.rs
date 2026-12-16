//! The relay through the real commands and a real capture. Everything stays on 127.0.0.1,
//! which the rules of the app refuse, so most tests bring a gate of their own.

use std::fs;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use trace_capture::relay::{MacGate, Outlet, RelayError, RelayGate, RelayPath, RelayRequest};

use super::changes::{FakeMac, free_port, source_files};
use super::{TempDir, TestApp};

/// The vector of `OLKIV_TRACE_Task_16_Addendum.md`.
const CAMERA_7: [u8; 29] = [
    0xD1, 0x07, 0x2D, 0x00, 0x00, 0xE9, 0x40, 0x00, 0x01, 0x20, 0x00, 0x01, 0x34, 0xA0, 0xFF, 0x72,
    0x10, 0x01, 0x77, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1B,
];

/// Allows only 127.0.0.1, and claims that the relay uses this interface.
pub struct LoopbackGate(pub &'static str);

struct Wire(UdpSocket, SocketAddrV4);

impl Outlet for Wire {
    fn local(&self) -> SocketAddrV4 {
        match self.0.local_addr().unwrap() {
            SocketAddr::V4(address) => address,
            SocketAddr::V6(_) => unreachable!(),
        }
    }

    fn send(&mut self, payload: &[u8]) -> io::Result<()> {
        assert!(self.1.ip().is_loopback());
        self.0.send_to(payload, self.1).map(drop)
    }
}

impl RelayGate for LoopbackGate {
    fn now(&self) -> Duration {
        Duration::ZERO
    }

    fn check(&self, listen: SocketAddrV4, request: &RelayRequest) -> Result<RelayPath, RelayError> {
        let port = u16::try_from(request.destination_port).map_err(|_| RelayError::InvalidPort)?;
        Ok(RelayPath {
            listen,
            receive_interface: self.0.into(),
            sender: request.sender.parse().unwrap(),
            interface: self.0.into(),
            source: request.source.parse().unwrap(),
            destination: SocketAddrV4::new(request.destination.parse().unwrap(), port),
        })
    }

    fn open(&self, path: &RelayPath) -> io::Result<Box<dyn Outlet>> {
        // The source can be an address that this Mac does not have.
        let socket = UdpSocket::bind("127.0.0.1:0")?;
        Ok(Box::new(Wire(socket, path.destination)))
    }
}

fn udp(port: u16) -> Value {
    json!({ "provider": "DIRECT_UDP", "address": "127.0.0.1", "port": port, "interface": null })
}

/// A capture, a sender for it, and a device that a relay could send to.
struct Stage {
    app: TestApp,
    id: u64,
    port: u16,
    sender: UdpSocket,
    receiver: UdpSocket,
}

impl Stage {
    fn new(app: TestApp) -> Self {
        let port = free_port();
        let id = app.start(udp(port)).unwrap();
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        Self {
            app,
            id,
            port,
            sender: UdpSocket::bind("127.0.0.1:0").unwrap(),
            receiver,
        }
    }

    fn request(&self, source: &str) -> Value {
        json!({
            "sender": "127.0.0.1",
            "source": source,
            "destination": "127.0.0.1",
            "destinationPort": self.receiver.local_addr().unwrap().port(),
        })
    }

    fn plan(&self, request: &Value) -> Result<Value, Value> {
        let args = json!({ "sessionId": self.id, "request": request });
        self.app.call("plan_relay", args)
    }

    fn start(&self, plan: &Value) -> Result<Value, Value> {
        self.app
            .call("start_relay", json!({ "token": plan["token"] }))
    }

    fn begin(&self, source: &str) -> Value {
        let plan = self.plan(&self.request(source)).unwrap();
        self.start(&plan).unwrap()
    }

    fn send(&self, payload: &[u8]) {
        let target = ("127.0.0.1", self.port);
        self.sender.send_to(payload, target).unwrap();
    }

    fn received(&self) -> (Vec<u8>, u16) {
        let mut buffer = [0; 2048];
        let (length, from) = self.receiver.recv_from(&mut buffer).expect("a datagram");
        (buffer[..length].to_vec(), from.port())
    }

    fn expect_silence(&self) {
        let wait = |time| self.receiver.set_read_timeout(Some(time)).unwrap();
        wait(Duration::from_millis(300));
        assert!(self.receiver.recv_from(&mut [0; 64]).is_err());
        wait(Duration::from_secs(5));
    }

    /// The relay in the next batch that fulfils the condition.
    fn relay_with(&self, wanted: impl Fn(&Value) -> bool) -> Value {
        self.app.batch_with(|batch| wanted(&batch["relay"]))["relay"].take()
    }
}

#[test]
fn a_confirmed_relay_sends_what_the_capture_receives_until_it_is_stopped() {
    let stage = Stage::new(TestApp::new());
    stage.send(b"receive only");
    let batch = stage
        .app
        .batch_with(|batch| batch["stats"]["receivedPackets"] == 1);
    assert_eq!(batch["relay"], Value::Null);

    let plan = stage.plan(&stage.request("127.0.0.1")).unwrap();
    assert_eq!(plan["path"]["listen"], format!("127.0.0.1:{}", stage.port));
    stage.send(b"planned");
    stage.expect_silence();

    let started = stage.start(&plan).unwrap();
    assert_eq!(started["state"], "RUNNING");
    assert_eq!(started["path"], plan["path"]);
    for payload in [b"one".as_slice(), b"", b"three"] {
        stage.send(payload);
        let (got, from) = stage.received();
        assert_eq!(got, payload);
        assert_eq!(from, started["sourcePort"]);
    }
    let relay = stage.relay_with(|relay| relay["sent"] == 3);
    assert_eq!(relay["sentBytes"], 8);
    assert_eq!(stage.start(&plan), Err(json!({ "code": "PLAN_REQUIRED" })));

    let args = json!({ "sessionId": stage.id });
    let stopped = stage.app.call("stop_relay", args.clone()).unwrap();
    assert_eq!(stopped["reason"]["code"], "REQUESTED");
    stage.send(b"after the stop");
    stage.expect_silence();
    let batch = stage
        .app
        .batch_with(|batch| batch["stats"]["receivedPackets"] == 6);
    assert_eq!(batch["relay"], stopped, "the capture goes on");

    stage.begin("127.0.0.1");
    stage.app.call("stop_capture", args.clone()).unwrap();
    let last = stage.app.batch_with(|batch| batch["last"] == true);
    assert_eq!(last["relay"]["reason"]["code"], "CAPTURE_ENDED");
    assert_eq!(stage.app.call("stop_relay", args), Ok(Value::Null));
    let ended = stage.plan(&stage.request("127.0.0.1"));
    assert_eq!(ended, Err(json!({ "code": "NO_CAPTURE" })));
    stage.send(b"after the capture");
    stage.expect_silence();
}

#[test]
fn no_relay_starts_on_its_own() {
    let dir = TempDir::new();
    let stage = Stage::new(TestApp::with_profiles(&dir.0));
    let before = stage.plan(&stage.request("127.0.0.1")).unwrap();
    // A profile is only a record, and the page that knew the plan is gone.
    let mut relay = stage.request("127.0.0.1");
    relay["listen"] = json!("127.0.0.1");
    let input = json!({ "name": "Stage", "ports": [stage.port], "relay": relay });
    let app = &stage.app;
    app.call("create_profile", json!({ "input": input }))
        .unwrap();
    let list = app.call("list_profiles", json!({})).unwrap();
    assert_eq!(list["profiles"][0]["profile"]["relay"], relay);
    stage.send(b"with a saved relay");
    stage.expect_silence();
    stage.begin("127.0.0.1");
    app.sessions().stop_all();
    stage.send(b"after a reload");
    stage.expect_silence();

    // The same capture again, in this app and after a restart.
    for app in [stage.app, TestApp::with_profiles(&TempDir::new().0)] {
        app.take_batches();
        let again = Stage::new(app);
        again.send(b"hello");
        let batch = again
            .app
            .batch_with(|batch| batch["stats"]["receivedPackets"] == 1);
        assert_eq!(batch["relay"], Value::Null);
        assert_eq!(
            again.start(&before),
            Err(json!({ "code": "PLAN_REQUIRED" }))
        );
    }
}

/// With everything that the app had saved. The files are copied, because the dropped test app
/// does not close them as a process does.
#[test]
fn after_a_restart_the_saved_relay_is_there_but_off() {
    let dir = TempDir::new();
    let stage = Stage::new(TestApp::with_profiles(&dir.0));
    let mut relay = stage.request("127.0.0.1");
    relay["listen"] = json!("127.0.0.1");
    let input = json!({ "name": "Stage", "ports": [stage.port], "relay": relay });
    let create = json!({ "input": input });
    stage.app.call("create_profile", create).unwrap();
    let args = json!({ "sessionId": stage.id, "name": "a", "maxBytes": 1_000_000 });
    stage.app.call("start_recording", args).unwrap();
    stage.begin("127.0.0.1");
    stage.send(b"before");
    assert_eq!(stage.received().0, b"before");
    let Stage {
        app,
        port,
        sender,
        receiver,
        ..
    } = stage;
    app.sessions().stop_all();
    let copy = TempDir::new();
    fs::create_dir_all(copy.0.join("recordings")).unwrap();
    for name in [
        "profiles.json",
        "recordings/a.jsonl",
        "recordings/a.jsonl.info",
    ] {
        fs::copy(dir.0.join(name), copy.0.join(name)).unwrap();
    }

    let app = TestApp::with_profiles(&copy.0);
    let list = app.call("list_profiles", json!({})).unwrap();
    assert_eq!(list["profiles"][0]["profile"]["relay"], relay);
    let files = app.call("list_recordings", json!({})).unwrap();
    assert_eq!(files["files"][0]["file"], "a.jsonl");
    let id = app.start(udp(port)).unwrap();
    let stage = Stage {
        app,
        id,
        port,
        sender,
        receiver,
    };
    stage.send(b"after");
    let batch = stage
        .app
        .batch_with(|batch| batch["stats"]["receivedPackets"] == 1);
    assert_eq!(batch["relay"], Value::Null);
    stage.expect_silence();
}

#[test]
fn a_ui_that_hangs_delays_no_send() {
    let stage = Stage::new(TestApp::new());
    stage.begin("127.0.0.1");
    // No batch is acknowledged, so the UI gets no more of them.
    let begun = Instant::now();
    let mut slowest = Duration::ZERO;
    for number in 0.. {
        if begun.elapsed() > Duration::from_secs(1) {
            break;
        }
        let sent = Instant::now();
        stage.send(&u32::to_be_bytes(number));
        assert_eq!(stage.received().0, number.to_be_bytes());
        slowest = slowest.max(sent.elapsed());
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(slowest < Duration::from_millis(250), "{slowest:?}");
    assert_eq!(stage.app.batches.try_iter().count(), 3);
}

#[test]
fn an_adapter_change_ends_the_relays_of_the_adapter_for_good() {
    // The capture does not use the adapter that changes, only its relay does.
    let stage = Stage::new(TestApp::with_gate(LoopbackGate("en9")));
    stage.begin("2.0.0.53");
    let sessions = stage.app.sessions();
    sessions.hold("en8");
    stage.send(b"another adapter");
    assert_eq!(stage.received().0, b"another adapter");
    sessions.resume();

    let plan = stage.plan(&stage.request("2.0.0.53")).unwrap();
    sessions.hold("en9");
    let relay = stage.relay_with(|relay| relay["state"] == "STOPPED");
    assert_eq!(relay["reason"]["code"], "ADAPTER_CHANGE");
    assert_eq!(stage.start(&plan), Err(json!({ "code": "ADAPTER_BUSY" })));
    sessions.resume();
    stage.send(b"after the change");
    stage.expect_silence();
    stage.begin("2.0.0.53");
}

#[test]
fn a_capture_on_the_adapter_goes_on_without_its_relay() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let mut stage = Stage::new(app);
    stage.port = free_port();
    let source = json!({
        "provider": "DIRECT_UDP", "address": "127.0.0.1", "port": stage.port, "interface": "lo0"
    });
    stage.id = stage.app.start(source).unwrap();
    stage.begin("127.0.0.1");
    let change = stage.app.plan("10.20.0.5/24").unwrap();
    stage.app.apply(&change).unwrap();
    stage.app.batch_with(|batch| {
        batch["stats"]["sessionId"] == stage.id
            && batch["gaps"] != json!([])
            && batch["stats"]["state"] == "RUNNING"
            && batch["relay"]["reason"]["code"] == "ADAPTER_CHANGE"
    });
    stage.send(b"after the change");
    stage.expect_silence();
}

#[test]
fn the_relay_ends_before_its_address_is_removed() {
    let dir = TempDir::new();
    // The relay is on another adapter than the change, so only its address ends it.
    let app = TestApp::build(&dir.0, FakeMac::default(), LoopbackGate("en9"));
    let change = app.plan("10.20.0.5/24").unwrap();
    app.apply(&change).unwrap();
    let addition = app.plan_secondary("2.0.0.53/24").unwrap();
    app.apply_secondary(&addition).unwrap();
    let stage = Stage::new(app);
    let source_port = stage.begin("2.0.0.53")["sourcePort"].clone();
    let source_port = source_port.as_u64().unwrap() as u16;

    let released = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&released);
    stage.app.mac.on_write(move || {
        let free = UdpSocket::bind(("127.0.0.1", source_port)).is_ok();
        seen.lock().unwrap().push(free);
    });
    let removal = stage.app.call("plan_secondary_removal", json!({})).unwrap();
    stage.send(b"still on");
    assert_eq!(stage.received().0, b"still on", "a plan stops nothing");
    stage.app.apply_secondary(&removal).unwrap();
    assert_eq!(*released.lock().unwrap(), [true]);
    let relay = stage.relay_with(|relay| relay["state"] == "STOPPED");
    assert_eq!(relay["reason"]["code"], "ADAPTER_CHANGE");

    // The address alone decides, before anything is held.
    stage.begin("2.0.0.53");
    let sessions = stage.app.sessions();
    sessions.stop_senders_on([2, 0, 0, 54].into());
    stage.send(b"another address");
    assert_eq!(stage.received().0, b"another address");
    sessions.stop_senders_on([2, 0, 0, 53].into());
    stage.send(b"after the stop");
    stage.expect_silence();
}

#[test]
fn the_app_itself_allows_no_relay_on_loopback() {
    let stage = Stage::new(TestApp::with_gate(MacGate::default()));
    let with = |change: Value| {
        let mut request = json!({
            "sender": "192.0.2.3",
            "source": "192.0.2.53",
            "destination": "192.0.2.5",
            "destinationPort": 20_000,
        });
        for (key, value) in change.as_object().unwrap() {
            request[key] = value.clone();
        }
        stage.plan(&request)
    };
    let unsuitable = json!({ "code": "ADAPTER_UNSUITABLE", "interface": "lo0", "kind": "VIRTUAL" });
    assert_eq!(with(json!({})), Err(unsuitable.clone()));
    assert_eq!(with(json!({ "source": "127.0.0.1" })), Err(unsuitable));
    for (key, field) in [("sender", "SENDER"), ("destination", "DESTINATION")] {
        let refused = json!({ "code": "NOT_UNICAST", "field": field });
        assert_eq!(with(json!({ key: "127.0.0.1" })), Err(refused));
    }
    assert_eq!(
        stage.plan(&stage.request("127.0.0.1")).unwrap_err()["code"],
        "NOT_UNICAST"
    );
    // No field of the request, and no token that the UI makes up, opens another way.
    for key in ["loopback", "allowLoopback", "test", "interface", "listen"] {
        let refused = with(json!({ key: true })).unwrap_err();
        assert!(refused.as_str().unwrap().starts_with("invalid args"));
    }
    assert_eq!(
        stage.start(&json!({ "token": "" })),
        Err(json!({ "code": "PLAN_REQUIRED" }))
    );

    let port = free_port();
    let everywhere = json!({
        "provider": "DIRECT_UDP", "address": "0.0.0.0", "port": port, "interface": "lo0"
    });
    let id = stage.app.start(everywhere).unwrap();
    let args = json!({ "sessionId": id, "request": stage.request("127.0.0.1") });
    let refused = Err(json!({ "code": "LISTEN_ADDRESS_REQUIRED" }));
    assert_eq!(stage.app.call("plan_relay", args), refused);
}

/// Together with the test above: the gate of the app has no exception, and the app cannot
/// get another gate.
#[test]
fn the_app_has_one_gate_and_one_way_to_send() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files: Vec<PathBuf> = Vec::new();
    for dir in ["crates", "src-tauri/src"] {
        source_files(&root.join(dir), &mut files);
    }
    let of_tests = |file: &PathBuf| {
        let mut parts = file.strip_prefix(&root).unwrap().components();
        parts.any(|part| part.as_os_str() == "tests" || part.as_os_str() == "tests.rs")
    };
    files.retain(|file| !of_tests(file));
    assert!(files.len() > 30);
    let lines = |word: &str| -> Vec<String> {
        let mut found = Vec::new();
        for file in &files {
            let text = fs::read_to_string(file).unwrap();
            // Tests at the end of a file are not in the app.
            let text = text.split("#[cfg(test)]\nmod tests {").next().unwrap();
            let name = file.file_name().unwrap().to_str().unwrap();
            let lines = text.lines().filter(|line| line.contains(word));
            found.extend(lines.map(|line| format!("{name}: {}", line.trim())));
        }
        found
    };
    assert_eq!(
        lines("RelayGate for "),
        ["gate.rs: impl RelayGate for MacGate {"]
    );
    assert_eq!(
        lines("Relays::new("),
        ["main.rs: app.manage(Relays::new(MacGate::default()));"]
    );
    assert_eq!(
        lines("RelayDesk::new("),
        ["commands.rs: Self(Mutex::new(RelayDesk::new(gate)))"]
    );
    assert_eq!(
        lines("Outlet for "),
        ["gate.rs: impl Outlet for UdpOutlet {"]
    );
    assert_eq!(lines("UdpOutlet::open(").len(), 1);
    // The relay and the ping are all that sends to a network.
    let senders = lines(".send_to(");
    assert_eq!(senders.len(), 2, "{senders:?}");
    assert!(senders.iter().any(|line| line.starts_with("icmp.rs")));
    // Nothing in the rules depends on how the app was built or started.
    for word in ["cfg(", "cfg!", "env!", "env::", "feature"] {
        let in_gate = |line: &String| line.starts_with("gate.rs");
        assert!(!lines(word).iter().any(in_gate), "{word}");
    }
}

#[test]
fn the_holder_of_a_port_is_named() {
    let holder = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = holder.local_addr().unwrap().port();
    let app = TestApp::new();
    let refused = app.start(udp(port)).unwrap_err();
    assert_eq!(refused["reason"], "ADDRESS_IN_USE");
    let owners = app.call("port_owners", json!({ "port": port })).unwrap();
    assert_eq!(owners[0]["pid"], std::process::id());
    assert!(!owners[0]["name"].as_str().unwrap().is_empty());
    holder.send_to(b"alive", ("127.0.0.1", port)).unwrap();
    assert_eq!(
        holder.recv(&mut [0; 8]).unwrap(),
        5,
        "nothing happened to it"
    );
}

#[test]
fn the_addresses_of_the_example_are_allowed_by_no_rule_of_their_own() {
    // They are values of the UI that the user loads, not of the app.
    let text = [
        "crates/trace-capture/src/relay/gate.rs",
        "crates/trace-capture/src/relay.rs",
        "src-tauri/src/commands.rs",
        "src-tauri/src/main.rs",
    ]
    .map(|file| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        fs::read_to_string(root.join(file)).unwrap()
    })
    .concat();
    for address in [
        [192, 168, 1, 3],
        [192, 168, 1, 77],
        [2, 0, 0, 53],
        [2, 0, 0, 5],
    ] {
        let address = Ipv4Addr::from(address);
        assert!(!text.contains(&address.to_string()), "{address}");
    }
    assert!(!text.contains("20000") && !text.contains("20_000"));
}

/// The numbers that the UI shows are those of the sockets, and an export has them too.
#[test]
fn received_and_sent_datagrams_are_counted_apart_and_exported_with_the_path() {
    let dir = TempDir::new();
    let stage = Stage::new(TestApp::with_profiles(&dir.0));
    let app = &stage.app;
    let record = |name: &str| {
        let args = json!({ "sessionId": stage.id, "name": name, "maxBytes": 1_000_000 });
        app.call("start_recording", args).unwrap()
    };
    record("stage");
    let started = stage.begin("127.0.0.1");
    let valid = CAMERA_7;
    let mut damaged = valid;
    damaged[5] ^= 1;
    for payload in [valid.as_slice(), &damaged, b"other", &valid] {
        stage.send(payload);
        assert_eq!(stage.received().0, payload);
    }
    let batch = app
        .batch_with(|batch| batch["stats"]["receivedPackets"] == 4 && batch["relay"]["sent"] == 4);
    let reception = &batch["metrics"]["reception"];
    assert_eq!(reception["signal"], "VALID_D1");
    assert_eq!(reception["validPackets"], 2);
    assert_eq!(reception["checksumErrors"], 1);
    assert_eq!(reception["otherPackets"], 1);
    assert!(batch["stats"]["lastReceivedUnixMicros"].as_u64().unwrap() > 0);
    let pose = &batch["metrics"]["streams"][0]["pose"];
    for (name, value) in [
        ("cameraId", 7.0),
        ("xMm", 1234.5),
        ("yMm", -567.75),
        ("zMm", 1500.125),
        ("panDeg", 90.0),
        ("tiltDeg", -45.5),
        ("rollDeg", 2.25),
    ] {
        assert_eq!(pose[name].as_f64(), Some(value), "{name}");
    }

    // With the real clock: the position goes although the capture and the relay go on.
    let gone = app.batch_with(|batch| batch["metrics"]["reception"]["signal"] == "UDP_STOPPED");
    assert_eq!(gone["metrics"]["streams"][0]["pose"], Value::Null);
    assert!(
        gone["metrics"]["reception"]["lastPacketAgeMs"]
            .as_f64()
            .unwrap()
            >= 1500.0
    );
    assert_eq!(gone["relay"]["state"], "RUNNING");

    app.call("stop_relay", json!({ "sessionId": stage.id }))
        .unwrap();
    app.batch_with(|batch| batch["relay"]["state"] == "STOPPED");
    app.batch_with(|_| true);
    app.call("stop_recording", json!({ "sessionId": stage.id }))
        .unwrap();
    let export = |file: &str, format: &str| {
        let args = json!({ "file": file, "format": format });
        let exported = app.call("export_recording", args).unwrap();
        let name = exported["file"].as_str().unwrap().to_owned();
        fs::read_to_string(dir.0.join("recordings").join(name)).unwrap()
    };
    let json: Value = serde_json::from_str(&export("stage.jsonl", "JSON")).unwrap();
    let relay = &json["session"]["relay"];
    assert_eq!(relay["path"], started["path"]);
    assert_eq!(relay["sourcePort"], started["sourcePort"]);
    assert_eq!((&relay["sent"], &relay["filtered"]), (&json!(4), &json!(0)));
    assert_eq!(relay["reason"]["code"], "REQUESTED");
    let reception = &json["session"]["metrics"]["reception"];
    assert_eq!(reception["checksumErrors"], 1);

    let csv = export("stage.jsonl", "CSV");
    let rows: Vec<Vec<&str>> = csv.lines().map(|line| line.split(',').collect()).collect();
    assert_eq!(rows.len(), 5);
    let cell = |name: &str| {
        let column = rows[0].iter().position(|heading| *heading == name).unwrap();
        assert!(rows[1..].iter().all(|row| row[column] == rows[1][column]));
        rows[1][column]
    };
    let destination = started["path"]["destination"].as_str().unwrap();
    let listen = format!("127.0.0.1:{}", stage.port);
    let source_port = started["sourcePort"].to_string();
    for (name, value) in [
        ("session_received", "4"),
        ("session_queue_drops", "0"),
        ("session_valid_d1", "2"),
        ("session_checksum_errors", "1"),
        ("session_other_udp", "1"),
        ("relay_state", "STOPPED"),
        ("relay_sender", "127.0.0.1"),
        ("relay_listen", &listen),
        ("relay_source", "127.0.0.1"),
        ("relay_source_port", &source_port),
        ("relay_destination", destination),
        ("relay_local_tx", "4"),
        ("relay_send_errors", "0"),
        ("relay_filtered_senders", "0"),
        ("relay_queue_drops", "0"),
    ] {
        assert_eq!(cell(name), value, "{name}");
    }
}

#[test]
fn a_recording_without_a_relay_says_so_by_leaving_its_cells_empty() {
    let dir = TempDir::new();
    let stage = Stage::new(TestApp::with_profiles(&dir.0));
    let app = &stage.app;
    let args = json!({ "sessionId": stage.id, "name": "a", "maxBytes": 1_000_000 });
    app.call("start_recording", args).unwrap();
    stage.send(&CAMERA_7);
    app.batch_with(|batch| batch["recording"]["records"] == 1);
    app.call("stop_capture", json!({ "sessionId": stage.id }))
        .unwrap();
    for format in ["JSON", "CSV"] {
        let args = json!({ "file": "a.jsonl", "format": format });
        app.call("export_recording", args).unwrap();
    }
    let read = |name: &str| fs::read_to_string(dir.0.join("recordings").join(name)).unwrap();
    let json: Value = serde_json::from_str(&read("a.json")).unwrap();
    assert_eq!(json["session"]["relay"], Value::Null);
    assert_eq!(json["packets"][0]["d1"]["panDeg"], 90.0);
    let csv = read("a.csv");
    let (heading, row) = csv.split_once("\r\n").unwrap();
    assert!(heading.contains(",session_received,") && heading.contains(",relay_state,"));
    assert!(row.ends_with("1B,1,0,1,0,0,,,,,,,,,,\r\n"), "{row}");
}
