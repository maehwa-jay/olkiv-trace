//! Headless access to the same crates the desktop app uses.
//!
//! Exit codes: 0 success, 1 the input was read but is not valid, 2 wrong usage.

use std::process::ExitCode;

use trace_core::AppInfo;
use trace_core::freed::decode_d1;

const USAGE: &str = "usage: trace-cli --version
       trace-cli decode <hex>    decode one Free-D D1 UDP payload; spaces are allowed";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--version"] => {
            let info = AppInfo::current();
            println!("trace-cli {} ({} {})", info.version, info.os, info.arch);
            ExitCode::SUCCESS
        }
        ["decode", ref hex @ ..] if !hex.is_empty() => decode(&hex.concat()),
        _ => usage_error("unknown or incomplete command"),
    }
}

fn decode(hex: &str) -> ExitCode {
    let Some(payload) = parse_hex(hex) else {
        return usage_error("the payload must be pairs of hex digits");
    };
    match decode_d1(&payload) {
        Ok(frame) => {
            println!("{}", to_json(&frame));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", to_json(&error));
            ExitCode::FAILURE
        }
    }
}

fn to_json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).expect("plain data types always serialize")
}

fn usage_error(reason: &str) -> ExitCode {
    eprintln!("{reason}\n{USAGE}");
    ExitCode::from(2)
}

fn parse_hex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_digit(16).map(|digit| digit as u8))
        .collect::<Option<_>>()?;
    let (pairs, rest) = digits.as_chunks::<2>();
    rest.is_empty()
        .then(|| pairs.iter().map(|[high, low]| high << 4 | low).collect())
}
