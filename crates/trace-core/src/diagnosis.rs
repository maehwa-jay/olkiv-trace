//! Six separate questions between the cable and the receiving application, each answered
//! from what was measured, with the evidence and the next thing to check.
//!
//! No stage is concluded from another one that does not show it. A silent capture point
//! says nothing about the sender, a missing ping reply is unknown, and packets at the
//! receiver host say nothing about the application there: only the operator can confirm
//! that it reacts.

use std::net::{Ipv4Addr, SocketAddrV4};

use serde::{Deserialize, Serialize};

use crate::ipv4::Ipv4Cidr;

/// How long a capture listens before silence counts as "not observed".
pub const SILENCE_MS: f64 = 5_000.0;
/// A reply older than this no longer describes the present network.
pub const REPLY_VALID_MS: f64 = 300_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Link {
    Up,
    Down,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Subnet {
    pub address: Ipv4Addr,
    pub prefix: Option<u8>,
}

/// The adapter of the capture, as macOS reports it now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "state",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AdapterFacts {
    /// The adapter list could not be read.
    Unreadable {
        name: String,
    },
    Absent {
        name: String,
    },
    Present {
        name: String,
        link: Link,
        speed_bps: Option<u64>,
        ipv4: Vec<Subnet>,
    },
}

/// A settled probe of the target through the adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProbeFacts {
    pub outcome: ProbeOutcome,
    pub unix_micros: u64,
    pub age_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ProbeOutcome {
    Replied {
        rtt_ms: f64,
    },
    /// Answered ARP after the probe, but not ICMP.
    ArpOnly,
    NoReply,
    SendFailed {
        os_error: Option<i32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Provider {
    DirectUdp,
    Pcap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CaptureState {
    Running,
    /// Held for an adapter change.
    Held,
    Ended,
    /// Ended by an error, or never started because of one.
    Failed,
    /// macOS refused access to the interface.
    PermissionDenied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PacketKind {
    D1,
    /// Has the D1 header, but not its length or checksum.
    InvalidD1,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LastPacket {
    pub kind: PacketKind,
    pub age_ms: f64,
}

/// The present or the last capture. After its end, ages count up to the end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptureFacts {
    pub provider: Provider,
    pub state: CaptureState,
    /// Time without interruption, so since the last time the capture was held.
    pub listened_ms: f64,
    pub received_packets: u64,
    pub last_packet: Option<LastPacket>,
    pub valid_packets: u64,
    pub checksum_errors: u64,
    pub last_valid_age_ms: Option<f64>,
    /// One entry for each D1 stream that is not stale: where its packets are addressed
    /// to, or `None` when macOS did not report it.
    pub stream_destinations: Vec<Option<Ipv4Addr>>,
    /// The running or the last relay of this capture.
    pub relay: Option<RelayFacts>,
}

/// What this Mac handed on to another device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelayFacts {
    pub destination: SocketAddrV4,
    pub running: bool,
    /// Datagrams that macOS accepted for sending. Not a receipt of the destination.
    pub sent: u64,
}

/// Where the capture observes, as stated by the operator. TRACE cannot verify it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CapturePoint {
    /// An ordinary switch port.
    SwitchPort,
    MirrorPort,
    Tap,
    SenderHost,
    ReceiverHost,
}

/// What the operator saw in the receiving application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OperatorAnswer {
    pub reacts: bool,
    pub unix_millis: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Observations {
    pub adapter: Option<AdapterFacts>,
    /// The device to reach, as typed.
    pub target: Option<String>,
    pub probe: Option<ProbeFacts>,
    pub capture: Option<CaptureFacts>,
    pub capture_point: Option<CapturePoint>,
    pub application: Option<OperatorAnswer>,
}

/// In the order in which to work through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Stage {
    Link,
    Reachability,
    Udp,
    D1,
    ReceiverHost,
    Application,
}

impl Stage {
    /// In their order.
    pub const ALL: [Self; 6] = [
        Self::Link,
        Self::Reachability,
        Self::Udp,
        Self::D1,
        Self::ReceiverHost,
        Self::Application,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Confirmed,
    /// Something speaks against it. It does not name a cause.
    Failed,
    Unknown,
}

/// What the status rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Certainty {
    /// Measured here, or reported by macOS.
    Observed,
    /// Concluded from a measurement and something that TRACE cannot verify.
    Inferred,
    /// Stated by the operator.
    Operator,
    NotObserved,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Evidence {
    NoAdapterChosen,
    AdapterUnreadable {
        name: String,
    },
    AdapterAbsent {
        name: String,
    },
    LinkUp {
        name: String,
        speed_bps: Option<u64>,
    },
    LinkDown {
        name: String,
    },
    LinkUnknown {
        name: String,
    },

    NoTarget,
    NoAddress {
        name: String,
    },
    OffSubnet {
        address: Ipv4Addr,
        name: String,
    },
    NotProbed {
        address: Ipv4Addr,
    },
    Replied {
        address: Ipv4Addr,
        rtt_ms: f64,
        unix_micros: u64,
    },
    ArpOnly {
        address: Ipv4Addr,
        unix_micros: u64,
    },
    NoReply {
        address: Ipv4Addr,
        unix_micros: u64,
    },
    SendFailed {
        address: Ipv4Addr,
        os_error: Option<i32>,
        unix_micros: u64,
    },
    /// The answer above no longer counts.
    AnswerOutdated,
    AnswerBeforeLinkLoss,

    NoCapture,
    PermissionDenied,
    CaptureFailed,
    CaptureHeld,
    CaptureEnded,
    /// Too early to call it silence.
    Waiting {
        listened_ms: f64,
    },
    UdpReceived {
        packets: u64,
        age_ms: f64,
    },
    UdpNone {
        listened_ms: f64,
    },
    UdpSilent {
        packets: u64,
        age_ms: f64,
    },

    UdpNotCurrent,
    ValidD1 {
        packets: u64,
        streams: usize,
        age_ms: f64,
    },
    D1Silent {
        age_ms: f64,
    },
    NoValidD1 {
        packets: u64,
    },
    D1Stopped {
        age_ms: f64,
    },
    MalformedD1,
    NotD1,
    ChecksumErrors {
        count: u64,
    },

    PointNotStated,
    PointElsewhere {
        point: CapturePoint,
    },
    PointAtReceiver,
    ArrivedAtReceiver,
    AddressedElsewhere,
    NothingAtReceiver,
    NoValidD1AtReceiver,
    ReceiverNotSettled,
    /// The receiver is the destination of the relay, not this Mac.
    RelayedOn {
        destination: SocketAddrV4,
        sent: u64,
    },

    OperatorConfirmed {
        unix_millis: u64,
    },
    OperatorDenied {
        unix_millis: u64,
    },
    OperatorNotAsked,
    HostIsNotApplication,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NextStep {
    /// Nothing can be concluded here before the stage above is settled.
    SettleEarlierStage,
    ChooseAdapter,
    ConnectAdapter,
    CheckCable,
    EnterTarget,
    CheckIpSettings,
    PingTarget,
    /// No reply is no proof of absence.
    LookForOtherEvidence,
    StartCapture,
    KeepWaiting,
    GrantCaptureAccess,
    UseDirectUdp,
    CheckCaptureError,
    CheckSenderOutput,
    SendToThisMac,
    CheckFirewall,
    CheckPortFilter,
    UseMirrorOrTap,
    CheckPort,
    CheckSenderFormat,
    InspectPacket,
    StatePoint,
    CaptureAtReceiver,
    CheckReceiverAddress,
    CheckRelay,
    AskOperator,
    CheckApplicationPort,
    CheckApplicationCamera,
    CheckApplicationCoordinates,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageReport {
    pub stage: Stage,
    pub status: Status,
    pub certainty: Certainty,
    /// Never empty. The decisive one is first.
    pub evidence: Vec<Evidence>,
    /// In the order in which to try them. Empty only for a confirmed stage.
    pub next: Vec<NextStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    /// In the order of [`Stage`].
    pub stages: [StageReport; 6],
    /// Where to continue: the first failed stage, or else the first unknown one after
    /// the last confirmed one. `None` once the operator has confirmed the
    /// application and nothing failed. Earlier stages can still be unknown then.
    pub focus: Option<Stage>,
}

pub fn diagnose(seen: &Observations) -> Diagnosis {
    let link = link(seen);
    let reachability = reachability(seen);
    let udp = udp(seen);
    let d1 = d1(seen, udp.status);
    let receiver = receiver_host(seen, udp.status, d1.status);
    let application = application(seen, receiver.status);
    let stages = [link, reachability, udp, d1, receiver, application];
    Diagnosis {
        focus: focus(&stages),
        stages,
    }
}

fn focus(stages: &[StageReport]) -> Option<Stage> {
    let failed = stages.iter().find(|report| report.status == Status::Failed);
    let after_confirmed = stages
        .iter()
        .rposition(|report| report.status == Status::Confirmed)
        .map_or(0, |last| last + 1);
    failed
        .or(stages.get(after_confirmed))
        .map(|report| report.stage)
}

/// A finding before it is tied to its stage.
struct Finding(Status, Certainty, Vec<Evidence>, Vec<NextStep>);

impl Finding {
    fn at(self, stage: Stage) -> StageReport {
        let Self(status, certainty, evidence, next) = self;
        StageReport {
            stage,
            status,
            certainty,
            evidence,
            next,
        }
    }
}

fn confirmed(certainty: Certainty, evidence: Vec<Evidence>) -> Finding {
    Finding(Status::Confirmed, certainty, evidence, vec![])
}

fn failed(certainty: Certainty, evidence: Vec<Evidence>, next: Vec<NextStep>) -> Finding {
    Finding(Status::Failed, certainty, evidence, next)
}

fn unknown(evidence: Vec<Evidence>, next: Vec<NextStep>) -> Finding {
    Finding(Status::Unknown, Certainty::NotObserved, evidence, next)
}

fn link(seen: &Observations) -> StageReport {
    use Certainty::Observed;
    let finding = match &seen.adapter {
        None => unknown(
            vec![Evidence::NoAdapterChosen],
            vec![NextStep::ChooseAdapter],
        ),
        Some(AdapterFacts::Unreadable { name }) => unknown(
            vec![Evidence::AdapterUnreadable { name: name.clone() }],
            vec![NextStep::CheckCable],
        ),
        Some(AdapterFacts::Absent { name }) => failed(
            Observed,
            vec![Evidence::AdapterAbsent { name: name.clone() }],
            vec![NextStep::ConnectAdapter],
        ),
        Some(AdapterFacts::Present {
            name,
            link,
            speed_bps,
            ..
        }) => {
            let name = name.clone();
            match link {
                Link::Up => confirmed(
                    Observed,
                    vec![Evidence::LinkUp {
                        name,
                        speed_bps: *speed_bps,
                    }],
                ),
                Link::Down => failed(
                    Observed,
                    vec![Evidence::LinkDown { name }],
                    vec![NextStep::CheckCable],
                ),
                Link::Unknown => unknown(
                    vec![Evidence::LinkUnknown { name }],
                    vec![NextStep::CheckCable],
                ),
            }
        }
    };
    finding.at(Stage::Link)
}

/// Direct reachability through the adapter. A route over a gateway is not examined.
fn reachability(seen: &Observations) -> StageReport {
    use Certainty::{Inferred, Observed};
    let target = seen.target.as_deref().map(str::trim).map(str::parse);
    let Some(Ok(address)) = target else {
        return unknown(vec![Evidence::NoTarget], vec![NextStep::EnterTarget])
            .at(Stage::Reachability);
    };
    if let Some(AdapterFacts::Present { name, ipv4, .. }) = &seen.adapter {
        if ipv4.is_empty() {
            return failed(
                Observed,
                vec![Evidence::NoAddress { name: name.clone() }],
                vec![NextStep::CheckIpSettings],
            )
            .at(Stage::Reachability);
        }
        // A subnet that is not known could hold the target.
        let outside = ipv4.iter().all(|subnet| {
            subnet
                .prefix
                .and_then(|prefix| Ipv4Cidr::new(subnet.address, prefix))
                .is_some_and(|subnet| !subnet.contains(address))
        });
        if outside {
            return failed(
                Inferred,
                vec![Evidence::OffSubnet {
                    address,
                    name: name.clone(),
                }],
                vec![NextStep::CheckIpSettings],
            )
            .at(Stage::Reachability);
        }
    }
    let Some(probe) = &seen.probe else {
        return unknown(
            vec![Evidence::NotProbed { address }],
            vec![NextStep::PingTarget],
        )
        .at(Stage::Reachability);
    };

    let unix_micros = probe.unix_micros;
    let (certainty, answer) = match probe.outcome {
        ProbeOutcome::Replied { rtt_ms } => (
            Observed,
            Evidence::Replied {
                address,
                rtt_ms,
                unix_micros,
            },
        ),
        // Another device can answer ARP in place of the target.
        ProbeOutcome::ArpOnly => (
            Inferred,
            Evidence::ArpOnly {
                address,
                unix_micros,
            },
        ),
        ProbeOutcome::NoReply => {
            return unknown(
                vec![Evidence::NoReply {
                    address,
                    unix_micros,
                }],
                vec![NextStep::LookForOtherEvidence, NextStep::CheckIpSettings],
            )
            .at(Stage::Reachability);
        }
        ProbeOutcome::SendFailed { os_error } => {
            return unknown(
                vec![Evidence::SendFailed {
                    address,
                    os_error,
                    unix_micros,
                }],
                vec![NextStep::CheckIpSettings, NextStep::PingTarget],
            )
            .at(Stage::Reachability);
        }
    };
    let link_lost = matches!(
        seen.adapter,
        Some(
            AdapterFacts::Absent { .. }
                | AdapterFacts::Present {
                    link: Link::Down,
                    ..
                }
        )
    );
    let again = vec![NextStep::PingTarget];
    let finding = if link_lost {
        unknown(vec![Evidence::AnswerBeforeLinkLoss, answer], again)
    } else if probe.age_ms > REPLY_VALID_MS {
        unknown(vec![Evidence::AnswerOutdated, answer], again)
    } else {
        confirmed(certainty, vec![answer])
    };
    finding.at(Stage::Reachability)
}

/// Whether UDP arrives at the capture point.
fn udp(seen: &Observations) -> StageReport {
    use Certainty::Observed;
    let Some(capture) = &seen.capture else {
        return unknown(vec![Evidence::NoCapture], vec![NextStep::StartCapture]).at(Stage::Udp);
    };
    let &CaptureFacts {
        provider,
        state,
        listened_ms,
        received_packets: packets,
        ..
    } = capture;
    let ended = match state {
        CaptureState::Running => None,
        CaptureState::Ended => Some(Evidence::CaptureEnded),
        CaptureState::Failed => Some(Evidence::CaptureFailed),
        CaptureState::Held => {
            return unknown(vec![Evidence::CaptureHeld], vec![NextStep::KeepWaiting])
                .at(Stage::Udp);
        }
        CaptureState::PermissionDenied => {
            return unknown(
                vec![Evidence::PermissionDenied],
                vec![NextStep::GrantCaptureAccess, NextStep::UseDirectUdp],
            )
            .at(Stage::Udp);
        }
    };

    let last_age = capture.last_packet.map(|packet| packet.age_ms);
    let current = last_age.filter(|&age| age < SILENCE_MS);
    let mut finding = if let Some(age_ms) = current {
        confirmed(Observed, vec![Evidence::UdpReceived { packets, age_ms }])
    } else if state == CaptureState::Failed {
        return unknown(
            vec![Evidence::CaptureFailed],
            vec![NextStep::CheckCaptureError, NextStep::StartCapture],
        )
        .at(Stage::Udp);
    } else if listened_ms < SILENCE_MS || (last_age.is_none() && packets > 0) {
        // The second case has packets that are not described, so it is not silence.
        let next = match state {
            CaptureState::Running => NextStep::KeepWaiting,
            _ => NextStep::StartCapture,
        };
        unknown(vec![Evidence::Waiting { listened_ms }], vec![next])
    } else {
        let silence = match last_age {
            Some(age_ms) => Evidence::UdpSilent { packets, age_ms },
            None => Evidence::UdpNone { listened_ms },
        };
        failed(Observed, vec![silence], silence_steps(provider, seen))
    };
    finding.2.extend(ended);
    finding.at(Stage::Udp)
}

fn silence_steps(provider: Provider, seen: &Observations) -> Vec<NextStep> {
    let mut next = vec![NextStep::CheckSenderOutput];
    match provider {
        Provider::DirectUdp => next.extend([NextStep::SendToThisMac, NextStep::CheckFirewall]),
        Provider::Pcap => {
            next.push(NextStep::CheckPortFilter);
            // Between two other hosts, an ordinary port stays silent by design.
            if matches!(seen.capture_point, None | Some(CapturePoint::SwitchPort)) {
                next.insert(0, NextStep::UseMirrorOrTap);
            }
        }
    }
    next
}

/// Whether valid D1 arrives at the capture point.
fn d1(seen: &Observations, udp: Status) -> StageReport {
    use Certainty::Observed;
    let capture = match &seen.capture {
        Some(capture) if udp == Status::Confirmed => capture,
        _ => {
            return unknown(
                vec![Evidence::UdpNotCurrent],
                vec![NextStep::SettleEarlierStage],
            )
            .at(Stage::D1);
        }
    };
    let errors = (capture.checksum_errors > 0).then_some(Evidence::ChecksumErrors {
        count: capture.checksum_errors,
    });
    let streams = capture.stream_destinations.len();
    let last_kind = capture.last_packet.map(|packet| packet.kind);

    let mut finding = match capture.last_valid_age_ms {
        Some(age_ms) if streams > 0 => {
            let mut finding = confirmed(
                Observed,
                vec![Evidence::ValidD1 {
                    packets: capture.valid_packets,
                    streams,
                    age_ms,
                }],
            );
            if errors.is_some() {
                finding.3 = vec![NextStep::InspectPacket, NextStep::CheckSenderFormat];
            }
            finding
        }
        // The newest packet was valid, so the stream fell silent. That is not a defect
        // of the data.
        Some(age_ms) if last_kind == Some(PacketKind::D1) => unknown(
            vec![Evidence::D1Silent { age_ms }],
            vec![NextStep::CheckSenderOutput],
        ),
        last_valid => {
            let decisive = match last_valid {
                Some(age_ms) => Evidence::D1Stopped { age_ms },
                None => Evidence::NoValidD1 {
                    packets: capture.received_packets,
                },
            };
            let malformed = errors.is_some() || last_kind == Some(PacketKind::InvalidD1);
            let (kind, next) = match malformed {
                true => (
                    Evidence::MalformedD1,
                    vec![NextStep::InspectPacket, NextStep::CheckSenderFormat],
                ),
                false => (
                    Evidence::NotD1,
                    vec![NextStep::CheckPort, NextStep::CheckSenderFormat],
                ),
            };
            failed(Observed, vec![decisive, kind], next)
        }
    };
    finding.2.extend(errors);
    finding.at(Stage::D1)
}

/// Whether valid D1 arrives at the host of the receiving application. This needs a
/// capture on that host, and only the operator knows where the capture is. With a relay the
/// receiver is another device, whatever was stated, and nothing here shows what it gets.
fn receiver_host(seen: &Observations, udp: Status, d1: Status) -> StageReport {
    use Certainty::Inferred;
    if let Some(RelayFacts {
        destination,
        running,
        sent,
    }) = seen.capture.as_ref().and_then(|capture| capture.relay)
    {
        let mut next = vec![NextStep::CaptureAtReceiver];
        if !running || sent == 0 {
            next.insert(0, NextStep::CheckRelay);
        }
        return unknown(vec![Evidence::RelayedOn { destination, sent }], next)
            .at(Stage::ReceiverHost);
    }
    let finding = match seen.capture_point {
        None => unknown(
            vec![Evidence::PointNotStated],
            vec![NextStep::StatePoint, NextStep::CaptureAtReceiver],
        ),
        Some(CapturePoint::ReceiverHost) => match (udp, d1) {
            (_, Status::Confirmed) if addressed_here(seen) => confirmed(
                Inferred,
                vec![Evidence::ArrivedAtReceiver, Evidence::PointAtReceiver],
            ),
            (_, Status::Confirmed) => unknown(
                vec![Evidence::AddressedElsewhere, Evidence::PointAtReceiver],
                vec![NextStep::CheckReceiverAddress],
            ),
            (_, Status::Failed) => failed(
                Inferred,
                vec![Evidence::NoValidD1AtReceiver, Evidence::PointAtReceiver],
                vec![NextStep::CheckPort, NextStep::CheckSenderOutput],
            ),
            (Status::Failed, _) => failed(
                Inferred,
                vec![Evidence::NothingAtReceiver, Evidence::PointAtReceiver],
                vec![NextStep::CheckReceiverAddress, NextStep::CheckSenderOutput],
            ),
            _ => unknown(
                vec![Evidence::ReceiverNotSettled, Evidence::PointAtReceiver],
                vec![NextStep::SettleEarlierStage],
            ),
        },
        Some(point) => unknown(
            vec![Evidence::PointElsewhere { point }],
            vec![NextStep::CaptureAtReceiver],
        ),
    };
    finding.at(Stage::ReceiverHost)
}

/// Whether a current stream is addressed to this Mac. A socket gets nothing else, but a
/// passive capture also sees what passes by or leaves.
fn addressed_here(seen: &Observations) -> bool {
    let Some(capture) = &seen.capture else {
        return false;
    };
    if capture.provider == Provider::DirectUdp {
        return true;
    }
    let Some(AdapterFacts::Present { ipv4, .. }) = &seen.adapter else {
        return false;
    };
    capture.stream_destinations.iter().flatten().any(|&to| {
        to.is_broadcast()
            || ipv4.iter().any(|subnet| {
                to == subnet.address
                    || subnet
                        .prefix
                        .and_then(|prefix| Ipv4Cidr::new(subnet.address, prefix))
                        .is_some_and(|subnet| subnet.is_edge(to) && to == subnet.broadcast())
            })
    })
}

/// `receiver` adds an explanation, but never decides anything here.
fn application(seen: &Observations, receiver: Status) -> StageReport {
    let finding = match seen.application {
        Some(OperatorAnswer {
            reacts: true,
            unix_millis,
        }) => confirmed(
            Certainty::Operator,
            vec![Evidence::OperatorConfirmed { unix_millis }],
        ),
        Some(OperatorAnswer {
            reacts: false,
            unix_millis,
        }) => {
            let mut next = vec![
                NextStep::CheckApplicationPort,
                NextStep::CheckApplicationCamera,
                NextStep::CheckFirewall,
                NextStep::CheckApplicationCoordinates,
            ];
            if receiver != Status::Confirmed {
                next.insert(0, NextStep::CaptureAtReceiver);
            }
            failed(
                Certainty::Operator,
                vec![Evidence::OperatorDenied { unix_millis }],
                next,
            )
        }
        None => {
            let mut evidence = vec![Evidence::OperatorNotAsked];
            if receiver == Status::Confirmed {
                evidence.push(Evidence::HostIsNotApplication);
            }
            unknown(evidence, vec![NextStep::AskOperator])
        }
    };
    finding.at(Stage::Application)
}
