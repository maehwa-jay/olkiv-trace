//! The continuous ping against a simulated network with its own clock. Nothing is sent.

use std::collections::{HashMap, HashSet};
use std::io;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde_json::json;
use trace_core::scan::TargetError;
use trace_net::inventory::*;
use trace_net::scan::*;

const TARGET: Ipv4Addr = Ipv4Addr::new(10, 0, 1, 7);
const SECOND: Duration = Duration::from_secs(1);
const MILLISECOND: Duration = Duration::from_millis(1);

#[derive(Default)]
struct World {
    now: Duration,
    sends: Vec<(Duration, Ipv4Addr, u16)>,
    /// How long the answer to each request takes. Without an entry, `always` counts.
    answers: HashMap<u16, Duration>,
    always: Option<Duration>,
    unsendable: HashSet<u16>,
    /// Time that passes unnoticed after a send, as when the Mac sleeps.
    stall: Duration,
    routed: bool,
    reroute_after: Option<usize>,
    replies: Vec<(Duration, EchoReply)>,
    receive_fails: bool,
    panic_on_send: bool,
    /// Keeps a send from returning.
    hold_send: bool,
    /// Makes the simulated clock run at real speed.
    real_time: bool,
}

#[derive(Clone, Default)]
struct Net(Arc<Mutex<World>>);

impl Net {
    fn world(&self) -> MutexGuard<'_, World> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn offer(&self, scanner: &mut Scanner<Net>, address: &str) -> Result<PingOffer, ScanError> {
        scanner.offer_ping_with(&request(address), &inventory(), |name| {
            assert_eq!(name, "en90");
            Ok(self.clone())
        })
    }

    /// Offers, approves and follows a ping to its end.
    fn ping(&self) -> PingReport {
        let mut scanner = Scanner::default();
        let offer = self.offer(&mut scanner, "10.0.1.7").unwrap();
        scanner.start(&offer.token).unwrap();
        finish(&scanner)
    }
}

impl Transport for Net {
    fn now(&self) -> Duration {
        self.world().now
    }

    fn is_direct(&mut self, target: Ipv4Addr) -> io::Result<bool> {
        assert_eq!(target, TARGET);
        let world = self.world();
        let rerouted = world.reroute_after.is_some_and(|n| world.sends.len() >= n);
        Ok(!rerouted && !world.routed)
    }

    fn neighbor(&mut self, _: Ipv4Addr) -> io::Result<Option<String>> {
        unreachable!("a ping does not read ARP")
    }

    fn send_echo(&mut self, target: Ipv4Addr, seq: u16) -> io::Result<()> {
        let mut world = self.world();
        assert!(!world.panic_on_send, "simulated defect");
        let now = world.now;
        world.sends.push((now, target, seq));
        if world.unsendable.contains(&seq) {
            return Err(io::Error::from_raw_os_error(64));
        }
        if let Some(delay) = world.answers.get(&seq).copied().or(world.always) {
            let reply = EchoReply { from: target, seq };
            world.replies.push((now + delay, reply));
        }
        let stall = world.stall;
        world.now += stall;
        drop(world);
        while self.world().hold_send {
            thread::sleep(MILLISECOND);
        }
        Ok(())
    }

    fn receive(&mut self, wait: Duration) -> io::Result<Option<EchoReply>> {
        if self.world().real_time {
            thread::sleep(wait);
        }
        let mut world = self.world();
        if world.receive_fails {
            return Err(io::Error::from_raw_os_error(6));
        }
        let until = world.now + wait;
        let due = world.replies.iter().map(|(at, _)| *at).min();
        if let Some(at) = due.filter(|at| *at <= until) {
            world.now = world.now.max(at);
            let index = world.replies.iter().position(|(due, _)| *due == at);
            return Ok(Some(world.replies.remove(index.unwrap()).1));
        }
        world.now = until;
        Ok(None)
    }
}

