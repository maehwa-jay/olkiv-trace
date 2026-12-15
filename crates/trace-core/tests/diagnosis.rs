//! Every stage as confirmed, failed and unknown, and what no stage may conclude.

use std::net::{Ipv4Addr, SocketAddrV4};

use serde_json::{Value, json};
use trace_core::diagnosis::{
    AdapterFacts, CaptureFacts, CapturePoint, CaptureState, Certainty, Diagnosis, Evidence,
    LastPacket, Link, NextStep, Observations, OperatorAnswer, PacketKind, ProbeFacts, ProbeOutcome,
    Provider, REPLY_VALID_MS, RelayFacts, SILENCE_MS, Stage, StageReport, Status, Subnet, diagnose,
};

const HERE: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 10);
const DEVICE: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 20);
const AT: u64 = 1_797_348_170_342_920;

fn name() -> String {
    "en7".into()
}

fn adapter(link: Link) -> AdapterFacts {
    AdapterFacts::Present {
        name: name(),
        link,
        speed_bps: Some(1_000_000_000),
        ipv4: vec![Subnet {
            address: HERE,
            prefix: Some(24),
        }],
    }
}

fn probe(outcome: ProbeOutcome) -> ProbeFacts {
    ProbeFacts {
        outcome,
        unix_micros: AT,
        age_ms: 1000.0,
    }
}

/// A running capture with one current D1 stream to this Mac.
fn capture() -> CaptureFacts {
    CaptureFacts {
        provider: Provider::DirectUdp,
        state: CaptureState::Running,
        listened_ms: 60_000.0,
        received_packets: 3600,
        last_packet: Some(LastPacket {
            kind: PacketKind::D1,
            age_ms: 8.0,
        }),
        valid_packets: 3600,
        checksum_errors: 0,
        last_valid_age_ms: Some(8.0),
        stream_destinations: vec![Some(HERE)],
        relay: None,
    }
}

/// Nothing has arrived since the start.
fn quiet(listened_ms: f64) -> CaptureFacts {
    CaptureFacts {
        listened_ms,
        received_packets: 0,
        last_packet: None,
        valid_packets: 0,
        last_valid_age_ms: None,
        stream_destinations: vec![],
        ..capture()
    }
}

/// UDP arrives, but never valid D1.
fn without_d1(kind: PacketKind, checksum_errors: u64) -> CaptureFacts {
    CaptureFacts {
        last_packet: Some(LastPacket { kind, age_ms: 8.0 }),
        valid_packets: 0,
        checksum_errors,
        last_valid_age_ms: None,
        stream_destinations: vec![],
        ..capture()
    }
}

/// Everything that TRACE itself can measure is in order.
fn all_measured() -> Observations {
    Observations {
        adapter: Some(adapter(Link::Up)),
        target: Some(DEVICE.to_string()),
        probe: Some(probe(ProbeOutcome::Replied { rtt_ms: 0.4 })),
        capture: Some(capture()),
        capture_point: Some(CapturePoint::ReceiverHost),
        application: None,
    }
}

fn captured(capture: CaptureFacts) -> Observations {
    Observations {
        capture: Some(capture),
        ..all_measured()
    }
}

fn at(seen: &Observations, stage: Stage) -> StageReport {
    let reports = diagnose(seen).stages;
    let report = reports.iter().find(|report| report.stage == stage);
    report.unwrap().clone()
}

#[track_caller]
fn assert_stage(
    seen: &Observations,
    stage: Stage,
    status: Status,
    certainty: Certainty,
) -> StageReport {
    let report = at(seen, stage);
    assert_eq!(
        (report.status, report.certainty),
        (status, certainty),
        "{report:?}"
    );
    report
}

#[track_caller]
fn assert_unknown(seen: &Observations, stage: Stage) -> StageReport {
    assert_stage(seen, stage, Status::Unknown, Certainty::NotObserved)
}

