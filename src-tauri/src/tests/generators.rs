//! The test generator through the real commands. Every packet stays on 127.0.0.1.

use std::fs;
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use tauri::Manager;
use trace_capture::generator::{GeneratorGate, GeneratorPath, GeneratorRequest};
use trace_capture::relay::{MacGate, Outlet, RelayError};

use super::changes::{FakeMac, free_port, source_files};
use super::relays::LoopbackGate;
use super::{TempDir, TestApp};

/// Claims that the signal leaves through `en9` from `source`, but keeps it on 127.0.0.1.
struct ElsewhereGate;

impl GeneratorGate for ElsewhereGate {
    fn now(&self) -> Duration {
        GeneratorGate::now(&MacGate::default())
    }

    fn check(&self, request: &GeneratorRequest) -> Result<GeneratorPath, RelayError> {
        let port = request.destination_port as u16;
        Ok(GeneratorPath {
            interface: "en9".into(),
            source: request.source.parse().unwrap(),
            destination: SocketAddrV4::new(Ipv4Addr::LOCALHOST, port),
        })
    }

    fn open(&self, path: &GeneratorPath) -> io::Result<Box<dyn Outlet>> {
        let inside = GeneratorPath {
            interface: "lo0".into(),
            source: Ipv4Addr::LOCALHOST,
            destination: path.destination,
        };
        assert!(path.destination.ip().is_loopback());
        GeneratorGate::open(&MacGate::default(), &inside)
    }
}

struct Device(UdpSocket);

impl Device {
    fn new() -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        Self(socket)
    }

    fn port(&self) -> u16 {
        self.0.local_addr().unwrap().port()
    }

    fn received(&self) -> (Vec<u8>, u16) {
        let mut buffer = [0; 2048];
        let (length, from) = self.0.recv_from(&mut buffer).expect("a packet");
        (buffer[..length].to_vec(), from.port())
    }

    /// Takes what has arrived already, then waits for more.
    fn expect_silence(&self) {
        self.0.set_nonblocking(true).unwrap();
        while self.0.recv(&mut [0; 2048]).is_ok() {}
        self.0.set_nonblocking(false).unwrap();
        let wait = |time| self.0.set_read_timeout(Some(time)).unwrap();
        wait(Duration::from_millis(300));
        assert!(self.0.recv(&mut [0; 2048]).is_err());
        wait(Duration::from_secs(5));
    }
}

fn request(source: &str, port: u16) -> Value {
    json!({
        "source": source,
        "destination": "127.0.0.1",
        "destinationPort": port,
        "signal": {
            "cameraId": 7, "panDeg": 90, "tiltDeg": -45.5, "rollDeg": 2.25,
            "xMm": 1234.5, "yMm": -567.75, "zMm": 1500.125, "zoomRaw": 0, "focusRaw": 0,
            "pattern": { "kind": "FIXED" }, "rate": 60, "seconds": 600,
        },
    })
}

/// The 29 bytes that `OLKIV_TRACE_Task_16_Addendum.md` gives for these values.
const PACKET: [u8; 29] = [
    0xD1, 0x07, 0x2D, 0x00, 0x00, 0xE9, 0x40, 0x00, 0x01, 0x20, 0x00, 0x01, 0x34, 0xA0, 0xFF, 0x72,
    0x10, 0x01, 0x77, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1B,
];

impl TestApp {
    fn plan_generator(&self, request: &Value) -> Result<Value, Value> {
        self.call("plan_generator", json!({ "request": request }))
    }

    fn start_generator(&self, plan: &Value) -> Result<Value, Value> {
        self.call("start_generator", json!({ "token": plan["token"] }))
    }

    fn generate(&self, source: &str, port: u16) -> Value {
        let plan = self.plan_generator(&request(source, port)).unwrap();
        self.start_generator(&plan).unwrap()
    }

    fn generator(&self) -> Value {
        self.call("generator_status", json!({})).unwrap()
    }

    /// A Direct UDP capture, and the request for a relay from it to `port`.
    fn relay_to(&self, port: u16) -> (u64, Value) {
        let source = json!({
            "provider": "DIRECT_UDP", "address": "127.0.0.1", "port": free_port(), "interface": null
        });
        let id = self.start(source).unwrap();
        let request = json!({
            "sender": "127.0.0.1", "source": "127.0.0.1",
            "destination": "127.0.0.1", "destinationPort": port,
        });
        (id, json!({ "sessionId": id, "request": request }))
    }
}