fn finish(scanner: &Scanner<Net>) -> PingReport {
    for _ in 0..5000 {
        let report = scanner.ping_report().unwrap();
        if report.state != ScanState::Running {
            return report;
        }
        thread::sleep(MILLISECOND);
    }
    panic!("the ping did not end");
}

fn request(address: &str) -> PingRequest {
    PingRequest {
        interface: "en90".into(),
        address: address.into(),
    }
}

fn inventory() -> NicInventory {
    NicInventory {
        adapters: vec![Adapter {
            bsd_name: Some("en90".into()),
            present: true,
            hardware_name: None,
            kind: AdapterKind::Ethernet,
            mac: None,
            hardware_mac: None,
            link: LinkState::Up,
            speed_bps: None,
            ipv4: vec![Ipv4Assignment {
                address: [10, 0, 0, 1].into(),
                prefix: Some(16),
            }],
            gateway: None,
            default_route: false,
            fingerprint: None,
            services: Vec::new(),
        }],
    }
}

fn outcomes(report: &PingReport) -> Vec<PingOutcome> {
    report.samples.iter().map(|sample| sample.outcome).collect()
}

#[test]
fn a_ping_asks_once_per_second_and_ends_after_ten_minutes() {
    for always in [Some(MILLISECOND * 3), None] {
        let net = Net::default();
        net.world().always = always;
        let report = net.ping();
        assert_eq!(report.state, ScanState::Completed);
        assert_eq!((report.sent, report.samples.len()), (600, 600));

        let world = net.world();
        for (index, (at, target, seq)) in world.sends.iter().enumerate() {
            assert_eq!((*at, *target), (SECOND * index as u32, TARGET));
            assert_eq!(usize::from(*seq), index);
            assert_eq!(report.samples[index].at, *at);
        }
        assert!(world.now <= MAX_PING_DURATION);
    }
}

#[test]
fn a_slow_or_sleeping_mac_never_sends_faster_to_catch_up() {
    let net = Net::default();
    net.world().stall = SECOND * 7;
    let report = net.ping();
    let world = net.world();
    assert!(world.sends.len() < 100);
    for pair in world.sends.windows(2) {
        // A full interval after the request left, not after it was begun.
        assert!(pair[1].0 - pair[0].0 >= SECOND * 7 + PING_INTERVAL);
    }
    assert!(world.sends.last().unwrap().0 < MAX_PING_DURATION);
    assert_eq!(report.sent as usize, world.sends.len());
}

#[test]
fn the_round_trip_is_summed_up_over_replies_alone() {
    let net = Net::default();
    net.world().answers.extend([
        (0, MILLISECOND * 4),
        (3, MILLISECOND * 9),
        (4, MILLISECOND * 2),
    ]);
    net.world().unsendable.insert(1);
    net.world().reroute_after = Some(5);
    let report = net.ping();
    assert_eq!((report.sent, report.replied), (4, 3));
    let rtt = report.rtt.unwrap();
    assert_eq!(
        (rtt.min, rtt.avg, rtt.max),
        (MILLISECOND * 2, MILLISECOND * 5, MILLISECOND * 9)
    );
    let replied = |ms| PingOutcome::Replied {
        rtt: MILLISECOND * ms,
    };
    let failed = PingOutcome::SendFailed { os_error: Some(64) };
    assert_eq!(
        outcomes(&report),
        [
            replied(4),
            failed,
            PingOutcome::NoReply,
            replied(9),
            replied(2)
        ]
    );
    // The route changed before the sixth request.
    let error = ScanError::NotDirect { address: TARGET };
    assert_eq!(report.state, ScanState::Failed { error });

    let silent = Net::default().ping();
    assert_eq!((silent.sent, silent.replied, silent.rtt), (600, 0, None));
}

