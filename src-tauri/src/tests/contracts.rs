//! Keeps `src/lib/contracts.ts` true. Rust writes one value of every contract shape to
//! `src/lib/contracts.samples.ts`, and the TypeScript type check compares them with the
//! types, including missing and unknown fields.
//!
//! After a deliberate change: `UPDATE_CONTRACTS=1 cargo test -p olkiv-trace contracts`.

use std::fs;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use trace_capture::frame::SkippedFrames;
use trace_capture::session::{ObservedPacket, Packet, SessionState, SessionStats};
use trace_capture::{BindFailure, CaptureError};
use trace_core::AppInfo;
use trace_core::freed::{D1Error, decode_d1};
use trace_core::ipv4::CidrError;
use trace_core::metrics::{
    Activity, Destination, FlowKey, GapEstimate, MetricsSnapshot, Movement, StreamKey,
    StreamSnapshot,
};
use trace_core::profile::{
    ImportError, NicRef, ProfileError, ProfileInput, StoreError, StoredProfile,
};
use trace_core::scan::{ScanTargets, TargetError};
use trace_net::inventory::{
    Adapter, AdapterKind, InventoryError, Ipv4Assignment, Ipv4Method, LinkState, NetworkService,
    NicInventory,
};
use trace_net::scan::{
    ArpEvidence, Finding, ProbeResult, ScanError, ScanOffer, ScanReport, ScanRequest, ScanState,
    UnknownReason,
};

use crate::capture::{CaptureBatch, CaptureRequest, SessionError};
use crate::commands::ProfileList;

const HEADER: &str = "\
// Written by the test in src-tauri/src/tests/contracts.rs. Do not edit.
import type * as c from \"./contracts\";
";

struct Samples(String);

impl Samples {
    fn add(&mut self, name: &str, ts_type: &str, value: &impl Serialize) {
        let json = serde_json::to_string_pretty(value).unwrap();
        self.0 += &format!("\nexport const {name} = {json} satisfies {ts_type};\n");
    }

    /// Values that TypeScript sends. Rust has to accept each of them.
    fn add_input<T: DeserializeOwned>(&mut self, name: &str, ts_type: &str, values: Value) {
        for value in values.as_array().unwrap() {
            serde_json::from_value::<T>(value.clone()).unwrap();
        }
        self.add(name, ts_type, &values);
    }
}

#[test]
fn the_typescript_samples_are_what_rust_serializes() {
    let mut samples = Samples(HEADER.into());
    let app_info = AppInfo {
        version: "1.2.3",
        os: "macos",
        arch: "aarch64",
    };
    samples.add("appInfo", "c.AppInfo", &app_info);
    add_inventory(&mut samples);
    add_profiles(&mut samples);
    add_capture(&mut samples);
    add_scans(&mut samples);

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib/contracts.samples.ts");
    if std::env::var_os("UPDATE_CONTRACTS").is_some() {
        fs::write(&path, &samples.0).unwrap();
    }
    assert!(
        fs::read_to_string(&path).unwrap_or_default() == samples.0,
        "a serialized type changed: update contracts.ts and the samples"
    );
}

fn add_inventory(samples: &mut Samples) {
    let address = Ipv4Assignment {
        address: Ipv4Addr::new(2, 0, 0, 10),
        prefix: Some(24),
    };
    let service = |method, known: bool| NetworkService {
        id: "8D6C".into(),
        name: known.then(|| "USB LAN".into()),
        enabled: known,
        ipv4_method: method,
        static_ipv4: if known { vec![address] } else { vec![] },
        static_router: known.then_some(Ipv4Addr::new(2, 0, 0, 1)),
    };
    let adapter = |kind, link, known: bool| Adapter {
        bsd_name: known.then(|| "en7".into()),
        present: known,
        hardware_name: known.then(|| "USB LAN".into()),
        kind,
        mac: known.then(|| "02:00:00:00:00:01".into()),
        hardware_mac: known.then(|| "02:00:00:00:00:01".into()),
        link,
        speed_bps: known.then_some(1_000_000_000),
        ipv4: vec![Ipv4Assignment {
            prefix: known.then_some(24),
            ..address
        }],
        gateway: known.then_some(Ipv4Addr::new(2, 0, 0, 1)),
        default_route: known,
        fingerprint: known.then(|| "ethernet/02:00:00:00:00:01".into()),
        services: vec![
            service(Ipv4Method::Static, true),
            service(Ipv4Method::Dhcp, false),
            service(Ipv4Method::Other, false),
            service(Ipv4Method::Unknown, false),
        ],
    };
    let inventory = NicInventory {
        adapters: vec![
            adapter(AdapterKind::Ethernet, LinkState::Up, true),
            adapter(AdapterKind::Wifi, LinkState::Down, false),
            adapter(AdapterKind::Vpn, LinkState::Unknown, false),
            adapter(AdapterKind::Virtual, LinkState::Unknown, false),
        ],
    };
    samples.add("nicInventory", "c.NicInventory", &inventory);
    let errors = [
        InventoryError::InterfaceListUnavailable,
        InventoryError::NetworkStateUnavailable,
        InventoryError::NetworkSettingsUnavailable,
    ];
    samples.add("inventoryErrors", "c.InventoryError[]", &errors);
}

