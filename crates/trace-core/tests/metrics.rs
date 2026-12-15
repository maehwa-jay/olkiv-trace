//! The clock is fake: every test passes arrival and snapshot times explicitly.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use trace_core::freed::D1Error;
use trace_core::metrics::{
    Activity, Destination, FlowKey, GapEstimate, MAX_STREAMS, MAX_WINDOW_PACKETS, MetricsConfig,
    MetricsConfigError, Movement, StreamSnapshot, StreamTable,
};

const WINDOW: Duration = Duration::from_secs(1);

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn flow(source_port: u16) -> FlowKey {
    FlowKey {
        capture_point: "test:a".into(),
        src: SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 10), source_port),
        dst: Destination {
            address: Some(Ipv4Addr::new(192, 0, 2, 20)),
            port: 7000,
        },
    }
}

/// Test sender. Decoding is proven separately against hand-computed vectors.
fn packet(camera_id: u8, pan_units: i32, x_units: i32) -> [u8; 29] {
    let mut bytes = [0; 29];
    bytes[0] = 0xD1;
    bytes[1] = camera_id;
    bytes[2..5].copy_from_slice(&pan_units.to_be_bytes()[1..]);
    bytes[11..14].copy_from_slice(&x_units.to_be_bytes()[1..]);
    let sum: u32 = bytes.iter().map(|byte| u32::from(*byte)).sum();
    bytes[28] = (0x140 - sum % 256) as u8;
    bytes
}

fn corrupt(camera_id: u8) -> [u8; 29] {
    let mut bytes = packet(camera_id, 0, 0);
    bytes[28] ^= 0xFF;
    bytes
}

fn table(expected_pps: Option<f64>) -> StreamTable {
    StreamTable::new(MetricsConfig::new(expected_pps, WINDOW, None).unwrap())
}

fn send(table: &mut StreamTable, arrivals_ms: impl IntoIterator<Item = u64>) {
    for at in arrivals_ms {
        table
            .observe(&flow(5000), ms(at), &packet(1, 0, 0))
            .unwrap();
    }
}

fn only(table: &StreamTable, now_ms: u64) -> StreamSnapshot {
    let mut streams = table.snapshot(ms(now_ms)).streams;
    assert_eq!(streams.len(), 1);
    streams.remove(0)
}

