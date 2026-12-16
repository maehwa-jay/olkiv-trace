//! Reads the real tables of this Mac. The only probe goes to 127.0.0.1, and is refused.

use std::process::{Command, Output};

use serde_json::{Value, json};

const CLI: &str = env!("CARGO_BIN_EXE_trace-cli");

fn run(args: &[&str]) -> Output {
    Command::new(CLI).args(args).output().unwrap()
}

/// The same, while macOS refuses this process to send to any network.
fn run_without_network(args: &[&str]) -> Output {
    Command::new("/usr/bin/sandbox-exec")
        .args(["-p", "(version 1)(allow default)(deny network-outbound)"])
        .arg(CLI)
        .args(args)
        .output()
        .unwrap()
}

fn json(output: &Output) -> Value {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn reading_works_while_nothing_can_be_sent() {
    // The refusal is real: a ping of this Mac itself fails with EPERM.
    let ping = run_without_network(&["probe", "lo0", "127.0.0.1", "--approve"]);
    let text = String::from_utf8(ping.stdout).unwrap();
    let report: Value = serde_json::from_str(text.lines().nth(1).unwrap()).unwrap();
    assert_eq!(
        report["results"][0]["reason"],
        json!({ "code": "SEND_FAILED", "osError": 1 })
    );

    let routes = json(&run_without_network(&["routes", "--json"]));
    let loopback = json!({
        "destination": "127.0.0.0",
        "prefix": 8,
        "nextHop": { "kind": "DIRECT" },
        "interface": "lo0",
        "scoped": false,
        "cloned": false,
    });
    assert!(routes.as_array().unwrap().contains(&loopback));
    assert!(json(&run_without_network(&["neighbors", "--json"])).is_array());
    let dns = json(&run_without_network(&["dns", "--json"]));
    assert!(dns["general"].is_array() && dns["interfaces"].is_array());
    let snapshot = json(&run_without_network(&["snapshot", "--json"]));
    assert_eq!(snapshot["dns"], dns["general"]);
    assert!(snapshot["routes"].is_array());
    // 192.0.2.1 is reserved for documentation. With or without a route, macOS answers.
    for target in ["127.0.0.1", "192.0.2.1", "255.255.255.255"] {
        let answer = json(&run_without_network(&["route", target]));
        assert_eq!(answer["target"], target);
        assert!(["ROUTED", "NO_ROUTE"].contains(&answer["state"].as_str().unwrap()));
    }
}

#[test]
fn the_route_to_this_mac_is_direct() {
    let answer = json(&run(&["route", "127.0.0.1"]));
    assert_eq!(answer["state"], "ROUTED");
    assert_eq!(answer["source"], "127.0.0.1");
    assert_eq!(answer["route"]["interface"], "lo0");
    assert_eq!(answer["route"]["nextHop"], json!({ "kind": "DIRECT" }));
}

#[test]
fn only_an_ipv4_address_is_looked_up() {
    for target in [
        "",
        "localhost",
        "10.0.0.0/8",
        "0.0.0.0",
        "::1",
        "10.0.0.256",
    ] {
        let output = run(&["route", target]);
        assert_eq!(output.status.code(), Some(1), "{target}");
        assert_eq!(
            output.stderr, b"{\"code\":\"INVALID_ADDRESS\"}\n",
            "{target}"
        );
    }
    for args in [&["routes"][..], &["neighbors", "x"], &["route"]] {
        assert_eq!(run(args).status.code(), Some(2), "{args:?}");
    }
}
