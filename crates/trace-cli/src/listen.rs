//! `trace-cli listen`: Direct UDP as JSON lines on stdout. `capture` shares the output.
//!
//! One `listening` or `capturing` line, one `packet` line for each packet, then one `summary` line.

use std::io::{self, Write};
use std::net::SocketAddrV4;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use serde::Serialize;
use trace_capture::CaptureError;
use trace_capture::frame::LinkType;
use trace_capture::session::{
    DEFAULT_QUEUE_CAPACITY, Packet, Session, SessionState, SessionStats, Source,
};
use trace_capture::udp::{UdpConfig, UdpSource};
use trace_core::freed::{D1Error, D1Frame};
use trace_core::metrics::{MetricsConfig, MetricsSnapshot, StreamTable};

use crate::{to_json, usage_error};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

#[derive(Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Line {
    Listening {
        local: SocketAddrV4,
        interface: Option<String>,
    },
    Capturing {
        interface: String,
        link_type: LinkType,
        filter: Option<String>,
        promiscuous: bool,
    },
    Packet {
        #[serde(flatten)]
        packet: Packet,
        /// Exactly one of `d1` and `d1_error` is set.
        d1: Option<D1Frame>,
        d1_error: Option<D1Error>,
    },
    Summary {
        #[serde(flatten)]
        stats: SessionStats,
        metrics: MetricsSnapshot,
    },
}

pub fn run(args: &[&str]) -> ExitCode {
    let Some((config, limit)) = parse(args) else {
        return usage_error("listen needs an IPv4 address and port, then valid options");
    };
    match listen(config, limit) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", to_json(&error));
            ExitCode::FAILURE
        }
    }
}

fn parse(args: &[&str]) -> Option<(UdpConfig, Option<Duration>)> {
    let (bind, mut options) = args.split_first()?;
    let mut config = UdpConfig {
        bind: bind.parse().ok()?,
        interface: None,
    };
    let mut limit = None;
    while let [name, value, rest @ ..] = options {
        match *name {
            "--interface" => config.interface = Some((*value).into()),
            "--seconds" => limit = Some(parse_seconds(value)?),
            _ => return None,
        }
        options = rest;
    }
    options.is_empty().then_some((config, limit))
}

/// A day at most, which also keeps the deadline in range.
pub(crate) fn parse_seconds(value: &str) -> Option<Duration> {
    let seconds = value.parse().ok().filter(|s| (1..=86_400).contains(s))?;
    Some(Duration::from_secs(seconds))
}

fn listen(config: UdpConfig, limit: Option<Duration>) -> Result<(), CaptureError> {
    let source = UdpSource::bind(&config)?;
    let first = Line::Listening {
        local: source.local_addr(),
        interface: config.interface,
    };
    stream(source, &first, limit)
}

/// Runs one session until the limit, Ctrl-C or a closed stdout.
pub(crate) fn stream(
    source: impl Source,
    first: &Line,
    limit: Option<Duration>,
) -> Result<(), CaptureError> {
    stop_on_interrupt();
    let (mut session, packets) = Session::start(source, DEFAULT_QUEUE_CAPACITY)?;
    let deadline = limit.map(|limit| Instant::now() + limit);
    let mut streams = StreamTable::new(MetricsConfig::default());

    // A closed pipe, as with `| head`, ends the session like an interrupt does.
    let mut open = print(first);
    while open
        && !INTERRUPTED.load(Ordering::Relaxed)
        && deadline.is_none_or(|deadline| Instant::now() < deadline)
    {
        match packets.recv_timeout(Duration::from_millis(50)) {
            Ok(packet) => open = print(&observe(&mut streams, packet)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let stats = session.stop();
    let ended = session.elapsed();
    for packet in packets {
        open = open && print(&observe(&mut streams, packet));
    }
    let failure = match &stats.state {
        SessionState::Failed { error } => Some(error.clone()),
        _ => None,
    };
    if open {
        print(&Line::Summary {
            stats,
            metrics: streams.snapshot(ended),
        });
    }
    failure.map_or(Ok(()), Err)
}

fn observe(streams: &mut StreamTable, packet: Packet) -> Line {
    let decoded = streams.observe(&packet.flow, packet.at, &packet.payload);
    let (d1, d1_error) = match decoded {
        Ok(frame) => (Some(frame), None),
        Err(error) => (None, Some(error)),
    };
    Line::Packet {
        packet,
        d1,
        d1_error,
    }
}

/// False when stdout is closed.
pub(crate) fn print(line: &impl Serialize) -> bool {
    writeln!(io::stdout(), "{}", to_json(line)).is_ok()
}

fn stop_on_interrupt() {
    extern "C" fn interrupted(_: libc::c_int) {
        INTERRUPTED.store(true, Ordering::Relaxed);
        // SAFETY: signal is async-signal-safe. A second Ctrl-C then ends the process.
        unsafe { libc::signal(libc::SIGINT, libc::SIG_DFL) };
    }
    let handler = interrupted as extern "C" fn(libc::c_int);
    // SAFETY: the handler only stores an atomic and calls an async-signal-safe function.
    unsafe { libc::signal(libc::SIGINT, handler as libc::sighandler_t) };
}
