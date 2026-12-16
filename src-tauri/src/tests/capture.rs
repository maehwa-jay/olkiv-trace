use std::net::UdpSocket;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::Manager;

use super::TestApp;
use crate::capture::{MAX_BATCH_PACKETS, MAX_SESSIONS, MAX_UNACKED, Sessions};

/// Camera 7, all axes zero. Checksum by hand: 0x40 - (0xD1 + 0x07) = 0x68 modulo 256.
fn d1_camera_7() -> [u8; 29] {
    let mut payload = [0; 29];
    payload[0] = 0xD1;
    payload[1] = 0x07;
    payload[28] = 0x68;
    payload
}

/// A loopback port that was free a moment ago.
fn free_port() -> u16 {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.local_addr().unwrap().port()
}

fn udp(port: u16) -> Value {
    json!({ "provider": "DIRECT_UDP", "address": "127.0.0.1", "port": port, "interface": null })
}

fn stop(app: &TestApp, id: u64) -> Result<Value, Value> {
    app.call("stop_capture", json!({ "sessionId": id }))
}

fn not_found(id: u64) -> Value {
    json!({ "code": "SESSION_NOT_FOUND", "sessionId": id })
}

#[test]
fn packets_reach_the_ui_in_batches_until_the_session_is_stopped() {
    let app = TestApp::new();
    let port = free_port();
    let id = app.start_expecting(udp(port), json!(60)).unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    sender.send_to(&d1_camera_7(), ("127.0.0.1", port)).unwrap();
    sender.send_to(b"hi", ("127.0.0.1", port)).unwrap();

    let mut packets = Vec::new();
    let mut number = 0;
    while packets.len() < 2 {
        let batch = app.batch();
        number += 1;
        assert_eq!(batch["batch"], number);
        assert_eq!(batch["last"], false);
        assert_eq!(batch["stats"]["sessionId"], id);
        assert_eq!(batch["stats"]["state"], "RUNNING");
        // Direct UDP sees no frames, and macOS tells no number of drops for one socket.
        let source = json!({ "linkType": null, "snaplen": null, "clock": "APP" });
        assert_eq!(batch["source"], source);
        assert_eq!(batch["stats"]["kernelDrops"], Value::Null);
        assert_eq!(batch["stats"]["skippedFrames"], Value::Null);
        packets.extend(batch["packets"].as_array().unwrap().iter().cloned());
        app.ack(&batch);
    }
    assert_eq!(packets[0]["seq"], 1);
    assert_eq!(
        packets[0]["flow"],
        json!({
            "capturePoint": "direct_udp:lo0",
            "src": sender.local_addr().unwrap().to_string(),
            "dst": { "address": "127.0.0.1", "port": port },
        })
    );
    assert_eq!(packets[0]["d1"]["cameraId"], 7);
    assert_eq!(packets[0]["d1Error"], Value::Null);
    assert_eq!(packets[1]["payloadHex"], "6869");
    assert_eq!(packets[1]["d1"], Value::Null);
    assert_eq!(
        packets[1]["d1Error"],
        json!({ "code": "INVALID_LENGTH", "actual": 2 })
    );

    let stats = stop(&app, id).unwrap();
    assert_eq!(stats["state"], "STOPPED");
    assert_eq!(stats["receivedPackets"], 2);
    let last = std::iter::from_fn(|| app.batches.try_recv().ok())
        .last()
        .expect("the last batch is sent before the stop command returns");
    assert_eq!(last["last"], true);
    assert_eq!(last["stats"], stats);
    let stream = &last["metrics"]["streams"][0];
    assert_eq!(stream["validPackets"], 1);
    assert_ne!(stream["gapEstimate"], Value::Null, "a rate was expected");

    UdpSocket::bind(("127.0.0.1", port)).expect("the port is free again");
}

