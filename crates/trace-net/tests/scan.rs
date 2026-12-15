//! The scan engine against a simulated network with its own clock. Nothing is sent.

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

const MAC: &str = "02:00:00:00:00:07";
const OTHER_MAC: &str = "02:00:00:00:00:08";
const SECOND: Duration = Duration::from_secs(1);

#[derive(Default)]
struct World {
    now: Duration,
    sends: Vec<(Duration, Ipv4Addr)>,
    /// How long a device takes to answer an echo request. Others stay silent.
    answers_after: HashMap<Ipv4Addr, Duration>,
    /// Devices that answer ARP as soon as something is sent to them.
    arp: HashMap<Ipv4Addr, &'static str>,
    neighbors: HashMap<Ipv4Addr, String>,
    neighbors_unreadable: bool,
    /// The neighbour table becomes readable with the first send.
    neighbors_recover: bool,
    /// Time that passes unnoticed after a send, as when the Mac sleeps.
    stall: Duration,
    /// Destinations the OS would send through a gateway.
    routed: HashSet<Ipv4Addr>,
    /// Send number after which every route leads through a gateway.
    reroute_after: Option<usize>,
    unsendable: HashSet<Ipv4Addr>,
    replies: Vec<(Duration, EchoReply)>,
    receive_fails: bool,
    panic_on_send: bool,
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

    fn offer(&self, scanner: &mut Scanner<Net>, range: &str) -> Result<ScanOffer, ScanError> {
        let request = ScanRequest {
            interface: "en90".into(),
            range: range.into(),
        };
        scanner.offer_with(&request, &inventory(), |name| {
            assert_eq!(name, "en90");
            Ok(self.clone())
        })
    }

    /// Offers, approves and completes a scan.
    fn scan(&self, range: &str) -> ScanReport {
        let mut scanner = Scanner::default();
        let offer = self.offer(&mut scanner, range).unwrap();
        scanner.start(&offer.token).unwrap();
        finish(&scanner)
    }
}

impl Transport for Net {
    fn now(&self) -> Duration {
        self.world().now
    }

    fn is_direct(&mut self, target: Ipv4Addr) -> io::Result<bool> {
        let world = self.world();
        let rerouted = world.reroute_after.is_some_and(|n| world.sends.len() >= n);
        Ok(!rerouted && !world.routed.contains(&target))
    }

    fn neighbor(&mut self, target: Ipv4Addr) -> io::Result<Option<String>> {
        let world = self.world();
        if world.neighbors_unreadable {
            return Err(io::ErrorKind::Other.into());
        }
        Ok(world.neighbors.get(&target).cloned())
    }

