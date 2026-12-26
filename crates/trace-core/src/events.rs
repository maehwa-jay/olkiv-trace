//! The event log: one line for each change of a state that TRACE already knows, kept by the
//! UI and saved with a diagnosis. Nothing here measures anything.
//!
//! An event says what changed, never why. A ping without a reply is not a lost packet, and
//! an adapter that went away is not a broken cable.

use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

use crate::diagnosis::Provider;

/// The UI keeps this many, the newest ones, and counts the rest as dropped.
pub const MAX_EVENTS: usize = 500;
/// Longest adapter name or error code that an event carries.
pub const MAX_TEXT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PortOutcome {
    Open,
    Refused,
    TimedOut,
    Unreachable,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Event {
    CaptureStarted {
        provider: Provider,
        interface: Option<String>,
    },
    CaptureStopped,
    /// The first datagram of the capture.
    UdpFirst,
    /// Valid D1 arrives, at the start or again after a pause.
    ValidD1,
    /// Every stream went quiet.
    UdpStopped,
    /// UDP arrives, but no valid D1.
    NoValidD1,
    /// The total of checksum errors of the capture so far.
    D1Errors {
        count: u64,
    },
    AdapterLost {
        name: String,
    },
    AdapterBack {
        name: String,
    },
    /// Held for a change of the adapter settings.
    CaptureHeld,
    CaptureResumed,
    PermissionDenied,
    CaptureFailed {
        error: String,
    },
    StartRefused {
        error: String,
    },
    PingReplied {
        address: Ipv4Addr,
        rtt_ms: f64,
    },
    PingNoReply {
        address: Ipv4Addr,
    },
    PingSendFailed {
        address: Ipv4Addr,
        os_error: Option<i32>,
    },
    TcpPort {
        address: Ipv4Addr,
        port: u16,
        outcome: PortOutcome,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoggedEvent {
    pub unix_millis: u64,
    pub event: Event,
}

/// What the UI held when the diagnosis was saved.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventLog {
    /// Oldest first.
    pub entries: Vec<LoggedEvent>,
    /// Older events that did not fit.
    pub dropped: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EventLogError {
    TooManyEvents,
    /// A name or code that is empty, too long or not plain text, or a time out of order.
    MalformedEvent,
}

impl EventLog {
    /// Accepts only what the UI can produce.
    pub fn check(&self) -> Result<(), EventLogError> {
        if self.entries.len() > MAX_EVENTS {
            return Err(EventLogError::TooManyEvents);
        }
        let in_order = self
            .entries
            .windows(2)
            .all(|pair| pair[0].unix_millis <= pair[1].unix_millis);
        let texts_valid = self.entries.iter().all(|entry| match &entry.event {
            Event::CaptureStarted {
                interface: Some(name),
                ..
            }
            | Event::AdapterLost { name }
            | Event::AdapterBack { name } => is_name(name),
            Event::CaptureFailed { error } | Event::StartRefused { error } => is_code(error),
            Event::PingReplied { rtt_ms, .. } => rtt_ms.is_finite() && *rtt_ms >= 0.0,
            _ => true,
        });
        if in_order && texts_valid {
            Ok(())
        } else {
            Err(EventLogError::MalformedEvent)
        }
    }
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_TEXT && text.chars().all(|c| c.is_ascii_graphic())
}

fn is_code(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_TEXT
        && text
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(unix_millis: u64, event: Event) -> LoggedEvent {
        LoggedEvent { unix_millis, event }
    }

    #[test]
    fn a_log_from_the_ui_passes_and_serializes_with_stable_names() {
        let log = EventLog {
            entries: vec![
                at(
                    1,
                    Event::CaptureStarted {
                        provider: Provider::DirectUdp,
                        interface: Some("en8".into()),
                    },
                ),
                at(2, Event::AdapterLost { name: "en8".into() }),
                at(
                    2,
                    Event::CaptureFailed {
                        error: "INTERFACE_DOWN".into(),
                    },
                ),
                at(
                    3,
                    Event::TcpPort {
                        address: Ipv4Addr::new(192, 0, 2, 5),
                        port: 2222,
                        outcome: PortOutcome::TimedOut,
                    },
                ),
            ],
            dropped: 7,
        };
        assert_eq!(log.check(), Ok(()));
        let json = serde_json::to_value(&log).unwrap();
        assert_eq!(json["entries"][0]["event"]["code"], "CAPTURE_STARTED");
        assert_eq!(json["entries"][0]["event"]["provider"], "DIRECT_UDP");
        assert_eq!(json["entries"][3]["event"]["outcome"], "TIMED_OUT");
        assert_eq!(json["entries"][3]["unixMillis"], 3);
        assert_eq!(serde_json::from_value::<EventLog>(json).unwrap(), log);
    }

    #[test]
    fn too_many_or_malformed_events_are_refused() {
        let event = |n| at(n, Event::UdpFirst);
        let full = EventLog {
            entries: (0..MAX_EVENTS as u64).map(event).collect(),
            dropped: 0,
        };
        assert_eq!(full.check(), Ok(()));
        let mut over = full.clone();
        over.entries.push(event(MAX_EVENTS as u64));
        assert_eq!(over.check(), Err(EventLogError::TooManyEvents));

        let refused = [
            vec![event(2), event(1)],
            vec![at(
                1,
                Event::AdapterLost {
                    name: String::new(),
                },
            )],
            vec![at(
                1,
                Event::AdapterLost {
                    name: "en 8".into(),
                },
            )],
            vec![at(
                1,
                Event::AdapterLost {
                    name: "e".repeat(65),
                },
            )],
            vec![at(
                1,
                Event::CaptureFailed {
                    error: "down".into(),
                },
            )],
            vec![at(
                1,
                Event::StartRefused {
                    error: "A".repeat(65),
                },
            )],
            vec![at(
                1,
                Event::PingReplied {
                    address: Ipv4Addr::LOCALHOST,
                    rtt_ms: -1.0,
                },
            )],
        ];
        for entries in refused {
            let log = EventLog {
                entries,
                dropped: 0,
            };
            assert_eq!(log.check(), Err(EventLogError::MalformedEvent), "{log:?}");
        }
    }

    #[test]
    fn unknown_codes_and_fields_do_not_load() {
        let unknown = serde_json::json!({
            "entries": [{ "unixMillis": 1, "event": { "code": "FROM_THE_FUTURE" } }],
            "dropped": 0,
        });
        assert!(serde_json::from_value::<EventLog>(unknown).is_err());
        // Serde lets an extra field of a variant without fields pass, so these have fields.
        let extra = serde_json::json!({
            "entries": [{ "unixMillis": 1, "event": { "code": "D1_ERRORS", "count": 1, "why": "x" } }],
            "dropped": 0,
        });
        assert!(serde_json::from_value::<EventLog>(extra).is_err());
        let extra = serde_json::json!({
            "entries": [{ "unixMillis": 1, "event": { "code": "UDP_FIRST" }, "why": "x" }],
            "dropped": 0,
        });
        assert!(serde_json::from_value::<EventLog>(extra).is_err());
    }
}