#[test]
fn without_any_observation_every_stage_is_unknown() {
    let Diagnosis { stages, focus } = diagnose(&Observations::default());
    let order = stages.each_ref().map(|report| report.stage);
    assert_eq!(
        order,
        [
            Stage::Link,
            Stage::Reachability,
            Stage::Udp,
            Stage::D1,
            Stage::ReceiverHost,
            Stage::Application,
        ]
    );
    for report in &stages {
        assert_eq!(report.status, Status::Unknown, "{report:?}");
        assert_eq!(report.certainty, Certainty::NotObserved, "{report:?}");
    }
    assert_eq!(focus, Some(Stage::Link));
}

#[test]
fn link_confirmed_failed_and_unknown() {
    let with = |adapter| Observations {
        adapter,
        ..all_measured()
    };
    let up = assert_stage(
        &with(Some(adapter(Link::Up))),
        Stage::Link,
        Status::Confirmed,
        Certainty::Observed,
    );
    assert_eq!(
        up.evidence,
        [Evidence::LinkUp {
            name: name(),
            speed_bps: Some(1_000_000_000)
        }]
    );
    for (facts, evidence, step) in [
        (
            adapter(Link::Down),
            Evidence::LinkDown { name: name() },
            NextStep::CheckCable,
        ),
        (
            AdapterFacts::Absent { name: name() },
            Evidence::AdapterAbsent { name: name() },
            NextStep::ConnectAdapter,
        ),
    ] {
        let report = assert_stage(
            &with(Some(facts)),
            Stage::Link,
            Status::Failed,
            Certainty::Observed,
        );
        assert_eq!((report.evidence, report.next), (vec![evidence], vec![step]));
    }
    for (facts, evidence) in [
        (None, Evidence::NoAdapterChosen),
        (
            Some(adapter(Link::Unknown)),
            Evidence::LinkUnknown { name: name() },
        ),
        (
            Some(AdapterFacts::Unreadable { name: name() }),
            Evidence::AdapterUnreadable { name: name() },
        ),
    ] {
        let report = assert_unknown(&with(facts), Stage::Link);
        assert_eq!(report.evidence, [evidence]);
    }
}

#[test]
fn reachability_is_confirmed_by_an_answer() {
    let replied = assert_stage(
        &all_measured(),
        Stage::Reachability,
        Status::Confirmed,
        Certainty::Observed,
    );
    assert_eq!(
        replied.evidence,
        [Evidence::Replied {
            address: DEVICE,
            rtt_ms: 0.4,
            unix_micros: AT
        }]
    );
    let arp = Observations {
        probe: Some(probe(ProbeOutcome::ArpOnly)),
        ..all_measured()
    };
    assert_stage(
        &arp,
        Stage::Reachability,
        Status::Confirmed,
        Certainty::Inferred,
    );
}

#[test]
fn reachability_fails_only_for_the_settings_of_this_mac() {
    let with = |ipv4| Observations {
        adapter: Some(AdapterFacts::Present {
            name: name(),
            link: Link::Up,
            speed_bps: None,
            ipv4,
        }),
        ..all_measured()
    };
    let subnet = |prefix| Subnet {
        address: Ipv4Addr::new(198, 51, 100, 1),
        prefix,
    };
    let off = assert_stage(
        &with(vec![subnet(Some(24))]),
        Stage::Reachability,
        Status::Failed,
        Certainty::Inferred,
    );
    assert_eq!(
        off.evidence,
        [Evidence::OffSubnet {
            address: DEVICE,
            name: name()
        }]
    );
    assert_stage(
        &with(vec![]),
        Stage::Reachability,
        Status::Failed,
        Certainty::Observed,
    );
    // A second subnet that holds the target, or one that is not known, is enough.
    let home = Subnet {
        address: HERE,
        prefix: Some(24),
    };
    for ipv4 in [vec![subnet(Some(24)), home], vec![subnet(None)]] {
        let report = at(&with(ipv4), Stage::Reachability);
        assert_eq!(report.status, Status::Confirmed);
    }
}