    fn send_echo(&mut self, target: Ipv4Addr, seq: u16) -> io::Result<()> {
        let mut world = self.world();
        assert!(!world.panic_on_send, "simulated defect");
        let now = world.now;
        world.sends.push((now, target));
        if world.unsendable.contains(&target) {
            return Err(io::Error::from_raw_os_error(64));
        }
        if let Some(mac) = world.arp.get(&target).copied() {
            world.neighbors.insert(target, mac.into());
        }
        if let Some(&delay) = world.answers_after.get(&target) {
            let reply = EchoReply { from: target, seq };
            world.replies.push((now + delay, reply));
        }
        if world.neighbors_recover {
            world.neighbors_unreadable = false;
        }
        let stall = world.stall;
        world.now += stall;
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

fn finish(scanner: &Scanner<Net>) -> ScanReport {
    for _ in 0..5000 {
        let report = scanner.report().unwrap();
        if report.state != ScanState::Running {
            return report;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("the scan did not end");
}

fn adapter() -> Adapter {
    Adapter {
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
    }
}

fn inventory() -> NicInventory {
    NicInventory {
        adapters: vec![adapter()],
    }
}

fn host(last: u8) -> Ipv4Addr {
    [10, 0, 1, last].into()
}

fn unknown(reason: UnknownReason) -> Finding {
    Finding::Unknown { reason }
}

/// Most sends within any period of one second that starts with a send.
fn busiest_second(sends: &[(Duration, Ipv4Addr)]) -> usize {
    let in_second = |start| {
        let period = start..start + SECOND;
        sends.iter().filter(|(at, _)| period.contains(at)).count()
    };
    sends.iter().map(|(at, _)| in_second(*at)).max().unwrap()
}

#[test]
fn answering_devices_are_probed_once_each_at_the_full_rate() {
    let net = Net::default();
    for last in 0..=255 {
        let delay = Duration::from_millis(3);
        net.world().answers_after.insert(host(last), delay);
    }
    let report = net.scan("10.0.1.0/24");
    assert_eq!(report.state, ScanState::Completed);
    assert_eq!(report.results.len(), 256);
    let rtt = Duration::from_millis(3);
    assert!(
        report
            .results
            .iter()
            .all(|result| result.finding == Finding::Replied { rtt })
    );

    let world = net.world();
    let targets: Vec<_> = world.sends.iter().map(|(_, target)| *target).collect();
    assert_eq!(targets, (0..=255).map(host).collect::<Vec<_>>());
    assert_eq!(busiest_second(&world.sends), 20);
    // 256 probes 50 ms apart, the last interval included.
    assert_eq!(world.now, Duration::from_millis(256 * 50));
}

#[test]
fn at_most_eight_probes_wait_for_an_answer() {
    let net = Net::default();
    let report = net.scan("10.0.1.0/27");
    assert_eq!(report.state, ScanState::Completed);
    assert_eq!(report.results.len(), 32);
    for result in &report.results {
        assert_eq!(result.finding, unknown(UnknownReason::NoReply));
        assert_eq!(result.arp, ArpEvidence::Absent);
    }
    // A silent target waits for one second, so this is also the number in flight.
    let world = net.world();
    assert_eq!(busiest_second(&world.sends), 8);
    assert_eq!(world.sends[7].0, Duration::from_millis(350));
    assert_eq!(world.sends[8].0, SECOND);
}

#[test]
fn an_answer_counts_up_to_the_timeout_and_not_after_it() {
    let net = Net::default();
    net.world().answers_after.extend([
        (host(1), SECOND - Duration::from_millis(1)),
        (host(2), SECOND * 3 / 2),
    ]);
    let first = net.scan("10.0.1.1");
    let rtt = Duration::from_millis(999);
    assert_eq!(first.results[0].finding, Finding::Replied { rtt });
    let second = net.scan("10.0.1.2");
    assert_eq!(second.results[0].finding, unknown(UnknownReason::NoReply));
}

#[test]
fn an_answer_that_waited_while_the_app_stood_still_is_not_missed() {
    let net = Net::default();
    let delay = Duration::from_millis(3);
    net.world().answers_after.insert(host(1), delay);
    net.world().stall = SECOND * 5;
    let finding = net.scan("10.0.1.1").results[0].finding;
    assert!(matches!(finding, Finding::Replied { .. }), "{finding:?}");
}

#[test]
fn a_reply_must_match_the_address_and_the_number_of_a_probe() {
    let net = Net::default();
    let wrong = [(host(9), 0), (host(1), 1)];
    let wrong = wrong.map(|(from, seq)| (Duration::ZERO, EchoReply { from, seq }));
    net.world().replies.extend(wrong);
    let report = net.scan("10.0.1.1");
    assert_eq!(report.results.len(), 1);
    assert_eq!(report.results[0].finding, unknown(UnknownReason::NoReply));
    assert!(net.world().replies.is_empty(), "both were read");
}

#[test]
fn arp_counts_only_when_it_is_newer_than_the_probe() {
    let net = Net::default();
    {
        let mut world = net.world();
        world.arp.insert(host(1), MAC);
        world.neighbors.insert(host(2), MAC.into());
        world.neighbors.insert(host(3), OTHER_MAC.into());
        world.arp.insert(host(3), MAC);
    }
    let present = |cached| ArpEvidence::Present {
        mac: MAC.into(),
        cached: Some(cached),
    };
    let fresh = &net.scan("10.0.1.1").results[0];
    assert_eq!(
        (&fresh.finding, &fresh.arp),
        (&Finding::ArpOnly, &present(false))
    );
    // The entry may be left over from a device that is gone.
    let cached = &net.scan("10.0.1.2").results[0];
    assert_eq!(cached.finding, unknown(UnknownReason::NoReply));
    assert_eq!(cached.arp, present(true));
    let replaced = &net.scan("10.0.1.3").results[0];
    assert_eq!(
        (&replaced.finding, &replaced.arp),
        (&Finding::ArpOnly, &present(false))
    );

    net.world().neighbors_unreadable = true;
    let unreadable = &net.scan("10.0.1.1").results[0];
    assert_eq!(unreadable.finding, unknown(UnknownReason::NoReply));
    assert_eq!(unreadable.arp, ArpEvidence::Unknown);

    net.world().neighbors_recover = true;
    let undated = &net.scan("10.0.1.1").results[0];
    assert_eq!(undated.finding, unknown(UnknownReason::NoReply));
    let mac = MAC.into();
    assert_eq!(undated.arp, ArpEvidence::Present { mac, cached: None });
}

#[test]
fn a_failed_send_is_unknown_and_the_scan_goes_on() {
    let net = Net::default();
    net.world().unsendable.insert(host(0));
    net.world().answers_after.insert(host(1), Duration::ZERO);
    let report = net.scan("10.0.1.0/31");
    assert_eq!(report.state, ScanState::Completed);
    let failed = UnknownReason::SendFailed { os_error: Some(64) };
    assert_eq!(report.results[0].finding, unknown(failed));
    assert!(matches!(report.results[1].finding, Finding::Replied { .. }));
    assert_eq!(
        net.world().sends[1].0,
        Duration::from_millis(50),
        "same rate"
    );
}

#[test]
fn cancel_ends_the_scan_and_nothing_is_sent_afterwards() {
    let net = Net::default();
    net.world().real_time = true;
    let mut scanner = Scanner::default();
    let offer = net.offer(&mut scanner, "10.0.1.0/24").unwrap();
    scanner.start(&offer.token).unwrap();
    while net.world().sends.len() < 3 {
        thread::sleep(Duration::from_millis(1));
    }
    let report = scanner.cancel().unwrap();
    let sent = net.world().sends.len();
    assert_eq!(report.state, ScanState::Cancelled);
    assert!((3..=8).contains(&sent), "{sent}");
    let count = |reason| {
        let matching = |result: &&ProbeResult| result.finding == unknown(reason);
        report.results.iter().filter(matching).count()
    };
    assert_eq!(count(UnknownReason::Interrupted), sent);
    assert_eq!(count(UnknownReason::NotProbed), 256 - sent);

    // The next scan keeps its distance from the cancelled one.
    let offer = net.offer(&mut scanner, "10.0.1.0/24").unwrap();
    scanner.start(&offer.token).unwrap();
    while net.world().sends.len() == sent {
        thread::sleep(Duration::from_millis(1));
    }
    drop(scanner);
    let after_drop = net.world().sends.len();
    thread::sleep(Duration::from_millis(120));
    let world = net.world();
    assert_eq!(world.sends.len(), after_drop, "dropping cancels too");
    assert!(world.sends[sent].0 - world.sends[sent - 1].0 >= Duration::from_millis(50));
}

#[test]
fn nothing_is_sent_without_a_valid_approval() {
    let net = Net::default();
    let mut scanner = Scanner::default();
    assert_eq!(scanner.start(""), Err(ScanError::ApprovalRequired));
    let first = net.offer(&mut scanner, "10.0.1.1").unwrap();
    assert_eq!(first.expires_in_seconds, 60);
    assert_eq!(scanner.start("wrong"), Err(ScanError::ApprovalRequired));

    let second = net.offer(&mut scanner, "10.0.1.2").unwrap();
    assert_ne!(first.token, second.token);
    let replaced = scanner.start(&first.token);
    assert_eq!(replaced, Err(ScanError::ApprovalRequired));

    net.world().now += APPROVAL_LIFETIME;
    let expired = scanner.start(&second.token);
    assert_eq!(expired, Err(ScanError::ApprovalExpired));

    // A refused request withdraws the previous offer as well.
    let third = net.offer(&mut scanner, "10.0.1.3").unwrap();
    net.offer(&mut scanner, "8.8.8.8").unwrap_err();
    let withdrawn = scanner.start(&third.token);
    assert_eq!(withdrawn, Err(ScanError::ApprovalRequired));
    assert_eq!(scanner.report(), None);
    assert_eq!(net.world().sends, []);

    let fourth = net.offer(&mut scanner, "10.0.1.4").unwrap();
    net.world().now += APPROVAL_LIFETIME - Duration::from_millis(1);
    scanner.start(&fourth.token).unwrap();
    finish(&scanner);
    let reused = scanner.start(&fourth.token);
    assert_eq!(reused, Err(ScanError::ApprovalRequired));
    assert_eq!(net.world().sends.len(), 1);
    assert_eq!(net.world().sends[0].1, host(4));
}

#[test]
fn one_scan_runs_at_a_time() {
    let net = Net::default();
    net.world().real_time = true;
    let mut scanner = Scanner::default();
    let first = net.offer(&mut scanner, "10.0.1.0/24").unwrap();
    let id = scanner.start(&first.token).unwrap();
    let second = net.offer(&mut scanner, "10.0.1.1").unwrap();
    let busy = scanner.start(&second.token);
    assert_eq!(busy, Err(ScanError::AlreadyRunning));
    scanner.cancel();
    assert!(scanner.start(&second.token).unwrap() > id, "still approved");
}

#[test]
fn targets_off_the_link_or_behind_a_gateway_are_refused() {
    let net = Net::default();
    let mut scanner = Scanner::default();
    for (range, reason) in [
        ("10.1.0.1", TargetError::OffLink),
        ("8.8.8.8", TargetError::OffLink),
        ("10.0.1.0/23", TargetError::TooManyAddresses { limit: 256 }),
        ("10.0.0.1", TargetError::NothingToProbe),
    ] {
        let refused = net.offer(&mut scanner, range);
        assert_eq!(refused, Err(ScanError::InvalidTargets { reason }));
    }
    // One routed address refuses the whole range.
    net.world().routed.insert(host(200));
    let refused = net.offer(&mut scanner, "10.0.1.0/24");
    assert_eq!(refused, Err(ScanError::NotDirect { address: host(200) }));
    assert_eq!(net.world().sends, []);
}

#[test]
fn a_route_that_changes_during_the_scan_stops_it() {
    let net = Net::default();
    net.world().reroute_after = Some(2);
    let report = net.scan("10.0.1.0/29");
    let error = ScanError::NotDirect { address: host(2) };
    assert_eq!(report.state, ScanState::Failed { error });
    assert_eq!(net.world().sends.len(), 2);
    assert_eq!(report.results.len(), 8, "every target has a result");
    assert_eq!(report.results[2].finding, unknown(UnknownReason::NotProbed));
}

#[test]
fn a_broken_socket_or_worker_is_a_failure() {
    let net = Net::default();
    net.world().receive_fails = true;
    let error = ScanError::SocketFailed { os_error: Some(6) };
    assert_eq!(net.scan("10.0.1.1").state, ScanState::Failed { error });

    let net = Net::default();
    net.world().panic_on_send = true;
    let error = ScanError::WorkerFailed;
    assert_eq!(net.scan("10.0.1.1").state, ScanState::Failed { error });
}

#[test]
fn unsuitable_adapters_are_refused_before_a_socket_is_opened() {
    type Change = fn(&mut Adapter);
    let offer = |change: Change| {
        let mut adapter = adapter();
        change(&mut adapter);
        let request = ScanRequest {
            interface: "en90".into(),
            range: "10.0.1.1".into(),
        };
        let inventory = NicInventory {
            adapters: vec![adapter],
        };
        Scanner::<Net>::default()
            .offer_with(&request, &inventory, |_| unreachable!())
            .unwrap_err()
    };
    let cases: [(Change, ScanError); 6] = [
        (|a| a.present = false, ScanError::AdapterNotFound),
        (|a| a.bsd_name = None, ScanError::AdapterNotFound),
        (|a| a.kind = AdapterKind::Vpn, ScanError::VpnUnsupported),
        (|a| a.link = LinkState::Down, ScanError::LinkDown),
        (|a| a.ipv4.clear(), ScanError::NoSubnet),
        (|a| a.ipv4[0].prefix = None, ScanError::NoSubnet),
    ];
    for (change, error) in cases {
        assert_eq!(offer(change), error);
    }
}

#[test]
fn reports_have_a_stable_json_form() {
    let net = Net::default();
    net.world().arp.insert(host(1), MAC);
    let mut report = net.scan("10.0.1.0/31");
    report.scan_id = 5;
    for result in &mut report.results {
        result.unix_micros = 9;
    }
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        json!({
            "scanId": 5, "interface": "en90", "state": "COMPLETED", "targetCount": 2,
            "results": [
                {"address": "10.0.1.0", "status": "UNKNOWN", "reason": {"code": "NO_REPLY"},
                 "arp": {"state": "ABSENT"}, "unixMicros": 9},
                {"address": "10.0.1.1", "status": "ARP_ONLY",
                 "arp": {"state": "PRESENT", "mac": MAC, "cached": false}, "unixMicros": 9},
            ],
        })
    );
    let refused = ScanError::InvalidTargets {
        reason: TargetError::TooManyAddresses { limit: 256 },
    };
    assert_eq!(
        serde_json::to_value(refused).unwrap(),
        json!({"code": "INVALID_TARGETS", "reason": {"code": "TOO_MANY_ADDRESSES", "limit": 256}})
    );
}
