use std::process::{Command, Output};

/// Bytes 0..=27 of the zero vector: D1, 01 and 26 zero bytes. The checksum is 6E.
const ZERO: &str = concat!(
    "D101",
    "00000000000000000000000000",
    "00000000000000000000000000"
);

fn decode(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_trace-cli"))
        .arg("decode")
        .args(args)
        .output()
        .unwrap()
}

fn json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn valid_packet_prints_the_frame() {
    let output = decode(&[&ZERO.replace("D101", "d1 01"), "6e"]);
    assert_eq!(output.status.code(), Some(0));
    let frame = json(&output.stdout);
    assert_eq!(frame["cameraId"], 1);
    assert_eq!(frame["panDeg"], 0.0);
    assert!(output.stderr.is_empty());
}

#[test]
fn invalid_packet_prints_only_a_typed_error() {
    let output = decode(&[ZERO, "00"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error = json(&output.stderr);
    assert_eq!(error["code"], "CHECKSUM_MISMATCH");
    assert_eq!(error["expected"], 0x6E);
}

#[test]
fn text_that_is_not_hex_is_a_usage_error() {
    for args in [&[][..], &["D"], &["zz"], &["한글"], &["+1"]] {
        let output = decode(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
    }
}