fn assert_close(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("a measured value");
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

#[test]
fn steady_stream() {
    let mut table = table(Some(50.0));
    send(&mut table, (0..=100).map(|n| n * 20));
    let stream = only(&table, 2000);
    assert_eq!(stream.activity, Activity::Active);
    assert_eq!(stream.valid_packets, 101);
    assert_close(stream.pps, 50.0);
    assert_close(stream.interarrival_jitter_ms, 0.0);
    assert_eq!(stream.last_seen_age_ms, 0.0);
    assert_eq!(stream.window_ms, 1000.0);
    assert_eq!(stream.gap_estimate, Some(GapEstimate::default()));
    assert_eq!(only(&table, 2015).last_seen_age_ms, 15.0);
}

#[test]
fn values_are_unknown_until_there_is_enough_evidence() {
    let mut table = table(None);
    assert!(table.snapshot(ms(5000)).streams.is_empty());

    send(&mut table, [5000]);
    let one = only(&table, 5000);
    assert_eq!((one.pps, one.interarrival_jitter_ms), (None, None));
    assert_eq!(one.movement, Movement::Unknown);

    // Two packets make one interval, which has no spread to measure.
    send(&mut table, [5020]);
    assert_eq!(only(&table, 5020).interarrival_jitter_ms, None);

    send(&mut table, [5040]);
    let early = only(&table, 5999);
    assert_eq!(early.pps, None);
    assert_close(early.interarrival_jitter_ms, 0.0);
    assert_eq!(early.window_ms, 999.0);

    // The window (5000, 6000] holds the packets at 5020 and 5040.
    assert_close(only(&table, 6000).pps, 2.0);
}

#[test]
fn irregular_stream_has_the_known_jitter() {
    // Intervals 10 and 30: mean 20, deviation 10.
    let mut table_a = table(None);
    send(&mut table_a, [0, 10, 40, 50, 80]);
    assert_close(only(&table_a, 80).interarrival_jitter_ms, 10.0);

    // Intervals 20, 40, 40, 40, 50, 50, 70, 90: mean 50, squares sum to
    // 900 + 300 + 0 + 400 + 1600 = 3200, over 8 = 400, so the deviation is 20.
    let mut table_b = table(None);
    send(&mut table_b, [0, 20, 60, 100, 140, 190, 240, 310, 400]);
    assert_close(only(&table_b, 400).interarrival_jitter_ms, 20.0);
}

#[test]
fn window_values_forget_older_packets() {
    let mut table = table(None);
    // Irregular for one second, then steady at 25 pps for another.
    send(&mut table, [0, 10, 400, 410, 900, 1000]);
    assert!(only(&table, 1000).interarrival_jitter_ms.unwrap() > 100.0);
    send(&mut table, (1..=25).map(|n| 1000 + n * 40));
    let stream = only(&table, 2000);
    assert_close(stream.pps, 25.0);
    assert_close(stream.interarrival_jitter_ms, 0.0);
    assert_eq!(stream.valid_packets, 31);
}

#[test]
fn silent_stream_turns_quiet_then_stale_then_recovers() {
    // 50 pps: the limit is max(500 ms, 5 * 20 ms) = 500 ms, and quiet starts at 250 ms.
    let mut table = table(Some(50.0));
    send(&mut table, (0..=100).map(|n| n * 20));
    let activity = |table: &StreamTable, now| only(table, now).activity;
    assert_eq!(activity(&table, 2250), Activity::Active);
    assert_eq!(activity(&table, 2251), Activity::Quiet);
    assert_eq!(activity(&table, 2500), Activity::Quiet);
    assert_eq!(activity(&table, 2501), Activity::Stale);

    let silent = only(&table, 4000);
    assert_close(silent.pps, 0.0);
    assert_eq!(silent.interarrival_jitter_ms, None);
    assert_eq!(silent.last_seen_age_ms, 2000.0);
    assert_eq!(silent.recoveries, 0);

    send(&mut table, (0..=200).map(|n| 4000 + n * 20));
    let back = only(&table, 8000);
    assert_eq!((back.activity, back.recoveries), (Activity::Active, 1));
}

#[test]
fn recovered_is_shown_for_three_seconds_and_silence_overrides_it() {
    let mut table = table(None);
    send(&mut table, [0, 2000]);
    // Exactly at the 2 s limit is not stale, so nothing has recovered.
    assert_eq!(only(&table, 2000).recoveries, 0);

    send(&mut table, [4001]);
    let back = only(&table, 4001);
    assert_eq!((back.activity, back.recoveries), (Activity::Recovered, 1));
    assert_eq!(only(&table, 5002).activity, Activity::Quiet);

    send(&mut table, (1..=29).map(|n| 4001 + n * 100));
    assert_eq!(only(&table, 7000).activity, Activity::Recovered);
    assert_eq!(only(&table, 7001).activity, Activity::Active);
    assert_eq!(only(&table, 8902).activity, Activity::Stale);
}

#[test]
fn stale_limit_follows_the_expected_rate_or_the_setting() {
    let stale_at = |pps, setting, now| {
        let config = MetricsConfig::new(pps, WINDOW, setting).unwrap();
        let mut table = StreamTable::new(config);
        send(&mut table, [0]);
        only(&table, now).activity == Activity::Stale
    };
    // Five intervals at 5 pps are one second.
    assert!(!stale_at(Some(5.0), None, 1000));
    assert!(stale_at(Some(5.0), None, 1001));
    assert!(!stale_at(None, None, 2000));
    assert!(stale_at(None, None, 2001));
    assert!(stale_at(Some(5.0), Some(ms(300)), 301));
}

#[test]
fn gaps_are_estimated_only_with_an_expected_rate() {
    // One interval of 29 ms is merely late, 60 ms leaves two slots, 30 ms leaves one.
    let arrivals = [0, 20, 49, 109, 139, 159];
    let mut with_rate = table(Some(50.0));
    send(&mut with_rate, arrivals);
    assert_eq!(
        only(&with_rate, 159).gap_estimate,
        Some(GapEstimate {
            long_intervals: 2,
            unfilled_slots: 3
        })
    );

    let mut without_rate = table(None);
    send(&mut without_rate, arrivals);
    assert_eq!(only(&without_rate, 159).gap_estimate, None);
}

#[test]
fn same_camera_id_from_two_sources_stays_separate() {
    let mut table = table(None);
    let mut other_point = flow(5000);
    other_point.capture_point = "test:b".into();
    let mut unknown_destination = flow(5000);
    unknown_destination.dst.address = None;
    let mut other_port = flow(5000);
    other_port.dst.port = 7001;
    let mut other_host = flow(5000);
    other_host.src.set_ip(Ipv4Addr::new(192, 0, 2, 11));

    let flows = [
        flow(5000),
        flow(5001),
        other_host,
        other_port,
        unknown_destination,
        other_point,
    ];
    for (index, flow) in flows.iter().enumerate() {
        for n in 0..=index as u64 {
            table.observe(flow, ms(n), &packet(7, 0, 0)).unwrap();
        }
    }
    table.observe(&flows[0], ms(9), &packet(8, 0, 0)).unwrap();
    table.observe(&flows[1], ms(9), &corrupt(7)).unwrap_err();

    let streams = table.snapshot(ms(10)).streams;
    assert_eq!(streams.len(), 7);
    for (index, flow) in flows.iter().enumerate() {
        let stream = streams
            .iter()
            .find(|stream| stream.key.flow == *flow && stream.key.camera_id == 7)
            .unwrap();
        assert_eq!(stream.valid_packets, index as u64 + 1);
        assert_eq!(stream.checksum_errors, u64::from(index == 1));
    }
}

#[test]
fn checksum_errors_never_count_as_valid_arrivals() {
    let mut table = table(None);
    table.observe(&flow(5000), ms(0), &corrupt(1)).unwrap_err();
    let before = table.snapshot(ms(0));
    assert!(before.streams.is_empty(), "a bad packet creates no stream");
    assert_eq!(before.unattributed_checksum_errors, 1);

    send(&mut table, [10]);
    let error = table.observe(&flow(5000), ms(60), &corrupt(1));
    assert!(matches!(error, Err(D1Error::ChecksumMismatch { .. })));
    // Another ID on the same flow, then payloads that are not D1 at all.
    table.observe(&flow(5000), ms(61), &corrupt(2)).unwrap_err();
    table.observe(&flow(5000), ms(62), &[]).unwrap_err();
    table.observe(&flow(5000), ms(63), &[0; 29]).unwrap_err();

    let stream = only(&table, 110);
    assert_eq!((stream.valid_packets, stream.checksum_errors), (1, 1));
    assert_eq!(stream.last_seen_age_ms, 100.0);
    assert_eq!(table.snapshot(ms(110)).unattributed_checksum_errors, 2);
}

/// Streams 50 pps for `count` packets and returns the movement at the last one.
fn movement(count: i32, pose: impl Fn(i32) -> (i32, i32)) -> Movement {
    let mut table = table(None);
    for n in 0..count {
        let (pan, x) = pose(n);
        let at = ms(n as u64 * 20);
        table.observe(&flow(5000), at, &packet(1, pan, x)).unwrap();
    }
    only(&table, (count as u64 - 1) * 20).movement
}

#[test]
fn moving_and_static() {
    // 327 pan units are just under 0.01 degrees and 6 position units under 0.1 mm.
    assert_eq!(movement(51, |_| (32768, -640)), Movement::Static);
    assert_eq!(movement(51, |n| (n % 2 * 327, n % 2 * 6)), Movement::Static);
    assert_eq!(movement(51, |n| (n % 2 * 328, 0)), Movement::Moving);
    assert_eq!(movement(51, |n| (0, n % 2 * 7)), Movement::Moving);
    // Movement is proven at once, rest only by a full window.
    assert_eq!(movement(2, |n| (n * 32768, 0)), Movement::Moving);
    assert_eq!(movement(50, |_| (0, 0)), Movement::Unknown);
}

#[test]
fn noise_across_the_half_turn_is_static() {
    let half_turn = 180 * 32768;
    assert_eq!(
        movement(51, |n| (if n % 2 == 0 { half_turn } else { -half_turn }, 0)),
        Movement::Static
    );
}

#[test]
fn movement_is_unknown_when_stale_and_until_a_full_window_after_recovery() {
    let config = MetricsConfig::new(None, WINDOW, Some(ms(300))).unwrap();
    let mut table = StreamTable::new(config);
    send(&mut table, (0..=50).map(|n| n * 20));
    assert_eq!(only(&table, 1300).movement, Movement::Static);
    assert_eq!(only(&table, 1301).movement, Movement::Unknown);
    send(&mut table, (0..50).map(|n| 2000 + n * 20));
    assert_eq!(only(&table, 2999).movement, Movement::Unknown);
    send(&mut table, [3000]);
    assert_eq!(only(&table, 3000).movement, Movement::Static);
}

#[test]
fn a_clock_that_steps_back_is_held() {
    let mut table = table(Some(50.0));
    send(&mut table, [100, 120, 90, 140]);
    let stream = only(&table, 50);
    assert_eq!(stream.last_seen_age_ms, 0.0);
    assert_eq!(stream.valid_packets, 4);
    // Intervals 20, 0, 20: mean 40/3, variance 800/9.
    assert_close(stream.interarrival_jitter_ms, (800.0_f64 / 9.0).sqrt());
}

#[test]
fn a_flood_shortens_the_window_but_keeps_the_rate_exact() {
    let mut table = table(None);
    let arrival = |n: u64| Duration::from_micros(n * 100);
    for n in 0..=20_000 {
        table
            .observe(&flow(5000), arrival(n), &packet(1, 0, 0))
            .unwrap();
    }
    let stream = only(&table, 2000);
    assert_close(stream.pps, 10_000.0);
    assert_close(
        Some(stream.window_ms),
        MAX_WINDOW_PACKETS as f64 / 10_000.0 * 1000.0,
    );
    // Once the flood has left the window, the full window applies again.
    assert_eq!(only(&table, 4000).window_ms, 1000.0);
    assert_close(only(&table, 4000).pps, 0.0);
}

#[test]
fn the_number_of_streams_is_bounded_and_the_excess_is_counted() {
    let mut table = table(None);
    let limit = MAX_STREAMS as u16;
    for port in 0..limit {
        let at = ms(u64::from(port));
        table.observe(&flow(port), at, &packet(1, 0, 0)).unwrap();
    }
    table
        .observe(&flow(limit), ms(100), &packet(1, 0, 0))
        .unwrap();
    let full = table.snapshot(ms(100));
    assert_eq!(full.streams.len(), MAX_STREAMS);
    assert_eq!((full.untracked_packets, full.evicted_streams), (1, 0));

    // At 2001 ms only port 0, last seen at 0 ms, is past the 2 s limit.
    table
        .observe(&flow(limit), ms(2001), &packet(1, 0, 0))
        .unwrap();
    let after = table.snapshot(ms(2001));
    assert_eq!(after.streams.len(), MAX_STREAMS);
    assert_eq!((after.untracked_packets, after.evicted_streams), (1, 1));
    let ports: Vec<u16> = after
        .streams
        .iter()
        .map(|s| s.key.flow.src.port())
        .collect();
    assert_eq!(ports, (1..=limit).collect::<Vec<_>>());
}

#[test]
fn settings_out_of_range_are_rejected() {
    for pps in [0.0, -60.0, 0.99, 10_001.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            MetricsConfig::new(Some(pps), WINDOW, None),
            Err(MetricsConfigError::InvalidExpectedRate)
        );
    }
    for window in [Duration::ZERO, ms(99), ms(10_001), Duration::MAX] {
        assert_eq!(
            MetricsConfig::new(None, window, None),
            Err(MetricsConfigError::InvalidWindow)
        );
    }
    for stale_after in [Duration::ZERO, Duration::MAX] {
        assert_eq!(
            MetricsConfig::new(None, WINDOW, Some(stale_after)),
            Err(MetricsConfigError::InvalidStaleAfter)
        );
    }
    for pps in [1.0, 23.976, 59.94, 10_000.0] {
        assert!(MetricsConfig::new(Some(pps), WINDOW, None).is_ok());
    }
}