#[test]
fn a_missing_answer_is_unknown_and_never_a_failure() {
    for outcome in [
        ProbeOutcome::NoReply,
        ProbeOutcome::SendFailed { os_error: Some(65) },
    ] {
        let seen = Observations {
            probe: Some(probe(outcome)),
            ..all_measured()
        };
        assert_unknown(&seen, Stage::Reachability);
    }
    let not_probed = Observations {
        probe: None,
        ..all_measured()
    };
    let report = assert_unknown(&not_probed, Stage::Reachability);
    assert_eq!(report.evidence, [Evidence::NotProbed { address: DEVICE }]);
    assert_eq!(report.next, [NextStep::PingTarget]);
    for target in [
        None,
        Some("".into()),
        Some("camera".into()),
        Some("192.0.2".into()),
    ] {
        let seen = Observations {
            target,
            ..all_measured()
        };
        let report = assert_unknown(&seen, Stage::Reachability);
        assert_eq!(report.evidence, [Evidence::NoTarget]);
    }
}

#[test]
fn an_old_answer_or_one_from_before_a_link_loss_does_not_count() {
    let aged = |age_ms| Observations {
        probe: Some(ProbeFacts {
            age_ms,
            ..probe(ProbeOutcome::Replied { rtt_ms: 0.4 })
        }),
        ..all_measured()
    };
    let fresh = at(&aged(REPLY_VALID_MS), Stage::Reachability);
    assert_eq!(fresh.status, Status::Confirmed);
    let old = assert_unknown(&aged(REPLY_VALID_MS + 1.0), Stage::Reachability);
    assert_eq!(old.evidence[0], Evidence::AnswerOutdated);

    for facts in [adapter(Link::Down), AdapterFacts::Absent { name: name() }] {
        let seen = Observations {
            adapter: Some(facts),
            ..all_measured()
        };
        let report = assert_unknown(&seen, Stage::Reachability);
        assert_eq!(report.evidence[0], Evidence::AnswerBeforeLinkLoss);
        assert!(matches!(report.evidence[1], Evidence::Replied { .. }));
    }
}

#[test]
fn udp_is_confirmed_while_packets_arrive() {
    let report = assert_stage(
        &all_measured(),
        Stage::Udp,
        Status::Confirmed,
        Certainty::Observed,
    );
    assert_eq!(
        report.evidence,
        [Evidence::UdpReceived {
            packets: 3600,
            age_ms: 8.0
        }]
    );
    // The result of an ended capture stays, marked as such.
    for (state, mark) in [
        (CaptureState::Ended, Evidence::CaptureEnded),
        (CaptureState::Failed, Evidence::CaptureFailed),
    ] {
        let seen = captured(CaptureFacts { state, ..capture() });
        let report = assert_stage(&seen, Stage::Udp, Status::Confirmed, Certainty::Observed);
        assert_eq!(report.evidence[1..], [mark]);
    }
}

#[test]
fn udp_is_not_observed_after_enough_silence() {
    let early = assert_unknown(&captured(quiet(SILENCE_MS - 1.0)), Stage::Udp);
    assert_eq!(early.next, [NextStep::KeepWaiting]);
    let none = assert_stage(
        &captured(quiet(SILENCE_MS)),
        Stage::Udp,
        Status::Failed,
        Certainty::Observed,
    );
    assert_eq!(
        none.evidence,
        [Evidence::UdpNone {
            listened_ms: SILENCE_MS
        }]
    );

    let silent = |age_ms, listened_ms| {
        let last_packet = Some(LastPacket {
            kind: PacketKind::D1,
            age_ms,
        });
        captured(CaptureFacts {
            listened_ms,
            last_packet,
            last_valid_age_ms: Some(age_ms),
            stream_destinations: vec![],
            ..capture()
        })
    };
    let just_current = at(&silent(SILENCE_MS - 1.0, 60_000.0), Stage::Udp);
    assert_eq!(just_current.status, Status::Confirmed);
    let report = at(&silent(SILENCE_MS, 60_000.0), Stage::Udp);
    assert_eq!(report.status, Status::Failed);
    assert_eq!(
        report.evidence,
        [Evidence::UdpSilent {
            packets: 3600,
            age_ms: SILENCE_MS
        }]
    );
    // The app itself did not listen for most of this time.
    assert_unknown(&silent(30_000.0, 1_000.0), Stage::Udp);
}

