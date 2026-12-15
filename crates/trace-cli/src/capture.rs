//! `trace-cli capture`: passive capture as JSON lines, and `trace-cli read` for files.

use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use trace_capture::CaptureError;
use trace_capture::pcap::{PcapConfig, PcapFile, PcapSource};

use crate::listen::{Line, parse_seconds, print, stream};
use crate::{to_json, usage_error};

pub fn run(args: &[&str]) -> ExitCode {
    match parse(args) {
        Some((config, limit)) => exit(capture(config, limit)),
        None => usage_error("capture needs an interface name, then valid options"),
    }
}

pub fn read(path: &str) -> ExitCode {
    exit(print_file(Path::new(path)))
}

fn exit(result: Result<(), CaptureError>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", to_json(&error));
            ExitCode::FAILURE
        }
    }
}

fn parse(args: &[&str]) -> Option<(PcapConfig, Option<Duration>)> {
    let (interface, mut options) = args.split_first()?;
    if interface.starts_with('-') {
        return None;
    }
    let mut config = PcapConfig {
        interface: (*interface).into(),
        filter: None,
        promiscuous: false,
    };
    let mut limit = None;
    loop {
        options = match options {
            [] => return Some((config, limit)),
            ["--promiscuous", rest @ ..] => {
                config.promiscuous = true;
                rest
            }
            ["--filter", filter, rest @ ..] => {
                config.filter = Some((*filter).into());
                rest
            }
            ["--seconds", seconds, rest @ ..] => {
                limit = Some(parse_seconds(seconds)?);
                rest
            }
            _ => return None,
        };
    }
}

fn capture(config: PcapConfig, limit: Option<Duration>) -> Result<(), CaptureError> {
    let source = PcapSource::open(&config)?;
    let first = Line::Capturing {
        interface: config.interface,
        link_type: source.link_type(),
        filter: config.filter,
        promiscuous: config.promiscuous,
    };
    stream(source, &first, limit)
}

fn print_file(path: &Path) -> Result<(), CaptureError> {
    for record in PcapFile::open(path)? {
        if !print(&record?) {
            break;
        }
    }
    Ok(())
}