#[test]
fn batches_arrive_about_ten_times_a_second() {
    let app = TestApp::new();
    app.start(udp(free_port())).unwrap();
    let started = Instant::now();
    for _ in 0..10 {
        app.ack(&app.batch());
    }
    let elapsed = started.elapsed();
    // Never faster. Slower only as far as a busy test machine makes it.
    assert!(elapsed >= Duration::from_millis(950), "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(3), "{elapsed:?}");
}

#[test]
fn a_session_id_is_stale_once_it_was_stopped() {
    let app = TestApp::new();
    assert_eq!(stop(&app, u64::MAX), Err(not_found(u64::MAX)));

    let port = free_port();
    let old = app.start(udp(port)).unwrap();
    stop(&app, old).unwrap();
    let current = app.start(udp(port)).unwrap();
    assert_ne!(old, current);
    assert_eq!(stop(&app, old), Err(not_found(old)));

    // A late acknowledgement is normal. It must not count for the current session.
    let late = json!({ "sessionId": old, "batch": 1000 });
    assert_eq!(app.call("ack_batch", late), Ok(Value::Null));
    std::thread::sleep(Duration::from_millis(1000));
    let stats = stop(&app, current).unwrap();
    assert_eq!(stats["state"], "STOPPED");
    let sent = app
        .batches
        .try_iter()
        .filter(|batch| batch["stats"]["sessionId"] == current)
        .count() as u64;
    assert_eq!(sent, MAX_UNACKED + 1);
}

#[test]
fn a_stalled_ui_gets_few_batches_and_every_packet_is_accounted_for() {
    const SENT: u64 = 1500;
    let app = TestApp::new();
    let port = free_port();
    let id = app.start(udp(port)).unwrap();
    // Nothing is acknowledged, so all slots fill up before the first packet is sent.
    for number in 1..=MAX_UNACKED {
        assert_eq!(app.batch()["batch"], number);
    }
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    for number in 0..SENT {
        sender.send_to(&d1_camera_7(), ("127.0.0.1", port)).unwrap();
        if number % 50 == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    std::thread::sleep(Duration::from_millis(300));
    let stats = stop(&app, id).unwrap();

    let rest: Vec<Value> = app.batches.try_iter().collect();
    assert_eq!(rest.len(), 1, "only the last batch ignores the limit");
    let last = &rest[0];
    assert_eq!(last["last"], true);
    assert_eq!(last["packets"].as_array().unwrap().len(), MAX_BATCH_PACKETS);
    assert_eq!(stats["receivedPackets"], SENT);
    let drops = stats["queueDrops"].as_u64().unwrap();
    assert_eq!(
        last["omittedPackets"].as_u64().unwrap(),
        SENT - drops - MAX_BATCH_PACKETS as u64
    );
    assert_eq!(
        last["metrics"]["streams"][0]["validPackets"],
        SENT - drops,
        "omitted packets are still measured"
    );
}

#[test]
fn invalid_requests_have_typed_errors() {
    let app = TestApp::new();
    let direct = |address: &str, port: i64| json!({ "provider": "DIRECT_UDP", "address": address, "port": port, "interface": null });
    let pcap = |interface: &str, filter: &str| json!({ "provider": "PCAP", "interface": interface, "filter": filter, "promiscuous": false });
    let code = |code: &str| json!({ "code": code });
    for (source, error) in [
        (direct("localhost", 5000), code("INVALID_ADDRESS")),
        (direct("10.0.0", 5000), code("INVALID_ADDRESS")),
        (direct("127.0.0.1", 0), code("INVALID_PORT")),
        (direct("127.0.0.1", -1), code("INVALID_PORT")),
        (direct("127.0.0.1", 65536), code("INVALID_PORT")),
        (direct("239.0.0.1", 5000), code("MULTICAST_UNSUPPORTED")),
        (
            json!({
                "provider": "DIRECT_UDP",
                "address": "127.0.0.1",
                "port": 5000,
                "interface": "nic99",
            }),
            json!({ "code": "INTERFACE_NOT_FOUND", "name": "nic99" }),
        ),
        (
            pcap("nic99", "udp"),
            json!({ "code": "INTERFACE_NOT_FOUND", "name": "nic99" }),
        ),
        (
            pcap("lo0", "host example.com"),
            json!({ "code": "FILTER_NAME_NOT_ALLOWED", "word": "example.com" }),
        ),
    ] {
        assert_eq!(app.start(source.clone()), Err(error), "{source}");
    }

    let blocker = UdpSocket::bind("127.0.0.1:0").unwrap();
    let in_use = app.start(udp(blocker.local_addr().unwrap().port()));
    let error = in_use.unwrap_err();
    assert_eq!(error["code"], "BIND_FAILED");
    assert_eq!(error["reason"], "ADDRESS_IN_USE");

    for rate in [json!(0), json!(-60), json!(1e9)] {
        assert_eq!(
            app.start_expecting(udp(free_port()), rate),
            Err(code("INVALID_EXPECTED_RATE"))
        );
    }
    // Requests that the typed UI cannot make are refused before any of our code runs.
    for source in [
        json!({}),
        json!({ "provider": "FILE", "path": "/etc/hosts" }),
    ] {
        let error = app.start(source).unwrap_err();
        assert!(error.as_str().unwrap().starts_with("invalid args"));
    }
    assert!(app.batches.try_recv().is_err(), "nothing was started");
}

/// Without root this Mac refuses, which is an expected state.
#[test]
fn passive_capture_starts_or_reports_missing_permission() {
    let app = TestApp::new();
    let source = json!({
        "provider": "PCAP",
        "interface": "lo0",
        "filter": "udp port 9",
        "promiscuous": false,
    });
    match app.start(source) {
        Ok(id) => assert_eq!(stop(&app, id).unwrap()["state"], "STOPPED"),
        Err(error) => assert_eq!(error, json!({ "code": "PERMISSION_DENIED" })),
    }
}

#[test]
fn sessions_are_limited_and_all_end_when_the_page_goes_away() {
    let app = TestApp::new();
    let mut ports = Vec::new();
    while ports.len() < MAX_SESSIONS {
        let port = free_port();
        // Another test may take the port in between.
        if app.start(udp(port)).is_ok() {
            ports.push(port);
        }
    }
    assert_eq!(
        app.start(udp(free_port())),
        Err(json!({ "code": "TOO_MANY_SESSIONS" }))
    );

    let begun = Instant::now();
    app.app.state::<Sessions>().stop_all();
    assert!(begun.elapsed() < Duration::from_secs(1), "stopped together");
    for port in ports {
        UdpSocket::bind(("127.0.0.1", port)).expect("the port is free again");
    }
    let id = app.start(udp(free_port())).unwrap();
    stop(&app, id).unwrap();
}