fn add_profiles(samples: &mut Samples) {
    let full = json!({
        "name": "Stage",
        "nic": NicRef {
            fingerprint: "ethernet/02:00:00:00:00:01".into(),
            label: "USB LAN".into(),
        },
        "ipv4": "2.0.0.10/24",
        "target": "2.0.0.5",
        "ports": [45127],
        "expectedRate": 59.94,
        "cameraId": 7,
        "aliases": [{ "address": "2.0.0.5", "name": "Receiver" }],
    });
    let profiles = [full.clone(), json!({ "name": "Empty" })];
    let stored = profiles.iter().zip(1..).map(|(input, id)| StoredProfile {
        id,
        profile: serde_json::from_value::<ProfileInput>(input.clone())
            .unwrap()
            .validate()
            .unwrap(),
    });
    let list = ProfileList {
        profiles: stored.collect(),
        damaged_file: Some("/profiles.damaged-1.json".into()),
    };
    samples.add("profileList", "c.ProfileList", &list);
    samples.add_input::<ProfileInput>("profileInputs", "c.ProfileInput[]", json!(profiles));

    let invalid = |reason| StoreError::InvalidProfile { reason };
    let rejected = |reason| StoreError::ImportRejected { reason };
    let ipv4 = |reason| invalid(ProfileError::InvalidIpv4 { reason });
    let errors = [
        invalid(ProfileError::InvalidName),
        invalid(ProfileError::InvalidNic),
        ipv4(CidrError::InvalidAddress),
        ipv4(CidrError::InvalidPrefix),
        ipv4(CidrError::UnusableHost),
        invalid(ProfileError::InvalidTarget),
        invalid(ProfileError::InvalidPort { port: -1 }),
        invalid(ProfileError::DuplicatePort { port: 1 }),
        invalid(ProfileError::TooManyPorts),
        invalid(ProfileError::InvalidExpectedRate),
        invalid(ProfileError::InvalidCameraId),
        invalid(ProfileError::InvalidAlias { index: 0 }),
        invalid(ProfileError::DuplicateAlias { index: 1 }),
        invalid(ProfileError::TooManyAliases),
        StoreError::ProfileNotFound { id: 9 },
        StoreError::TooManyProfiles,
        rejected(ImportError::TooLarge),
        rejected(ImportError::Malformed),
        rejected(ImportError::UnsupportedVersion { found: 2 }),
        rejected(ImportError::InvalidProfile {
            index: 0,
            reason: ProfileError::InvalidName,
        }),
        StoreError::StoreInUse,
        StoreError::UnsupportedVersion { found: 2 },
        StoreError::StorageFull,
        StoreError::StorageFailed { os_error: Some(13) },
        StoreError::StorageFailed { os_error: None },
    ];
    samples.add("storeErrors", "c.StoreError[]", &errors);
}