#[test]
fn the_contract_claims_neither_packet_loss_nor_latency() {
    let mut table = table(Some(50.0));
    let mut flow = flow(5000);
    flow.dst.address = None;
    for at in [0, 500, 1000] {
        table.observe(&flow, ms(at), &packet(1, 0, 0)).unwrap();
    }
    let json = serde_json::to_string(&table.snapshot(ms(1000))).unwrap();
    assert_eq!(
        json,
        concat!(
            r#"{"streams":[{"key":{"capturePoint":"test:a","src":"192.0.2.10:5000","#,
            r#""dst":{"address":null,"port":7000},"cameraId":1},"activity":"ACTIVE","#,
            r#""movement":"STATIC","validPackets":3,"checksumErrors":0,"recoveries":0,"#,
            r#""lastSeenAgeMs":0.0,"windowMs":1000.0,"pps":2.0,"interarrivalJitterMs":null,"#,
            r#""gapEstimate":{"longIntervals":2,"unfilledSlots":48}}],"#,
            r#""unattributedChecksumErrors":0,"evictedStreams":0,"untrackedPackets":0}"#
        )
    );
    let lower = json.to_lowercase();
    for claim in ["loss", "lost", "latency", "delay", "missing"] {
        assert!(!lower.contains(claim), "{claim} cannot be measured from D1");
    }
}

#[test]
fn time_in_which_the_app_did_not_listen_is_no_fault_of_the_sender() {
    let mut table = table(Some(50.0));
    send(&mut table, (0..=2000).step_by(20));
    table.capture_interrupted();
    send(&mut table, (9000..=9500).step_by(20));
    let stream = only(&table, 9500);
    assert_eq!(stream.gap_estimate, Some(GapEstimate::default()));
    assert_eq!(stream.recoveries, 0);
    assert_eq!(stream.activity, Activity::Active);
    assert_eq!(stream.interarrival_jitter_ms, Some(0.0));
    assert_eq!(stream.pps, None, "not a full window since the interruption");
    assert_eq!(stream.movement, Movement::Unknown);
    assert_eq!(stream.valid_packets, 101 + 26);

    // Only the first silence is excused.
    send(&mut table, [9600]);
    let gaps = only(&table, 9600).gap_estimate.unwrap();
    assert_eq!((gaps.long_intervals, gaps.unfilled_slots), (1, 4));
}
