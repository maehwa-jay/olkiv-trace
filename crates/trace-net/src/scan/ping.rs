//! A ping of one address, repeated until it is cancelled or its time is over.

use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{
    POLL_INTERVAL, REPLY_TIMEOUT, Report, SEND_INTERVAL, ScanState, Transport, as_millis, lock,
    require_direct, rest, socket_failed, unix_micros,
};

/// One request at a time: a request is settled before the next one is due.
pub const PING_INTERVAL: Duration = Duration::from_secs(1);
/// No request is sent later than this after the first one.
pub const MAX_PING_DURATION: Duration = Duration::from_secs(600);

const _: () = assert!(REPLY_TIMEOUT.as_nanos() <= PING_INTERVAL.as_nanos());

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PingRequest {
    /// BSD name.
    pub interface: String,
    /// One IPv4 address.
    pub address: String,
}

/// What the user is asked to approve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingOffer {
    /// Starts exactly this ping, once.
    pub token: String,
    pub interface: String,
    pub address: Ipv4Addr,
    pub expires_in_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingReport {
    pub scan_id: u64,
    pub interface: String,
    pub address: Ipv4Addr,
    #[serde(flatten)]
    pub state: ScanState,
    /// Requests that macOS accepted, including one that still waits for its answer.
    pub sent: u32,
    pub replied: u32,
    /// `None` without a reply.
    pub rtt: Option<RttSummary>,
    /// One for each settled request, in the order of sending.
    pub samples: Vec<PingSample>,
    #[serde(skip)]
    rtt_sum: Duration,
}

/// Upper bounds, like every round trip time here.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RttSummary {
    #[serde(rename = "minMs", serialize_with = "as_millis")]
    pub min: Duration,
    #[serde(rename = "avgMs", serialize_with = "as_millis")]
    pub avg: Duration,
    #[serde(rename = "maxMs", serialize_with = "as_millis")]
    pub max: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingSample {
    /// Time of the request since the start of the ping.
    #[serde(rename = "atMs", serialize_with = "as_millis")]
    pub at: Duration,
    /// Wall clock time of the outcome.
    pub unix_micros: u64,
    #[serde(flatten)]
    pub outcome: PingOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum PingOutcome {
    Replied {
        #[serde(rename = "rttMs", serialize_with = "as_millis")]
        rtt: Duration,
    },
    /// Not proof of a loss: the device may ignore pings or answer late.
    NoReply,
    /// The request never left this Mac.
    SendFailed { os_error: Option<i32> },
    /// The ping ended while the answer was still awaited.
    Interrupted,
}

impl PingReport {
    /// Of a ping that has just started.
    pub fn new(scan_id: u64, interface: String, address: Ipv4Addr) -> Self {
        Self {
            scan_id,
            interface,
            address,
            state: ScanState::Running,
            sent: 0,
            replied: 0,
            rtt: None,
            samples: Vec::new(),
            rtt_sum: Duration::ZERO,
        }
    }

    fn settle(&mut self, at: Duration, outcome: PingOutcome) {
        if let PingOutcome::Replied { rtt } = outcome {
            self.replied += 1;
            self.rtt_sum += rtt;
            let (min, max) = self.rtt.map_or((rtt, rtt), |known| (known.min, known.max));
            self.rtt = Some(RttSummary {
                min: min.min(rtt),
                avg: self.rtt_sum / self.replied,
                max: max.max(rtt),
            });
        }
        self.samples.push(PingSample {
            at,
            unix_micros: unix_micros(),
            outcome,
        });
    }
}

impl Report for PingReport {
    fn state(&mut self) -> &mut ScanState {
        &mut self.state
    }
}

pub(super) fn run(
    address: Ipv4Addr,
    mut transport: impl Transport,
    cancel: &AtomicBool,
    report: &Mutex<PingReport>,
) -> ScanState {
    let began = transport.now();
    let mut next_send = began;
    let mut last_send = None;
    let mut waiting: Option<(u16, Duration)> = None;
    let mut seq = 0u16;

    let end = loop {
        if cancel.load(Ordering::Relaxed) {
            break ScanState::Cancelled;
        }
        let now = transport.now();
        if waiting.is_none() {
            if next_send.saturating_sub(began) >= MAX_PING_DURATION
                || now.saturating_sub(began) >= MAX_PING_DURATION
            {
                break ScanState::Completed;
            }
            if now >= next_send {
                // Again for each request, because routes can change after the approval.
                if let Err(error) = require_direct(transport.is_direct(address), address) {
                    break ScanState::Failed { error };
                }
                let sent_at = transport.now();
                let sent = transport.send_echo(address, seq);
                // From the end of the call, so a stalled app never sends faster to catch up.
                let after = transport.now();
                next_send = after + PING_INTERVAL;
                last_send = Some(after);
                match sent {
                    Ok(()) => {
                        lock(report).sent += 1;
                        waiting = Some((seq, sent_at));
                    }
                    Err(error) => {
                        let os_error = error.raw_os_error();
                        let outcome = PingOutcome::SendFailed { os_error };
                        lock(report).settle(sent_at - began, outcome);
                    }
                }
                seq += 1;
                continue;
            }
        }

        let due = waiting.map_or(next_send, |(_, sent_at)| sent_at + REPLY_TIMEOUT);
        let reply = match transport.receive(POLL_INTERVAL.min(due.saturating_sub(now))) {
            Ok(reply) => reply,
            Err(error) => {
                break ScanState::Failed {
                    error: socket_failed(error),
                };
            }
        };
        let Some((expected, sent_at)) = waiting else {
            // An answer after its time is already counted as none.
            continue;
        };
        let now = transport.now();
        let outcome = match reply {
            Some(reply) if (reply.from, reply.seq) == (address, expected) => {
                let rtt = now.saturating_sub(sent_at);
                PingOutcome::Replied { rtt }
            }
            Some(_) => continue,
            // Only when no reply is waiting, so a stalled app does not miss one that came
            // in time.
            None if now.saturating_sub(sent_at) >= REPLY_TIMEOUT => PingOutcome::NoReply,
            None => continue,
        };
        waiting = None;
        lock(report).settle(sent_at - began, outcome);
    };

    if let Some((_, sent_at)) = waiting {
        lock(report).settle(sent_at - began, PingOutcome::Interrupted);
    }
    if let Some(last_send) = last_send {
        rest(&mut transport, last_send + SEND_INTERVAL);
    }
    end
}