#[test]
fn udp_is_unknown_when_nobody_could_listen() {
    let nothing = Observations {
        capture: None,
        ..all_measured()
    };
    let report = assert_unknown(&nothing, Stage::Udp);
    assert_eq!(report.evidence, [Evidence::NoCapture]);
    for (state, evidence) in [
        (CaptureState::PermissionDenied, Evidence::PermissionDenied),
        (CaptureState::Failed, Evidence::CaptureFailed),
        (CaptureState::Held, Evidence::CaptureHeld),
    ] {
        let seen = captured(CaptureFacts {
            state,
            ..quiet(60_000.0)
        });
        let report = assert_unknown(&seen, Stage::Udp);
        assert_eq!(report.evidence, [evidence]);
        assert_unknown(&seen, Stage::D1);
        assert_unknown(&seen, Stage::ReceiverHost);
    }
    // Packets were counted, but the input does not describe the last one.
    let incomplete = CaptureFacts {
        received_packets: 9,
        ..quiet(60_000.0)
    };
    assert_unknown(&captured(incomplete), Stage::Udp);
    // A short capture that the user stopped has not shown silence either.
    let short = captured(CaptureFacts {
        state: CaptureState::Ended,
        ..quiet(1_000.0)
    });
    let report = assert_unknown(&short, Stage::Udp);
    assert_eq!(report.next, [NextStep::StartCapture]);
}

#[test]
fn silence_at_an_ordinary_switch_port_leads_to_a_mirror_port_or_tap() {
    let steps = |provider, capture_point| {
        let seen = Observations {
            capture: Some(CaptureFacts {
                provider,
                ..quiet(60_000.0)
            }),
            capture_point,
            ..all_measured()
        };
        at(&seen, Stage::Udp).next
    };
    for point in [None, Some(CapturePoint::SwitchPort)] {
        assert_eq!(steps(Provider::Pcap, point)[0], NextStep::UseMirrorOrTap);
    }
    for point in [
        CapturePoint::MirrorPort,
        CapturePoint::Tap,
        CapturePoint::SenderHost,
        CapturePoint::ReceiverHost,
    ] {
        let steps = steps(Provider::Pcap, Some(point));
        assert!(!steps.contains(&NextStep::UseMirrorOrTap), "{point:?}");
    }
    // A mirror port does not help a socket. The sender has to address this Mac.
    let direct = steps(Provider::DirectUdp, None);
    assert!(direct.contains(&NextStep::SendToThisMac));
    assert!(!direct.contains(&NextStep::UseMirrorOrTap));
}

#[test]
fn d1_confirmed_failed_and_unknown() {
    let valid = assert_stage(
        &all_measured(),
        Stage::D1,
        Status::Confirmed,
        Certainty::Observed,
    );
    assert_eq!(
        valid.evidence,
        [Evidence::ValidD1 {
            packets: 3600,
            streams: 1,
            age_ms: 8.0
        }]
    );
    assert_eq!(valid.next, []);

    for (capture, kind) in [
        (without_d1(PacketKind::Other, 0), Evidence::NotD1),
        (without_d1(PacketKind::InvalidD1, 0), Evidence::MalformedD1),
        (without_d1(PacketKind::Other, 3), Evidence::MalformedD1),
    ] {
        let seen = captured(capture);
        let report = assert_stage(&seen, Stage::D1, Status::Failed, Certainty::Observed);
        assert_eq!(
            report.evidence[..2],
            [Evidence::NoValidD1 { packets: 3600 }, kind]
        );
    }

    let report = assert_unknown(&captured(quiet(60_000.0)), Stage::D1);
    assert_eq!(report.evidence, [Evidence::UdpNotCurrent]);
}

