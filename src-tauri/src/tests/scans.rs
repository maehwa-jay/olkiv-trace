//! Probes go to 127.0.0.1 only.

use std::io::Read;
use std::net::TcpListener;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::TestApp;

fn offer(app: &TestApp, interface: &str, range: &str) -> Result<Value, Value> {
    let request = json!({ "interface": interface, "range": range });
    app.call("offer_scan", json!({ "request": request }))
}

#[test]
fn an_approved_ping_of_this_mac_is_reported() {
    let app = TestApp::new();
    let offer = offer(&app, "lo0", "127.0.0.1").unwrap();
    assert_eq!(offer["addresses"], json!(["127.0.0.1"]));
    assert_eq!(offer["expiresInSeconds"], 60);
    assert_eq!(app.call("scan_report", json!({})), Ok(Value::Null));

    let token = json!({ "token": offer["token"] });
    let scan_id = app.call("start_scan", token.clone()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let report = loop {
        let report = app.call("scan_report", json!({})).unwrap();
        if report["state"] != "RUNNING" {
            break report;
        }
        assert!(Instant::now() < deadline, "{report}");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(report["state"], "COMPLETED");
    assert_eq!(report["scanId"], scan_id);
    assert_eq!(report["results"][0]["address"], "127.0.0.1");
    assert_eq!(report["results"][0]["status"], "REPLIED");

    // One approval is good for one scan.
    let refused = json!({ "code": "APPROVAL_REQUIRED" });
    assert_eq!(app.call("start_scan", token), Err(refused));
    assert_eq!(app.call("cancel_scan", json!({})), Ok(report));
}

#[test]
fn nothing_starts_without_an_approval() {
    let app = TestApp::new();
    let refused = Err(json!({ "code": "APPROVAL_REQUIRED" }));
    assert_eq!(app.call("start_scan", json!({ "token": "" })), refused);
    offer(&app, "lo0", "127.0.0.1").unwrap();
    assert_eq!(app.call("start_scan", json!({ "token": "0" })), refused);
    assert_eq!(app.call("scan_report", json!({})), Ok(Value::Null));
    assert_eq!(app.call("cancel_scan", json!({})), Ok(Value::Null));
}

#[test]
fn invalid_requests_have_typed_errors() {
    let app = TestApp::new();
    for (interface, range, code) in [
        ("nope0", "127.0.0.1", json!({ "code": "ADAPTER_NOT_FOUND" })),
        (
            "lo0",
            "192.0.2.1",
            json!({ "code": "INVALID_TARGETS", "reason": { "code": "OFF_LINK" } }),
        ),
        (
            "lo0",
            "127.0.0.0/8",
            json!({
                "code": "INVALID_TARGETS",
                "reason": { "code": "TOO_MANY_ADDRESSES", "limit": 256 },
            }),
        ),
        (
            "lo0",
            "localhost",
            json!({ "code": "INVALID_TARGETS", "reason": { "code": "INVALID_RANGE" } }),
        ),
    ] {
        assert_eq!(offer(&app, interface, range), Err(code), "{range}");
    }
}

/// Waits until the report has what the test wants.
fn wait(app: &TestApp, command: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let report = app.call(command, json!({})).unwrap();
        if ready(&report) {
            return report;
        }
        assert!(Instant::now() < deadline, "{report}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_continuous_ping_of_this_mac_reports_its_statistics_until_it_is_cancelled() {
    let app = TestApp::new();
    let request = json!({ "interface": "lo0", "address": "127.0.0.1" });
    let offer = app.call("offer_ping", json!({ "request": request }));
    let offer = offer.unwrap();
    assert_eq!(offer["address"], "127.0.0.1");
    assert_eq!(app.call("ping_report", json!({})), Ok(Value::Null));

    let began = Instant::now();
    let token = json!({ "token": offer["token"] });
    let id = app.call("start_scan", token.clone()).unwrap();
    let running = wait(&app, "ping_report", |report| report["replied"] == 3);
    assert!(began.elapsed() >= Duration::from_secs(2), "once per second");
    assert_eq!(running["state"], "RUNNING");
    assert_eq!(running["scanId"], id);

    // The ping is not a scan, so there is no scan report.
    assert_eq!(app.call("cancel_scan", json!({})), Ok(Value::Null));
    let report = app.call("ping_report", json!({})).unwrap();
    println!("{report:#}");
    assert_eq!(report["state"], "CANCELLED");
    assert_eq!(
        (&report["sent"], &report["replied"]),
        (&json!(3), &json!(3))
    );
    let rtt = |name: &str| report["rtt"][name].as_f64().unwrap();
    assert!(0.0 < rtt("minMs") && rtt("minMs") <= rtt("avgMs") && rtt("avgMs") <= rtt("maxMs"));
    let samples = report["samples"].as_array().unwrap();
    assert!(samples.iter().all(|sample| sample["status"] == "REPLIED"));

    let refused = json!({ "code": "APPROVAL_REQUIRED" });
    assert_eq!(app.call("start_scan", token), Err(refused));
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(app.call("ping_report", json!({})), Ok(report));
}

#[test]
fn a_tcp_check_of_this_mac_tells_open_from_refused() {
    let app = TestApp::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let open = listener.local_addr().unwrap().port();
    let closed = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let offer = |ports: Value| {
        let request = json!({ "interface": "lo0", "address": "127.0.0.1", "ports": ports });
        app.call("offer_tcp_check", json!({ "request": request }))
    };
    let refused = json!({
        "code": "INVALID_PORTS",
        "reason": { "code": "INVALID_PORT", "port": 70_000 },
    });
    assert_eq!(offer(json!([70_000])), Err(refused));
    let approved = offer(json!([open, closed])).unwrap();
    assert_eq!(approved["ports"], json!([open, closed]));
    let token = json!({ "token": approved["token"] });
    app.call("start_scan", token).unwrap();
    let report = wait(&app, "tcp_report", |report| report["state"] != "RUNNING");
    println!("{report:#}");
    assert_eq!(report["state"], "COMPLETED");
    let status = |port: u16| {
        let results = report["results"].as_array().unwrap();
        let result = results.iter().find(|result| result["port"] == port);
        result.unwrap()["status"].clone()
    };
    assert_eq!(
        (status(open), status(closed)),
        (json!("OPEN"), json!("REFUSED"))
    );

    let (mut client, _) = listener.accept().unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut received = Vec::new();
    client.read_to_end(&mut received).unwrap();
    assert!(received.is_empty(), "closed without a byte: {received:?}");
}
