//! `trace-cli listen` as a process. Every packet is sent to 127.0.0.1 only.

use std::io::{BufRead, BufReader, Read};
use std::net::UdpSocket;
use std::process::{Child, ChildStdout, Command, Stdio};

use serde_json::Value;

/// Checksum by hand: 0x40 - (0xD1 + 0x07) = 0x40 - 0xD8 = -0x98, which is 0x68 mod 256.
fn d1_camera_7() -> [u8; 29] {
    let mut payload = [0; 29];
    payload[0] = 0xD1;
    payload[1] = 0x07;
    payload[28] = 0x68;
    payload
}

fn cli(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_trace-cli"));
    command.arg("listen").args(args);
    command
}

/// Ends the process even when an assertion fails first.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(args: &[&str]) -> (Running, BufReader<ChildStdout>, String) {
    let mut child = cli(args).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap());
    let child = Running(child);
    let listening = next(&mut lines);
    assert_eq!(listening["type"], "listening");
    let local = listening["local"].as_str().unwrap().to_owned();
    (child, lines, local)
}

fn next(lines: &mut impl BufRead) -> Value {
    let mut line = String::new();
    lines.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn packets_and_a_summary_are_printed_until_interrupted() {
    let (mut child, mut lines, local) = start(&["127.0.0.1:0", "--interface", "lo0"]);
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.send_to(&d1_camera_7(), &local).unwrap();
    socket.send_to(b"hi", &local).unwrap();

    let packet = next(&mut lines);
    assert_eq!(packet["type"], "packet");
    assert_eq!(packet["seq"], 1);
    assert_eq!(packet["flow"]["capturePoint"], "direct_udp:lo0");
    assert_eq!(
        packet["flow"]["src"],
        socket.local_addr().unwrap().to_string()
    );
    assert_eq!(packet["flow"]["dst"]["address"], "127.0.0.1");
    assert_eq!(packet["d1"]["cameraId"], 7);
    assert_eq!(packet["d1Error"], Value::Null);

    let other = next(&mut lines);
    assert_eq!(other["payloadHex"], "6869");
    assert_eq!(other["d1"], Value::Null);
    assert_eq!(other["d1Error"]["code"], "INVALID_LENGTH");

    // SAFETY: the child has not been waited for, so the PID is still its own.
    unsafe { libc::kill(child.0.id() as libc::pid_t, libc::SIGINT) };
    let summary = next(&mut lines);
    assert_eq!(summary["type"], "summary");
    assert_eq!(summary["state"], "STOPPED");
    assert_eq!(summary["receivedPackets"], 2);
    assert_eq!(summary["queueDrops"], 0);
    assert_eq!(summary["kernelDrops"], Value::Null);
    assert_eq!(summary["metrics"]["streams"][0]["validPackets"], 1);
    assert_eq!(child.0.wait().unwrap().code(), Some(0));
}

#[test]
fn a_time_limit_ends_a_silent_session() {
    let (mut child, mut lines, _) = start(&["127.0.0.1:0", "--seconds", "1"]);
    let mut rest = String::new();
    lines.read_to_string(&mut rest).unwrap();
    let summary: Value = serde_json::from_str(&rest).unwrap();
    assert_eq!(summary["receivedPackets"], 0);
    assert_eq!(child.0.wait().unwrap().code(), Some(0));
}

#[test]
fn a_port_in_use_prints_only_a_typed_error() {
    let holder = UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = holder.local_addr().unwrap().to_string();
    let output = cli(&[&address]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], "BIND_FAILED");
    assert_eq!(error["reason"], "ADDRESS_IN_USE");
}

#[test]
fn bad_arguments_are_usage_errors() {
    for args in [
        &[][..],
        &["127.0.0.1"],
        &["localhost:9"],
        &["[::1]:9"],
        &["127.0.0.1:70000"],
        &["127.0.0.1:0", "--seconds"],
        &["127.0.0.1:0", "--seconds", "0"],
        &["127.0.0.1:0", "--seconds", "-1"],
        &["127.0.0.1:0", "--what", "1"],
    ] {
        let output = cli(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
    }
}