#[test]
fn valid_d1_with_checksum_errors_stays_confirmed_and_shows_them() {
    let seen = captured(CaptureFacts {
        checksum_errors: 4,
        ..capture()
    });
    let report = at(&seen, Stage::D1);
    assert_eq!(report.status, Status::Confirmed);
    assert_eq!(
        report.evidence[1..],
        [Evidence::ChecksumErrors { count: 4 }]
    );
    assert!(report.next.contains(&NextStep::InspectPacket));
}

#[test]
fn d1_that_stopped_is_a_failure_only_if_something_else_still_arrives() {
    let stopped = |kind| {
        captured(CaptureFacts {
            last_packet: Some(LastPacket {
                kind,
                age_ms: 2_000.0,
            }),
            last_valid_age_ms: Some(2_500.0),
            stream_destinations: vec![],
            ..capture()
        })
    };
    let other = at(&stopped(PacketKind::Other), Stage::D1);
    assert_eq!(other.status, Status::Failed);
    assert_eq!(other.evidence[0], Evidence::D1Stopped { age_ms: 2_500.0 });
    let silent = assert_unknown(&stopped(PacketKind::D1), Stage::D1);
    assert_eq!(silent.evidence, [Evidence::D1Silent { age_ms: 2_500.0 }]);
}

#[test]
fn receiver_host_confirmed_failed_and_unknown() {
    // Never more than inferred: the capture point is a statement of the operator.
    assert_stage(
        &all_measured(),
        Stage::ReceiverHost,
        Status::Confirmed,
        Certainty::Inferred,
    );
    for (capture, evidence) in [
        (quiet(60_000.0), Evidence::NothingAtReceiver),
        (
            without_d1(PacketKind::Other, 0),
            Evidence::NoValidD1AtReceiver,
        ),
    ] {
        let seen = captured(capture);
        let report = assert_stage(
            &seen,
            Stage::ReceiverHost,
            Status::Failed,
            Certainty::Inferred,
        );
        assert_eq!(report.evidence[0], evidence);
    }

    for point in [
        None,
        Some(CapturePoint::SwitchPort),
        Some(CapturePoint::MirrorPort),
        Some(CapturePoint::Tap),
        Some(CapturePoint::SenderHost),
    ] {
        // Neither packets nor silence at another point says anything about the receiver.
        for capture in [capture(), quiet(60_000.0)] {
            let seen = Observations {
                capture_point: point,
                ..captured(capture)
            };
            let report = assert_unknown(&seen, Stage::ReceiverHost);
            assert!(report.next.contains(&NextStep::CaptureAtReceiver));
        }
    }
    let waiting = assert_unknown(&captured(quiet(0.0)), Stage::ReceiverHost);
    assert_eq!(waiting.evidence[0], Evidence::ReceiverNotSettled);
}

#[test]
fn a_local_send_never_counts_as_arrived_at_the_receiver() {
    let destination = SocketAddrV4::new(DEVICE, 20_000);
    let relayed = |running, sent, point| Observations {
        capture_point: point,
        ..captured(CaptureFacts {
            relay: Some(RelayFacts {
                destination,
                running,
                sent,
            }),
            ..capture()
        })
    };
    // Also when the operator takes this Mac for the receiver.
    for point in [
        None,
        Some(CapturePoint::SenderHost),
        Some(CapturePoint::ReceiverHost),
    ] {
        for (running, sent, first) in [
            (true, 3600, NextStep::CaptureAtReceiver),
            (true, 0, NextStep::CheckRelay),
            (false, 3600, NextStep::CheckRelay),
        ] {
            let seen = relayed(running, sent, point);
            let report = assert_unknown(&seen, Stage::ReceiverHost);
            assert_eq!(report.evidence, [Evidence::RelayedOn { destination, sent }]);
            assert_eq!(report.next[0], first);
            assert!(report.next.contains(&NextStep::CaptureAtReceiver));
            let application = assert_unknown(&seen, Stage::Application);
            assert_eq!(application.evidence, [Evidence::OperatorNotAsked]);
        }
    }
    // Silence here says nothing about the receiver either.
    let mut silent = relayed(true, 0, Some(CapturePoint::ReceiverHost));
    let relay = silent.capture.as_ref().unwrap().relay;
    silent.capture = Some(CaptureFacts {
        relay,
        ..quiet(60_000.0)
    });
    assert_unknown(&silent, Stage::ReceiverHost);
}

