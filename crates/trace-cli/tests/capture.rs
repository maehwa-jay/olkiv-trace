//! `trace-cli capture` and `trace-cli read` as processes.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_trace-cli"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn a_file_is_printed_frame_by_frame() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../trace-capture/tests/fixtures/issues.pcap");
    let output = cli(&["read", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    let lines: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 12);
    assert_eq!(lines[0]["datagram"]["dst"], "192.0.2.20:40001");
    assert_eq!(lines[0]["datagram"]["payloadHex"], "6F6B");
    assert_eq!(lines[0]["issue"], Value::Null);
    assert_eq!(lines[1]["datagram"], Value::Null);
    assert_eq!(lines[1]["issue"], "FRAGMENTED");
}

#[test]
fn a_real_capture_runs_or_reports_missing_permission() {
    let output = cli(&["capture", "lo0", "--filter", "udp", "--seconds", "1"]);
    if output.status.success() {
        let text = String::from_utf8(output.stdout).unwrap();
        let first: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(first["type"], "capturing");
        assert_eq!(first["linkType"], "LOOPBACK");
    } else {
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["code"], "PERMISSION_DENIED");
    }
}

#[test]
fn bad_arguments_are_usage_errors() {
    for args in [
        &["capture"][..],
        &["capture", "--filter", "udp"],
        &["capture", "lo0", "--filter"],
        &["capture", "lo0", "--seconds", "0"],
        &["capture", "lo0", "--what"],
        &["read"],
    ] {
        let output = cli(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
    }
}