fn add_capture(samples: &mut Samples) {
    let requests = json!([
        {
            "source": {
                "provider": "DIRECT_UDP",
                "address": "0.0.0.0",
                "port": 45127,
                "interface": null,
            },
            "expectedRate": 59.94,
        },
        {
            "source": {
                "provider": "PCAP",
                "interface": "en7",
                "filter": "udp port 45127",
                "promiscuous": true,
            },
            "expectedRate": null,
        },
    ]);
    samples.add_input::<CaptureRequest>("captureRequests", "c.CaptureRequest[]", requests);

    let bind = |reason| CaptureError::BindFailed {
        reason,
        os_error: Some(48),
    };
    let capture_errors = [
        CaptureError::MulticastUnsupported,
        CaptureError::InterfaceNotFound { name: "en9".into() },
        bind(BindFailure::AddressInUse),
        bind(BindFailure::AddressNotAvailable),
        bind(BindFailure::PermissionDenied),
        bind(BindFailure::Other),
        CaptureError::SocketFailed { os_error: None },
        CaptureError::PermissionDenied,
        CaptureError::InterfaceDown { name: "en9".into() },
        CaptureError::FilterNameNotAllowed {
            word: "example".into(),
        },
        CaptureError::FilterInvalid {
            detail: "syntax error".into(),
        },
        CaptureError::UnsupportedLinkType { link_type: 127 },
        CaptureError::PcapFailed {
            detail: "read error".into(),
        },
        CaptureError::FileUnreadable { os_error: Some(2) },
        CaptureError::FileInvalid {
            detail: "truncated".into(),
        },
        CaptureError::WorkerFailed,
    ];
    samples.add("captureErrors", "c.CaptureError[]", &capture_errors);
    let session_errors = [
        SessionError::InvalidAddress,
        SessionError::InvalidPort,
        SessionError::InvalidExpectedRate,
        SessionError::TooManySessions,
        SessionError::SessionNotFound { session_id: 3 },
        SessionError::Capture(CaptureError::PermissionDenied),
    ];
    samples.add("sessionErrors", "c.SessionError[]", &session_errors);

    let stats = |state, known: bool| SessionStats {
        session_id: 7,
        state,
        received_packets: 3,
        received_bytes: 60,
        queue_drops: 0,
        kernel_drops: known.then_some(1),
        skipped_frames: known.then(SkippedFrames::default),
    };
    let failed = SessionState::Failed {
        error: CaptureError::InterfaceNotFound { name: "en7".into() },
    };
    let all_stats = [
        stats(SessionState::Running, false),
        stats(SessionState::Stopped, true),
        stats(failed, true),
    ];
    samples.add("sessionStats", "c.SessionStats[]", &all_stats);

    let batch = CaptureBatch {
        batch: 1,
        last: false,
        elapsed_ms: 100.5,
        packets: packets(),
        omitted_packets: 0,
        stats: stats(SessionState::Running, false),
        metrics: metrics(),
    };
    samples.add("captureBatch", "c.CaptureBatch", &batch);
}

fn add_scans(samples: &mut Samples) {
    let requests = json!([{ "interface": "en7", "range": "2.0.0.0/30" }]);
    samples.add_input::<ScanRequest>("scanRequests", "c.ScanRequest[]", requests);

    let address = |host| Ipv4Addr::new(2, 0, 0, host);
    let offer = ScanOffer {
        token: "00c0ffee00c0ffee".into(),
        interface: "en7".into(),
        targets: ScanTargets {
            addresses: vec![address(1), address(2)],
            excluded: vec![address(0), address(3)],
        },
        expires_in_seconds: 60,
    };
    samples.add("scanOffer", "c.ScanOffer", &offer);

    let target = |reason| ScanError::InvalidTargets { reason };
    let errors = [
        ScanError::AdaptersUnavailable {
            reason: InventoryError::InterfaceListUnavailable,
        },
        ScanError::AdapterNotFound,
        ScanError::VpnUnsupported,
        ScanError::LinkDown,
        ScanError::NoSubnet,
        target(TargetError::InvalidRange),
        target(TargetError::TooManyAddresses { limit: 256 }),
        target(TargetError::OffLink),
        target(TargetError::NothingToProbe),
        ScanError::NotDirect {
            address: address(1),
        },
        ScanError::RouteUnavailable { os_error: Some(51) },
        ScanError::SocketFailed { os_error: None },
        ScanError::ApprovalRequired,
        ScanError::ApprovalExpired,
        ScanError::AlreadyRunning,
        ScanError::WorkerFailed,
    ];
    samples.add("scanErrors", "c.ScanError[]", &errors);

    let arp = |cached| ArpEvidence::Present {
        mac: "02:00:00:00:00:05".into(),
        cached,
    };
    let unknown = |reason| Finding::Unknown { reason };
    let rtt = Duration::from_micros(420);
    let results = [
        (Finding::Replied { rtt }, arp(Some(false))),
        (Finding::ArpOnly, arp(Some(false))),
        (unknown(UnknownReason::NoReply), arp(Some(true))),
        (
            unknown(UnknownReason::SendFailed { os_error: Some(65) }),
            arp(None),
        ),
        (unknown(UnknownReason::Interrupted), ArpEvidence::Absent),
        (unknown(UnknownReason::NotProbed), ArpEvidence::Unknown),
    ];
    let report = |state| ScanReport {
        scan_id: 1,
        interface: "en7".into(),
        state,
        target_count: results.len(),
        results: results
            .iter()
            .zip(1..)
            .map(|((finding, arp), host)| ProbeResult {
                address: address(host),
                finding: *finding,
                arp: arp.clone(),
                unix_micros: 1_797_348_170_342_920,
            })
            .collect(),
    };
    let reports = [
        report(ScanState::Running),
        report(ScanState::Completed),
        report(ScanState::Cancelled),
        report(ScanState::Failed {
            error: ScanError::WorkerFailed,
        }),
    ];
    samples.add("scanReports", "c.ScanReport[]", &reports);
}