#[test]
fn an_answer_counts_up_to_the_timeout_and_only_for_its_own_request() {
    let net = Net::default();
    net.world().answers.extend([
        (0, SECOND - MILLISECOND),
        // Arrives while the next request waits.
        (1, SECOND + MILLISECOND * 500),
    ]);
    let stranger = EchoReply {
        from: [10, 0, 1, 8].into(),
        seq: 3,
    };
    let during = SECOND * 3 + MILLISECOND * 200;
    net.world().replies.push((during, stranger));
    net.world().reroute_after = Some(4);
    let rtt = MILLISECOND * 999;
    assert_eq!(
        outcomes(&net.ping()),
        [
            PingOutcome::Replied { rtt },
            PingOutcome::NoReply,
            PingOutcome::NoReply,
            PingOutcome::NoReply
        ]
    );
}

#[test]
fn an_answer_that_waited_while_the_app_stood_still_is_not_missed() {
    let net = Net::default();
    net.world().always = Some(MILLISECOND);
    net.world().stall = SECOND * 5;
    let report = net.ping();
    assert_eq!(report.sent, report.replied);
}

#[test]
fn cancel_ends_the_ping_and_nothing_is_sent_afterwards() {
    let net = Net::default();
    net.world().real_time = true;
    let mut scanner = Scanner::default();
    let offer = net.offer(&mut scanner, "10.0.1.7").unwrap();
    scanner.start(&offer.token).unwrap();
    while net.world().sends.is_empty() {
        thread::sleep(MILLISECOND);
    }
    assert_eq!(scanner.cancel(), None, "this was not a scan");
    let report = scanner.ping_report().unwrap();
    assert_eq!(report.state, ScanState::Cancelled);
    assert_eq!(outcomes(&report), [PingOutcome::Interrupted]);
    assert_eq!((report.sent, report.replied), (1, 0));
    thread::sleep(SECOND + MILLISECOND * 100);
    assert_eq!(net.world().sends.len(), 1);

    let offer = net.offer(&mut scanner, "10.0.1.7").unwrap();
    scanner.start(&offer.token).unwrap();
    while net.world().sends.len() < 2 {
        thread::sleep(MILLISECOND);
    }
    drop(scanner);
    thread::sleep(SECOND + MILLISECOND * 100);
    assert_eq!(net.world().sends.len(), 2, "dropping cancels too");
}

#[test]
fn a_cancel_right_after_a_request_still_keeps_the_rate_for_the_next_job() {
    let net = Net::default();
    net.world().hold_send = true;
    let mut scanner = Scanner::default();
    let offer = net.offer(&mut scanner, "10.0.1.7").unwrap();
    scanner.start(&offer.token).unwrap();
    while net.world().sends.is_empty() {
        thread::sleep(MILLISECOND);
    }
    let release = thread::spawn({
        let net = net.clone();
        move || {
            thread::sleep(MILLISECOND * 100);
            net.world().hold_send = false;
        }
    });
    scanner.cancel();
    release.join().unwrap();
    assert_eq!(scanner.ping_report().unwrap().state, ScanState::Cancelled);
    assert_eq!(net.world().now, SECOND / MAX_PROBES_PER_SECOND);
}