#[test]
fn packets_that_pass_by_do_not_count_as_arrived_at_the_receiver() {
    let passive = |destinations: Vec<Option<Ipv4Addr>>| {
        captured(CaptureFacts {
            provider: Provider::Pcap,
            stream_destinations: destinations,
            ..capture()
        })
    };
    let elsewhere = Some(Ipv4Addr::new(192, 0, 2, 30));
    let network = Some(Ipv4Addr::new(192, 0, 2, 0));
    for destinations in [vec![elsewhere], vec![network], vec![None]] {
        let report = assert_unknown(&passive(destinations), Stage::ReceiverHost);
        assert_eq!(report.evidence[0], Evidence::AddressedElsewhere);
    }
    for destinations in [
        vec![Some(HERE)],
        vec![elsewhere, Some(HERE)],
        vec![Some(Ipv4Addr::new(192, 0, 2, 255))],
        vec![Some(Ipv4Addr::BROADCAST)],
    ] {
        let report = at(&passive(destinations), Stage::ReceiverHost);
        assert_eq!(report.status, Status::Confirmed);
    }
    // Without the addresses of the adapter nothing can be compared.
    let seen = Observations {
        adapter: Some(AdapterFacts::Unreadable { name: name() }),
        ..passive(vec![Some(HERE)])
    };
    assert_unknown(&seen, Stage::ReceiverHost);
    // A socket receives only what is addressed to this Mac.
    let direct = Observations {
        adapter: None,
        ..all_measured()
    };
    assert_eq!(at(&direct, Stage::ReceiverHost).status, Status::Confirmed);
}

#[test]
fn application_confirmed_failed_and_unknown() {
    let answered = |reacts| Observations {
        application: Some(OperatorAnswer {
            reacts,
            unix_millis: 1,
        }),
        ..all_measured()
    };
    let yes = assert_stage(
        &answered(true),
        Stage::Application,
        Status::Confirmed,
        Certainty::Operator,
    );
    assert_eq!(
        yes.evidence,
        [Evidence::OperatorConfirmed { unix_millis: 1 }]
    );
    let no = assert_stage(
        &answered(false),
        Stage::Application,
        Status::Failed,
        Certainty::Operator,
    );
    assert_eq!(no.next[0], NextStep::CheckApplicationPort);
    // Without a capture at the receiver, that comes first.
    let elsewhere = Observations {
        capture_point: Some(CapturePoint::MirrorPort),
        ..answered(false)
    };
    let no = at(&elsewhere, Stage::Application);
    assert_eq!(no.next[0], NextStep::CaptureAtReceiver);
}