fn elsewhere(dir: &Path) -> TestApp {
    let relay_gate = LoopbackGate("lo0");
    TestApp::build_with_generator(dir, FakeMac::default(), relay_gate, ElsewhereGate)
}

fn code(result: Result<Value, Value>) -> String {
    result.unwrap_err()["code"].as_str().unwrap().to_owned()
}

#[test]
fn a_confirmed_signal_is_sent_until_it_is_stopped() {
    let app = TestApp::new();
    let device = Device::new();
    assert_eq!(app.generator(), Value::Null);
    assert_eq!(app.call("stop_generator", json!({})), Ok(Value::Null));
    let plan = app
        .plan_generator(&request("127.0.0.1", device.port()))
        .unwrap();
    assert_eq!(plan["path"]["interface"], "lo0");
    assert_eq!(plan["signal"]["packets"], 36_000);
    device.expect_silence();
    assert_eq!(app.generator(), Value::Null);

    let started = app.start_generator(&plan).unwrap();
    assert_eq!(started["state"], "RUNNING");
    for _ in 0..5 {
        let (payload, port) = device.received();
        assert_eq!(payload, PACKET);
        assert_eq!(port, started["sourcePort"]);
    }
    assert_eq!(code(app.start_generator(&plan)), "PLAN_REQUIRED");
    let second = app
        .plan_generator(&request("127.0.0.1", device.port()))
        .unwrap();
    assert_eq!(code(app.start_generator(&second)), "ALREADY_RUNNING");
    assert!(app.generator()["sent"].as_u64().unwrap() >= 5);

    let stopped = app.call("stop_generator", json!({})).unwrap();
    assert_eq!(stopped["reason"]["code"], "REQUESTED");
    device.expect_silence();
    assert_eq!(app.generator(), stopped);
}

#[test]
fn the_signal_ends_with_its_time() {
    let app = TestApp::new();
    let device = Device::new();
    let mut request = request("127.0.0.1", device.port());
    (request["signal"]["seconds"], request["signal"]["rate"]) = (json!(1), json!(20));
    let plan = app.plan_generator(&request).unwrap();
    app.start_generator(&plan).unwrap();
    for _ in 0..20 {
        device.received();
    }
    device.expect_silence();
    let ended = app.generator();
    assert_eq!(ended["reason"]["code"], "COMPLETED");
    assert_eq!(ended["sent"], 20);
}

#[test]
fn nothing_starts_a_signal_by_itself() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let device = Device::new();
    let request = request("127.0.0.1", device.port());
    let before = app.plan_generator(&request).unwrap();
    app.start_generator(&before).unwrap();
    device.received();

    // As at a reload of the page and at the end of the app.
    let waiting = app.plan_generator(&request).unwrap();
    app.sessions().stop_all();
    device.expect_silence();
    assert_eq!(app.generator(), Value::Null);
    // Also for a start that the old page had asked for at that moment.
    assert_eq!(code(app.start_generator(&waiting)), "PLAN_REQUIRED");

    // A profile holds no signal, and a capture starts none.
    let input = json!({ "name": "Stage", "ports": [device.port()] });
    app.call("create_profile", json!({ "input": input }))
        .unwrap();
    for key in ["generator", "signal", "pattern"] {
        let input = json!({ "name": "Stage", key: request["signal"] });
        let refused = app.call("create_profile", json!({ "input": input }));
        assert!(
            refused
                .unwrap_err()
                .as_str()
                .unwrap()
                .starts_with("invalid")
        );
    }
    app.relay_to(device.port());
    device.expect_silence();

    let after = TestApp::with_profiles(&TempDir::new().0);
    assert_eq!(after.generator(), Value::Null);
    assert_eq!(code(after.start_generator(&waiting)), "PLAN_REQUIRED");
    device.expect_silence();
    let files: Vec<_> = fs::read_dir(&dir.0).unwrap().flatten().collect();
    for file in files.iter().filter(|file| file.path().is_file()) {
        let text = fs::read_to_string(file.path()).unwrap();
        assert!(!text.contains("cameraId\":7") && !text.contains("FIXED"));
    }
}

