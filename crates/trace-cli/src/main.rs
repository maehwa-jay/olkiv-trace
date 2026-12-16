//! Headless access to the same crates the desktop app uses.
//!
//! Exit codes: 0 success, 1 a typed error as JSON on stderr, 2 wrong usage.

mod capture;
mod listen;
mod probe;

use std::process::ExitCode;

use trace_core::AppInfo;
use trace_core::freed::decode_d1;

const USAGE: &str = "usage: trace-cli --version
       trace-cli decode <hex>    decode one Free-D D1 UDP payload; spaces are allowed
       trace-cli nics --json     list network adapters and services; changes nothing
       trace-cli routes --json   list the IPv4 routes of the kernel
       trace-cli neighbors --json
                                 list the ARP cache of the kernel
       trace-cli route <ipv4>    show the route macOS would take
       trace-cli dns --json      list the DNS servers in use
       trace-cli snapshot --json the configuration that a snapshot would hold; these five
                                 send nothing
       trace-cli probe <interface> <ipv4[/prefix]> [--approve]
                                 list the addresses a ping or scan would cover; only
                                 --approve sends ICMP echo requests to them
       trace-cli listen <ipv4:port> [--interface <name>] [--seconds <n>]
                                 receive UDP sent to this Mac, one JSON object per line;
                                 without --seconds, Ctrl-C ends it with a summary
       trace-cli capture <interface> [--filter <bpf>] [--promiscuous] [--seconds <n>]
                                 the same for UDP seen on an interface; needs read access
                                 to /dev/bpf*, which macOS gives only to root by default
       trace-cli read <file>     list the frames of a pcap or pcapng file";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--version"] => {
            let info = AppInfo::current();
            println!("trace-cli {} ({} {})", info.version, info.os, info.arch);
            ExitCode::SUCCESS
        }
        ["decode", ref hex @ ..] if !hex.is_empty() => decode(&hex.concat()),
        ["nics", "--json"] => report(trace_net::inventory::read()),
        ["dns", "--json"] => report(trace_net::dns::read()),
        ["snapshot", "--json"] => report(trace_net::snapshot::read()),
        ["routes", "--json"] => report(trace_net::route::read()),
        ["neighbors", "--json"] => report(trace_net::route::neighbors()),
        ["route", target] => report(trace_net::route::lookup(target)),
        ["probe", interface, range] => probe::run(interface, range, false),
        ["probe", interface, range, "--approve"] => probe::run(interface, range, true),
        ["listen", ref rest @ ..] => listen::run(rest),
        ["capture", ref rest @ ..] => capture::run(rest),
        ["read", file] => capture::read(file),
        _ => usage_error("unknown or incomplete command"),
    }
}

fn decode(hex: &str) -> ExitCode {
    let Some(payload) = parse_hex(hex) else {
        return usage_error("the payload must be pairs of hex digits");
    };
    report(decode_d1(&payload))
}

fn report(result: Result<impl serde::Serialize, impl serde::Serialize>) -> ExitCode {
    match result {
        Ok(value) => {
            println!("{}", to_json(&value));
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
