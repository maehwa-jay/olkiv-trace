//! Probes go to 127.0.0.1 only.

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