#[test]
fn a_relay_and_the_generator_never_run_together() {
    let app = TestApp::new();
    let device = Device::new();
    let signal = request("127.0.0.1", device.port());
    let (id, relay) = app.relay_to(device.port());
    let relay_plan = app.call("plan_relay", relay.clone()).unwrap();
    let start_relay = |plan: &Value| app.call("start_relay", json!({ "token": plan["token"] }));
    // Planned before the other one started.
    let signal_plan = app.plan_generator(&signal).unwrap();

    app.start_generator(&signal_plan).unwrap();
    assert_eq!(code(start_relay(&relay_plan)), "GENERATOR_RUNNING");
    assert_eq!(
        code(app.call("plan_relay", relay.clone())),
        "GENERATOR_RUNNING"
    );
    app.call("stop_generator", json!({})).unwrap();

    let signal_plan = app.plan_generator(&signal).unwrap();
    let relay_plan = app.call("plan_relay", relay.clone()).unwrap();
    start_relay(&relay_plan).unwrap();
    assert_eq!(code(app.start_generator(&signal_plan)), "RELAY_RUNNING");
    assert_eq!(code(app.plan_generator(&signal)), "RELAY_RUNNING");
    device.expect_silence();

    app.call("stop_relay", json!({ "sessionId": id })).unwrap();
    app.generate("127.0.0.1", device.port());
    assert_eq!(device.received().0, PACKET);
}

/// Both starts at the same moment, many times: one lock decides.
#[test]
fn of_two_starts_at_once_only_one_succeeds() {
    let app = TestApp::new();
    let device = Device::new();
    let sessions = app.sessions();
    let (id, relay) = app.relay_to(device.port());
    for _ in 0..20 {
        let relay_plan = app.call("plan_relay", relay.clone()).unwrap();
        let signal_plan = app
            .plan_generator(&request("127.0.0.1", device.port()))
            .unwrap();
        let (relayed, generated) = std::thread::scope(|scope| {
            let token = json!({ "token": relay_plan["token"] });
            let window = app.window.clone();
            let relayed = scope.spawn(move || super::call(&window, "start_relay", token));
            let generated = app.start_generator(&signal_plan);
            (relayed.join().unwrap(), generated)
        });
        assert_ne!(relayed.is_ok(), generated.is_ok());
        sessions.stop_relay(id);
        sessions.stop_generator();
    }
}

#[test]
fn an_adapter_change_ends_the_signal_of_the_adapter_for_good() {
    let dir = TempDir::new();
    let app = elsewhere(&dir.0);
    let device = Device::new();
    app.generate("2.0.0.53", device.port());
    let sessions = app.sessions();
    sessions.hold("en8");
    assert_eq!(app.generator()["state"], "RUNNING", "another adapter");
    sessions.resume();

    let waiting = app
        .plan_generator(&request("2.0.0.53", device.port()))
        .unwrap();
    sessions.hold("en9");
    device.expect_silence();
    assert_eq!(app.generator()["reason"]["code"], "ADAPTER_CHANGE");
    assert_eq!(code(app.start_generator(&waiting)), "ADAPTER_BUSY");
    sessions.resume();
    device.expect_silence();

    // The removal of an address ends it before the address goes.
    app.generate("2.0.0.53", device.port());
    sessions.stop_senders_on([2, 0, 0, 54].into());
    assert_eq!(app.generator()["state"], "RUNNING", "another address");
    sessions.stop_senders_on([2, 0, 0, 53].into());
    assert_eq!(app.generator()["reason"]["code"], "ADAPTER_CHANGE");
    device.expect_silence();
}

#[test]
fn the_app_refuses_every_destination_that_is_not_one_direct_device() {
    let app = TestApp::new();
    let with = |changes: &[(&str, Value)]| {
        let mut request = request("127.0.0.1", 20_000);
        for (key, value) in changes {
            request[*key] = value.clone();
        }
        app.plan_generator(&request)
    };
    // TEST-NET-1 is reserved for documentation, so this Mac does not have it.
    for destination in ["255.255.255.255", "224.0.0.1", "127.0.0.2", "0.0.0.0"] {
        let refused = with(&[("destination", json!(destination))]);
        assert_eq!(code(refused), "NOT_UNICAST", "{destination}");
    }
    let foreign = with(&[("destination", json!("192.0.2.5"))]);
    assert_eq!(code(foreign), "ADAPTER_UNSUITABLE");
    let source = ("source", json!("192.0.2.53"));
    let foreign = with(&[source.clone(), ("destination", json!("192.0.2.5"))]);
    assert_eq!(code(foreign), "ADDRESS_NOT_LOCAL");
    assert_eq!(code(with(&[source])), "NOT_UNICAST");
    assert_eq!(code(with(&[("destination", json!(""))])), "INVALID_ADDRESS");
    for key in ["payloadHex", "packets", "ttl", "interface", "broadcast"] {
        let refused = with(&[(key, json!(true))]).unwrap_err();
        assert!(refused.as_str().unwrap().starts_with("invalid args"));
    }
    let mut fast = request("127.0.0.1", 20_000);
    fast["signal"]["rate"] = json!(120.5);
    assert_eq!(code(app.plan_generator(&fast)), "INVALID_RATE");
    let mut long = request("127.0.0.1", 20_000);
    long["signal"]["seconds"] = json!(601);
    assert_eq!(code(app.plan_generator(&long)), "INVALID_DURATION");
}