#[test]
fn nothing_is_sent_without_a_valid_approval() {
    let net = Net::default();
    let mut scanner = Scanner::default();
    let first = net.offer(&mut scanner, " 10.0.1.7 ").unwrap();
    assert_eq!((first.address, first.expires_in_seconds), (TARGET, 60));
    assert_eq!(scanner.start("wrong"), Err(ScanError::ApprovalRequired));
    let second = net.offer(&mut scanner, "10.0.1.7").unwrap();
    assert_eq!(
        scanner.start(&first.token),
        Err(ScanError::ApprovalRequired)
    );
    net.world().now += APPROVAL_LIFETIME;
    assert_eq!(
        scanner.start(&second.token),
        Err(ScanError::ApprovalExpired)
    );

    // An offer of another kind replaces this one, and a refused one withdraws it.
    let third = net.offer(&mut scanner, "10.0.1.7").unwrap();
    let range = ScanRequest {
        interface: "en90".into(),
        range: "10.0.1.7".into(),
    };
    let scan = scanner.offer_with(&range, &inventory(), |_| Ok(net.clone()));
    assert_eq!(
        scanner.start(&third.token),
        Err(ScanError::ApprovalRequired)
    );
    net.offer(&mut scanner, "8.8.8.8").unwrap_err();
    let withdrawn = scanner.start(&scan.unwrap().token);
    assert_eq!(withdrawn, Err(ScanError::ApprovalRequired));
    assert_eq!(scanner.ping_report(), None);
    assert!(net.world().sends.is_empty());

    net.world().real_time = true;
    let last = net.offer(&mut scanner, "10.0.1.7").unwrap();
    scanner.start(&last.token).unwrap();
    let waiting = net.offer(&mut scanner, "10.0.1.7").unwrap();
    assert_eq!(
        scanner.start(&waiting.token),
        Err(ScanError::AlreadyRunning)
    );
    scanner.cancel();
    assert_eq!(scanner.start(&last.token), Err(ScanError::ApprovalRequired));
}

#[test]
fn only_one_address_on_the_link_is_accepted() {
    let net = Net::default();
    let mut scanner = Scanner::default();
    for (address, reason) in [
        ("10.1.0.1", TargetError::OffLink),
        ("224.0.0.1", TargetError::OffLink),
        ("255.255.255.255", TargetError::OffLink),
        ("10.0.1.0/24", TargetError::InvalidRange),
        ("10.0.1.7/32", TargetError::InvalidRange),
        ("camera", TargetError::InvalidRange),
        ("", TargetError::InvalidRange),
        ("10.0.0.1", TargetError::NothingToProbe),
        ("10.0.255.255", TargetError::NothingToProbe),
    ] {
        let refused = net.offer(&mut scanner, address);
        let error = ScanError::InvalidTargets { reason };
        assert_eq!(refused, Err(error), "{address}");
    }
    net.world().routed = true;
    let refused = net.offer(&mut scanner, "10.0.1.7");
    assert_eq!(refused, Err(ScanError::NotDirect { address: TARGET }));

    let mut vpn = inventory();
    vpn.adapters[0].kind = AdapterKind::Vpn;
    let refused = scanner.offer_ping_with(&request("10.0.1.7"), &vpn, |_| unreachable!());
    assert_eq!(refused, Err(ScanError::VpnUnsupported));
    assert!(net.world().sends.is_empty());
}

#[test]
fn a_broken_socket_or_worker_is_a_failure() {
    let net = Net::default();
    net.world().receive_fails = true;
    let report = net.ping();
    let error = ScanError::SocketFailed { os_error: Some(6) };
    assert_eq!(report.state, ScanState::Failed { error });
    assert_eq!(outcomes(&report), [PingOutcome::Interrupted]);

    let net = Net::default();
    net.world().panic_on_send = true;
    let error = ScanError::WorkerFailed;
    assert_eq!(net.ping().state, ScanState::Failed { error });
}

#[test]
fn reports_have_a_stable_json_form() {
    let net = Net::default();
    net.world().answers.insert(0, MILLISECOND * 2);
    net.world().reroute_after = Some(2);
    let mut report = net.ping();
    report.scan_id = 5;
    for sample in &mut report.samples {
        sample.unix_micros = 9;
    }
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        json!({
            "scanId": 5, "interface": "en90", "address": "10.0.1.7", "state": "FAILED",
            "error": {"code": "NOT_DIRECT", "address": "10.0.1.7"},
            "sent": 2, "replied": 1, "rtt": {"minMs": 2.0, "avgMs": 2.0, "maxMs": 2.0},
            "samples": [
                {"atMs": 0.0, "unixMicros": 9, "status": "REPLIED", "rttMs": 2.0},
                {"atMs": 1000.0, "unixMicros": 9, "status": "NO_REPLY"},
            ],
        })
    );
}
