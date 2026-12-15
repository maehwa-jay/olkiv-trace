//! Real ICMP, to 127.0.0.1 only.

use std::process::{Command, Output};

use serde_json::Value;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_trace-cli"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn an_approved_ping_of_this_mac_is_answered_without_root() {
    // SAFETY: the call only reads the user of this process.
    assert_ne!(unsafe { libc::geteuid() }, 0, "run the tests as a user");
    let output = run(&["probe", "lo0", "127.0.0.1", "--approve"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    let report: Value = serde_json::from_str(text.lines().nth(1).unwrap()).unwrap();
    assert_eq!(report["state"], "COMPLETED");
    assert_eq!(report["targetCount"], 1);
    let result = &report["results"][0];
    assert_eq!(result["address"], "127.0.0.1");
    assert_eq!(result["status"], "REPLIED");
    assert!(result["rttMs"].as_f64().unwrap() > 0.0);
    assert_eq!(result["arp"]["state"], "ABSENT", "loopback has no ARP");
}

#[test]
fn without_approval_only_the_addresses_are_listed() {
    let output = run(&["probe", "lo0", "127.0.0.1"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "{\"interface\":\"lo0\",\"addresses\":[\"127.0.0.1\"],\"excluded\":[]}\n"
    );
    assert_eq!(output.stderr, b"{\"code\":\"APPROVAL_REQUIRED\"}\n");
}

#[test]
fn refused_requests_are_typed_errors() {
    for (interface, range, code) in [
        ("lo0", "192.0.2.1", "INVALID_TARGETS"),
        ("lo0", "127.0.0.0/23", "INVALID_TARGETS"),
        ("nonexistent0", "127.0.0.1", "ADAPTER_NOT_FOUND"),
    ] {
        let output = run(&["probe", interface, range, "--approve"]);
        assert_eq!(output.status.code(), Some(1), "{interface} {range}");
        assert!(output.stdout.is_empty());
        let error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["code"], code);
    }
    assert_eq!(run(&["probe", "lo0"]).status.code(), Some(2));
}