#[test]
fn nothing_but_the_operator_settles_the_application_stage() {
    let report = assert_unknown(&all_measured(), Stage::Application);
    assert_eq!(
        report.evidence,
        [Evidence::OperatorNotAsked, Evidence::HostIsNotApplication]
    );

    let captures = [
        None,
        Some(capture()),
        Some(quiet(0.0)),
        Some(quiet(60_000.0)),
        Some(without_d1(PacketKind::Other, 0)),
        Some(without_d1(PacketKind::InvalidD1, 9)),
    ];
    let points = [
        None,
        Some(CapturePoint::SwitchPort),
        Some(CapturePoint::MirrorPort),
        Some(CapturePoint::Tap),
        Some(CapturePoint::SenderHost),
        Some(CapturePoint::ReceiverHost),
    ];
    let providers = [Provider::DirectUdp, Provider::Pcap];
    let states = [
        CaptureState::Running,
        CaptureState::Held,
        CaptureState::Ended,
        CaptureState::Failed,
        CaptureState::PermissionDenied,
    ];
    let adapters = [None, Some(adapter(Link::Up)), Some(adapter(Link::Down))];
    for capture in &captures {
        for capture_point in points {
            for provider in providers {
                for state in states {
                    for adapter in &adapters {
                        let mut seen = Observations {
                            adapter: adapter.clone(),
                            capture: capture.clone(),
                            capture_point,
                            ..all_measured()
                        };
                        if let Some(capture) = &mut seen.capture {
                            (capture.provider, capture.state) = (provider, state);
                        }
                        let reports = diagnose(&seen).stages;
                        assert_eq!(reports[5].status, Status::Unknown, "{seen:?}");
                        for report in reports {
                            assert!(!report.evidence.is_empty(), "{report:?}");
                            // Whatever is open has a next step.
                            assert!(
                                report.status == Status::Confirmed || !report.next.is_empty(),
                                "{report:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_answer_of_the_operator_changes_no_other_stage() {
    let mut seen = all_measured();
    let before = diagnose(&seen).stages;
    for reacts in [true, false] {
        seen.application = Some(OperatorAnswer {
            reacts,
            unix_millis: 1,
        });
        assert_eq!(diagnose(&seen).stages[..5], before[..5]);
    }
}

#[test]
fn the_focus_is_the_first_failure_or_the_first_open_stage_after_the_last_confirmed() {
    let focus = |seen: &Observations| diagnose(seen).focus;
    assert_eq!(focus(&all_measured()), Some(Stage::Application));
    // An open ping does not matter any more once valid D1 arrives.
    let no_ping = Observations {
        probe: None,
        capture_point: None,
        ..all_measured()
    };
    assert_eq!(focus(&no_ping), Some(Stage::ReceiverHost));
    assert_eq!(
        focus(&captured(without_d1(PacketKind::Other, 0))),
        Some(Stage::D1)
    );
    let unplugged = Observations {
        adapter: Some(adapter(Link::Down)),
        ..captured(quiet(60_000.0))
    };
    assert_eq!(focus(&unplugged), Some(Stage::Link));
    // A failure counts even if a later stage is confirmed.
    let mut off_subnet = all_measured();
    off_subnet.target = Some("198.51.100.1".into());
    assert_eq!(focus(&off_subnet), Some(Stage::Reachability));
    let done = Observations {
        application: Some(OperatorAnswer {
            reacts: true,
            unix_millis: 1,
        }),
        ..all_measured()
    };
    assert_eq!(focus(&done), None);
    // This does not mean that every stage is confirmed.
    let no_link = Observations {
        adapter: None,
        ..done
    };
    assert_eq!(focus(&no_link), None);
    assert_unknown(&no_link, Stage::Link);
}

#[test]
fn the_input_is_strict_and_the_result_has_codes_instead_of_texts() {
    let value = json!({
        "adapter": { "state": "ABSENT", "name": "en7" },
        "target": null,
        "probe": null,
        "capture": null,
        "capturePoint": "RECEIVER_HOST",
        "application": null,
    });
    let seen: Observations = serde_json::from_value(value.clone()).unwrap();
    let result = serde_json::to_value(diagnose(&seen)).unwrap();
    assert_eq!(
        result["stages"][0],
        json!({
            "stage": "LINK",
            "status": "FAILED",
            "certainty": "OBSERVED",
            "evidence": [{ "code": "ADAPTER_ABSENT", "name": "en7" }],
            "next": ["CONNECT_ADAPTER"],
        })
    );
    assert_eq!(result["focus"], "LINK");

    for (field, wrong) in [
        ("capturePoint", json!("CLOUD")),
        ("application", json!({ "reacts": "yes", "unixMillis": 1 })),
        ("applicationConfirmed", Value::Bool(true)),
    ] {
        let mut value = value.clone();
        value[field] = wrong;
        assert!(
            serde_json::from_value::<Observations>(value).is_err(),
            "{field}"
        );
    }
}