fn flow(address: Option<Ipv4Addr>) -> FlowKey {
    FlowKey {
        capture_point: "direct_udp:en7".into(),
        src: SocketAddrV4::new(Ipv4Addr::new(2, 0, 0, 20), 50000),
        dst: Destination {
            address,
            port: 45127,
        },
    }
}

/// The vector from `OLKIV_TRACE_Task_16_Addendum.md`, then one packet for each error.
fn packets() -> Vec<ObservedPacket> {
    let valid = [
        0xD1, 0x07, 0x2D, 0x00, 0x00, 0xE9, 0x40, 0x00, 0x01, 0x20, 0x00, 0x01, 0x34, 0xA0, 0xFF,
        0x72, 0x10, 0x01, 0x77, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1B,
    ];
    let mut bad_checksum = valid;
    bad_checksum[28] = 0;
    let payloads = [
        valid.to_vec(),
        bad_checksum.to_vec(),
        vec![0; 29],
        b"hi".to_vec(),
    ];
    let packets: Vec<_> = payloads
        .into_iter()
        .zip(1..)
        .map(|(payload, seq)| {
            let decoded = decode_d1(&payload);
            ObservedPacket {
                d1: decoded.as_ref().ok().cloned(),
                d1_error: decoded.err(),
                packet: Packet {
                    seq,
                    at: Duration::from_micros(16_500 * seq),
                    unix_micros: 1_797_348_170_342_920,
                    flow: flow((seq == 1).then_some(Ipv4Addr::new(2, 0, 0, 10))),
                    payload,
                },
            }
        })
        .collect();
    assert!(packets[0].d1.is_some());
    assert!(matches!(
        packets[1].d1_error,
        Some(D1Error::ChecksumMismatch { .. })
    ));
    assert!(matches!(
        packets[2].d1_error,
        Some(D1Error::InvalidHeader { .. })
    ));
    assert!(matches!(
        packets[3].d1_error,
        Some(D1Error::InvalidLength { .. })
    ));
    packets
}

fn metrics() -> MetricsSnapshot {
    let stream = |camera_id, activity, movement, known: bool| StreamSnapshot {
        key: StreamKey {
            flow: flow(None),
            camera_id,
        },
        activity,
        movement,
        valid_packets: 1,
        checksum_errors: 1,
        recoveries: 0,
        last_seen_age_ms: 84.0,
        window_ms: 84.0,
        pps: known.then_some(59.5),
        interarrival_jitter_ms: known.then_some(0.25),
        gap_estimate: known.then(GapEstimate::default),
    };
    MetricsSnapshot {
        streams: vec![
            stream(1, Activity::Active, Movement::Unknown, false),
            stream(2, Activity::Quiet, Movement::Moving, true),
            stream(3, Activity::Stale, Movement::Static, true),
            stream(4, Activity::Recovered, Movement::Static, true),
        ],
        unattributed_checksum_errors: 0,
        evicted_streams: 0,
        untracked_packets: 0,
    }
}