/// The gate of the app is the only one, and a received packet cannot reach the generator.
#[test]
fn the_generator_has_one_gate_and_no_way_to_received_packets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for dir in ["crates", "src-tauri/src"] {
        source_files(&root.join(dir), &mut files);
    }
    files.retain(|file| {
        let mut parts = file.strip_prefix(&root).unwrap().components();
        !parts.any(|part| part.as_os_str() == "tests" || part.as_os_str() == "tests.rs")
    });
    let lines = |word: &str| -> Vec<String> {
        let texts = files.iter().map(|file| fs::read_to_string(file).unwrap());
        let lines = texts.flat_map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>());
        let found = lines.filter(|line| line.contains(word));
        found.map(|line| line.trim().to_owned()).collect()
    };
    assert_eq!(
        lines("GeneratorGate for "),
        ["impl GeneratorGate for MacGate {"]
    );
    assert_eq!(
        lines("Generators::new("),
        ["app.manage(Generators::new(MacGate::default()));"]
    );
    assert_eq!(lines("Generator::start(").len(), 1);

    let generator = root.join("crates/trace-capture/src/generator.rs");
    let generator = fs::read_to_string(generator).unwrap();
    let code = generator
        .lines()
        .filter(|line| !line.trim().starts_with("//"));
    let code: String = code.collect::<Vec<_>>().join("\n");
    for word in [
        "Packet", "Arrival", "Source", "pcap", "record", "export", "Folder", "fs::", "cfg!",
        "env!", "env::", "feature",
    ] {
        let words = |line: &str| {
            line.split(|c: char| !c.is_alphanumeric() && c != '_' && c != ':' && c != '!')
                .any(|part| part == word || (word.contains(':') && part.contains(word)))
        };
        assert!(!code.lines().any(words), "{word}");
    }
}

#[test]
fn a_capture_a_signal_and_a_ping_run_together_until_the_page_goes() {
    let app = TestApp::new();
    let port = free_port();
    let source = json!({
        "provider": "DIRECT_UDP", "address": "127.0.0.1", "port": port, "interface": null
    });
    app.start(source).unwrap();
    let started = app.generate("127.0.0.1", port);
    let request = json!({ "interface": "lo0", "address": "127.0.0.1" });
    let offer = app.call("offer_ping", json!({ "request": request }));
    let token = offer.unwrap()["token"].clone();
    app.call("start_scan", json!({ "token": token })).unwrap();

    // The capture receives the signal while the ping gets its answers.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let replies = || {
        let ping = app.call("ping_report", json!({})).unwrap();
        assert_eq!(ping["state"], "RUNNING");
        ping["replied"].as_u64().unwrap()
    };
    let mut seen = 0;
    while seen < 120 || replies() < 2 {
        assert!(std::time::Instant::now() < deadline, "{seen} packets");
        let batch = app.batch();
        app.ack(&batch);
        for packet in batch["packets"].as_array().unwrap() {
            assert_eq!(packet["d1"]["cameraId"], 7);
            let own = format!("127.0.0.1:{}", started["sourcePort"]);
            assert_eq!(packet["flow"]["src"], own.as_str());
            seen += 1;
        }
    }
    assert_eq!(app.generator()["state"], "RUNNING");

    // What `main.rs` does at a reload of the page and at the end of the app.
    app.sessions().stop_all();
    app.app.state::<crate::commands::Scans>().cancel();
    let ended = app.call("ping_report", json!({})).unwrap();
    assert_eq!(ended["state"], "CANCELLED");
    assert_eq!(app.generator(), Value::Null);
    let again = Device(UdpSocket::bind(("127.0.0.1", port)).expect("the port is free"));
    again.expect_silence();
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(app.call("ping_report", json!({})), Ok(ended));
}

#[test]
fn macos_does_not_slow_a_signal_of_the_app() {
    let capture = include_str!("../capture.rs");
    assert!(capture.contains("Generator::start(prepared.holding(awake::begin))"));
    // Both calls reach macOS, also from a thread that is not the main one.
    std::thread::spawn(|| drop(crate::awake::begin()))
        .join()
        .unwrap();
}
