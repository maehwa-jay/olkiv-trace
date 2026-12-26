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
use trace_capture::export::{ExportFormat, ExportSummary, Exported, SavedDiagnosis};
use trace_capture::folder::{FileKind, FolderEntry, RecordingError};
use trace_capture::frame::{LinkType, SkippedFrames};
use trace_capture::generator::{
    GeneratorError, GeneratorPath, GeneratorPlan, GeneratorRequest, GeneratorState,
    GeneratorStatus, StopReason as GeneratorStopReason,
};
use trace_capture::record::{RecordingState, RecordingStatus};
use trace_capture::relay::{
    Field, RelayError, RelayPath, RelayPlan, RelayRequest, RelayState, RelayStatus, StopReason,
};
use trace_capture::session::{
    ObservedPacket, Packet, PacketClock, SessionState, SessionStats, SourceFacts,
};
use trace_capture::{BindFailure, CaptureError};
use trace_core::AppInfo;
use trace_core::diagnosis::{CapturePoint, Evidence, NextStep, Observations, Provider, diagnose};
use trace_core::events::{Event, EventLog, LoggedEvent, PortOutcome};
use trace_core::freed::{D1Error, D1Field, decode_d1};
use trace_core::ipv4::{CidrError, Ipv4Cidr};
use trace_core::metrics::{
    Activity, Destination, FlowKey, GapEstimate, MetricsSnapshot, Movement, Reception, Signal,
    StreamKey, StreamSnapshot,
};
use trace_core::profile::{
    ImportCandidate, ImportError, MAX_IMPORT_BYTES, NicRef, ProfileError, ProfileInput, RelayField,
    StoreError, StoredProfile,
};
use trace_core::scan::{PortError, ScanTargets, TargetError};
use trace_core::signal::{SignalError, TestSignal};
use trace_core::snapshot::{Configuration, MAX_SNAPSHOTS, SnapshotError, compare};
use trace_core::storage::StorageError;
use trace_net::change::{
    AdapterIdentity, ChangeError, ChangeKind, ChangeOutcome, ChangePlan, ChangeRecord,
    ChangeReport, ChangeRequest, CurrentState, DefaultRouteEffect, Failure, Ipv4Settings,
    ObservedIpv4, PlannedChange, RecordState, RecoveryOffer, Refusal, Restoration, Warning,
};
use trace_net::inventory::{
    Adapter, AdapterKind, InventoryError, Ipv4Assignment, Ipv4Method, LinkState, NetworkService,
    NicInventory,
};
use trace_net::ports::PortOwner;
use trace_net::route::{
    Neighbor, NeighborState, NextHop, RouteAnswer, RouteEntry, RouteError, RouteResult,
};
use trace_net::scan::{
    ArpEvidence, Finding, PingOffer, PingOutcome, PingReport, PingRequest, PingSample, PortResult,
    PortStatus, ProbeResult, RttSummary, ScanError, ScanOffer, ScanReport, ScanRequest, ScanState,
    TcpOffer, TcpReport, TcpRequest, UnknownReason,
};
use trace_net::secondary::{
    NewService, OwnedService, Ownership, OwnershipRecord, PlannedStep,
    RecordState as SecondaryRecordState, SecondaryError, SecondaryOutcome, SecondaryPlan,
    SecondaryReport, SecondaryRequest, SecondaryState, StepKind,
};

use crate::capture::{CaptureBatch, CaptureGap, CaptureRequest, SessionError};
use crate::change::{ChangeCommandError, ChangeState, SecondaryOverview};
use crate::commands::{ProfileExport, ProfileExportError, ProfileList, RecordingList};
use crate::snapshots::{
    ComparedSide, ComparisonReport, SnapshotCommandError, SnapshotEntry, SnapshotList,
};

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
    add_routes(&mut samples);
    add_snapshots(&mut samples);
    add_profiles(&mut samples);
    add_capture(&mut samples);
    add_relays(&mut samples);
    add_generator(&mut samples);
    add_recordings(&mut samples);
    add_scans(&mut samples);
    add_changes(&mut samples);
    add_secondary(&mut samples);
    add_diagnoses(&mut samples);
    add_updates(&mut samples);
    add_settings(&mut samples);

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

fn add_routes(samples: &mut Samples) {
    let route = |destination: [u8; 4], prefix, next_hop, interface: &str| RouteEntry {
        destination: destination.into(),
        prefix: Some(prefix),
        next_hop,
        interface: Some(interface.into()),
        scoped: false,
        cloned: false,
    };
    let router = NextHop::Gateway {
        address: Some(Ipv4Addr::new(10, 1, 0, 1)),
    };
    let direct = NextHop::Direct;
    let routes = [
        route([0, 0, 0, 0], 0, router, "en0"),
        RouteEntry {
            scoped: true,
            ..route([0, 0, 0, 0], 0, direct, "utun4")
        },
        route([2, 0, 0, 0], 24, direct, "en7"),
        route([100, 64, 0, 0], 10, direct, "utun4"),
        route(
            [192, 0, 2, 7],
            32,
            NextHop::Gateway { address: None },
            "en0",
        ),
        route([198, 51, 100, 0], 24, NextHop::Blocked, "lo0"),
        RouteEntry {
            prefix: None,
            interface: None,
            ..route([203, 0, 113, 0], 0, direct, "")
        },
        RouteEntry {
            scoped: true,
            cloned: true,
            ..route([203, 0, 113, 9], 32, router, "en0")
        },
    ];
    samples.add("routes", "c.RouteEntry[]", &routes);

    let answer = |target: [u8; 4], result| RouteAnswer {
        target: target.into(),
        result,
    };
    let routed = |index: usize, source: Option<[u8; 4]>| RouteResult::Routed {
        route: routes[index].clone(),
        source: source.map(Into::into),
    };
    let answers = [
        answer([192, 0, 2, 1], routed(0, Some([10, 1, 2, 3]))),
        answer([2, 0, 0, 5], routed(2, Some([2, 0, 0, 10]))),
        answer([2, 0, 0, 10], routed(2, Some([2, 0, 0, 10]))),
        answer([198, 51, 100, 1], routed(5, None)),
        answer([192, 0, 2, 1], RouteResult::NoRoute),
    ];
    samples.add("routeAnswers", "c.RouteAnswer[]", &answers);

    let neighbor = |host, state, mac: Option<&str>| Neighbor {
        address: Ipv4Addr::new(2, 0, 0, host),
        interface: Some("en7".into()),
        mac: mac.map(Into::into),
        state,
        group: host == 255,
    };
    let mac = Some("02:00:00:00:00:05");
    let neighbors = [
        neighbor(5, NeighborState::Learned, mac),
        neighbor(6, NeighborState::Expired, mac),
        neighbor(7, NeighborState::Permanent, mac),
        neighbor(8, NeighborState::Incomplete, None),
        Neighbor {
            interface: None,
            ..neighbor(9, NeighborState::Unknown, None)
        },
        neighbor(255, NeighborState::Learned, Some("ff:ff:ff:ff:ff:ff")),
    ];
    samples.add("neighbors", "c.Neighbor[]", &neighbors);

    let errors = [
        RouteError::InvalidAddress,
        RouteError::ReadFailed { os_error: Some(1) },
        RouteError::ReadFailed { os_error: None },
    ];
    samples.add("routeErrors", "c.RouteError[]", &errors);
}

fn source_facts(link_type: Option<LinkType>) -> SourceFacts {
    SourceFacts {
        link_type,
        snaplen: link_type.map(|_| 262_144),
        clock: match link_type {
            Some(_) => PacketClock::Kernel,
            None => PacketClock::App,
        },
    }
}

/// Before: en7 has DHCP and is the default. After: it is called en8, has a fixed address
/// and another DNS server, and the default route went to Wi-Fi.
fn add_snapshots(samples: &mut Samples) {
    let service = |id: &str, name: &str, method: Option<&str>| json!([{ "id": id, "name": name, "enabled": true, "method": method }]);
    let adapter = |identity: Value, interface: &str, label: Value, services: Value| {
        json!({
            "identity": identity,
            "interface": interface,
            "label": label,
            "present": true,
            "wired": false,
            "link": true,
            "speedBps": null,
            "ipv4": [],
            "gateways": [],
            "dns": [],
            "primary": false,
            "services": services,
        })
    };
    let with = |mut value: Value, change: Value| {
        for (key, change) in change.as_object().unwrap() {
            value[key] = change.clone();
        }
        value
    };
    let lan = |interface: &str, method: &str, change: Value| {
        let services = service("A", "USB LAN", Some(method));
        let identity = json!("ethernet/02:00:00:00:00:01");
        let wired = adapter(identity, interface, json!("USB LAN"), services);
        with(
            with(wired, json!({ "wired": true, "speedBps": 1_000_000_000 })),
            change,
        )
    };
    let wifi = |change: Value| {
        let services = service("B", "Wi-Fi", Some("DHCP"));
        let identity = json!("wifi/02:00:00:00:00:02");
        let wifi = adapter(identity, "en0", json!("Wi-Fi"), services);
        with(wifi, change)
    };
    let own = |address: &str, prefix: Option<u8>| json!([{ "address": address, "prefix": prefix }]);
    let nothing = || json!([]);
    let tunnel = |interface: &str| {
        let tunnel = adapter(Value::Null, interface, Value::Null, nothing());
        with(
            tunnel,
            json!({ "link": null, "ipv4": own("100.64.0.7", Some(32)) }),
        )
    };
    let route = |destination: &str, prefix: u8, hop: Value, interface: &str, scoped: bool| {
        json!({
            "destination": destination,
            "prefix": prefix,
            "hop": hop,
            "interface": interface,
            "scoped": scoped,
        })
    };
    let via = |address: &str| json!({ "kind": "GATEWAY", "address": address });
    let direct = || json!({ "kind": "DIRECT" });
    let before = json!({
        "adapters": [
            lan("en7", "DHCP", json!({
                "ipv4": own("10.1.2.3", Some(16)),
                "gateways": ["10.1.0.1"],
                "dns": ["10.1.0.53"],
                "primary": true,
            })),
            wifi(json!({ "ipv4": own("172.16.0.9", Some(24)), "gateways": ["172.16.0.1"] })),
            tunnel("utun4"),
            tunnel("utun5"),
        ],
        "dns": ["10.1.0.53"],
        "routes": [
            route("0.0.0.0", 0, via("10.1.0.1"), "en7", false),
            route("10.1.0.0", 16, direct(), "en7", false),
            route("127.0.0.0", 8, direct(), "lo0", false),
            route("192.0.2.0", 24, json!({ "kind": "GATEWAY", "address": null }), "en0", true),
        ],
    });
    let after = json!({
        "adapters": [
            lan("en8", "STATIC", json!({
                "ipv4": own("2.0.0.10", Some(24)),
                "dns": ["10.1.0.53"],
            })),
            wifi(json!({
                "ipv4": own("172.16.0.9", None),
                "gateways": ["172.16.0.1"],
                "dns": null,
                "primary": true,
            })),
            tunnel("utun4"),
        ],
        "dns": ["172.16.0.1"],
        "routes": [
            route("0.0.0.0", 0, via("172.16.0.1"), "en0", false),
            route("2.0.0.0", 24, direct(), "en8", false),
            route("127.0.0.0", 8, direct(), "lo0", false),
            route("192.0.2.0", 24, json!({ "kind": "GATEWAY", "address": null }), "en0", true),
        ],
    });
    let read = |value: Value| serde_json::from_value::<Configuration>(value).unwrap();
    let (before, after) = (read(before), read(after));
    let entry = |id, name: &str| SnapshotEntry {
        id,
        name: name.into(),
        taken_unix_millis: 1_797_348_170_342 + id * 3_600_000,
    };
    let list = SnapshotList {
        snapshots: vec![entry(1, "Before rigging"), entry(2, "After rigging")],
        limit: MAX_SNAPSHOTS,
        damaged_file: Some("/snapshots.damaged-1.json".into()),
    };
    samples.add("snapshotList", "c.SnapshotList", &list);
    let side = |snapshot: Option<&SnapshotEntry>| ComparedSide {
        snapshot: snapshot.cloned(),
        taken_unix_millis: snapshot.map_or(1_797_360_000_000, |one| one.taken_unix_millis),
    };
    let report = |id, after_is: Option<&SnapshotEntry>, comparison| ComparisonReport {
        id,
        before: side(Some(&list.snapshots[0])),
        after: side(after_is),
        comparison,
    };
    let blind = Configuration {
        dns: None,
        routes: None,
        ..before.clone()
    };
    let reports = [
        report(1, None, compare(&before, &after)),
        report(2, Some(&list.snapshots[1]), compare(&before, &before)),
        report(3, None, compare(&before, &blind)),
    ];
    samples.add("comparisonReports", "c.ComparisonReport[]", &reports);

    let errors = [
        SnapshotCommandError::AdaptersUnavailable {
            reason: InventoryError::NetworkStateUnavailable,
        },
        SnapshotCommandError::ComparisonNotFound,
        SnapshotCommandError::Store(SnapshotError::InvalidSnapshotName),
        SnapshotCommandError::Store(SnapshotError::SnapshotNotFound { id: 9 }),
        SnapshotCommandError::Store(SnapshotError::TooManySnapshots {
            limit: MAX_SNAPSHOTS,
        }),
        SnapshotCommandError::Store(SnapshotError::Storage(StorageError::StorageFull)),
        SnapshotCommandError::File(RecordingError::InvalidName),
    ];
    samples.add("snapshotErrors", "c.SnapshotError[]", &errors);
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
    let relay = json!({
        "name": "Relay",
        "ports": [20000],
        "relay": {
            "listen": "192.168.1.77",
            "sender": "192.168.1.3",
            "source": "2.0.0.53",
            "destination": "2.0.0.5",
            "destinationPort": 20000,
        },
    });
    let profiles = [full.clone(), json!({ "name": "Empty" }), relay];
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
    let relay_field = |field| invalid(ProfileError::InvalidRelay { field });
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
        relay_field(RelayField::Listen),
        relay_field(RelayField::Sender),
        relay_field(RelayField::Source),
        relay_field(RelayField::Destination),
        relay_field(RelayField::DestinationPort),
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

    let candidate = |input: &Value, name_saved, name_repeated| ImportCandidate {
        profile: serde_json::from_value::<ProfileInput>(input.clone())
            .unwrap()
            .validate()
            .unwrap(),
        name_saved,
        name_repeated,
    };
    let candidates = [
        candidate(&profiles[0], true, false),
        candidate(&profiles[1], false, true),
        candidate(&profiles[2], false, false),
    ];
    samples.add("importCandidates", "c.ImportCandidate[]", &candidates);
    let export = ProfileExport {
        folder: "/recordings".into(),
        file: "profiles.json".into(),
    };
    samples.add("profileExport", "c.ProfileExport", &export);
    let file_errors = [
        ProfileExportError::Profiles(StoreError::ProfileNotFound { id: 9 }),
        ProfileExportError::File(RecordingError::InvalidName),
    ];
    let ts_type = "(c.StoreError | c.RecordingError)[]";
    samples.add("profileExportErrors", ts_type, &file_errors);
    // TypeScript compares the two numbers.
    let ts_type = "typeof c.MAX_IMPORT_BYTES";
    samples.add("maxImportBytes", ts_type, &MAX_IMPORT_BYTES);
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
        SessionError::Recording(RecordingError::AlreadyRecording),
    ];
    samples.add("sessionErrors", "c.SessionError[]", &session_errors);

    let stats = |state, known: bool| SessionStats {
        session_id: 7,
        state,
        received_packets: 3,
        received_bytes: 60,
        last_received_unix_micros: known.then_some(1_797_348_170_342_920),
        queue_drops: 0,
        kernel_drops: known.then_some(1),
        skipped_frames: known.then(SkippedFrames::default),
    };
    let failed = SessionState::Failed {
        error: CaptureError::InterfaceNotFound { name: "en7".into() },
    };
    let all_stats = [
        stats(SessionState::Running, false),
        stats(SessionState::Paused, false),
        stats(SessionState::Stopped, true),
        stats(failed, true),
    ];
    samples.add("sessionStats", "c.SessionStats[]", &all_stats);

    let batch = CaptureBatch {
        batch: 1,
        last: false,
        elapsed_ms: 100.5,
        source: source_facts(None),
        packets: packets(),
        omitted_packets: 0,
        gaps: vec![
            CaptureGap {
                from_ms: 20.5,
                to_ms: Some(30.5),
            },
            CaptureGap {
                from_ms: 90.5,
                to_ms: None,
            },
        ],
        recording: Some(recording(RecordingState::Recording)),
        relay: Some(relay_status(RelayState::Running)),
        stats: stats(SessionState::Running, false),
        metrics: metrics(),
    };
    samples.add("captureBatch", "c.CaptureBatch", &batch);
    let links = [LinkType::Ethernet, LinkType::Loopback, LinkType::RawIp];
    let sources: Vec<_> = [None]
        .into_iter()
        .chain(links.map(Some))
        .map(source_facts)
        .collect();
    samples.add("sourceFacts", "c.SourceFacts[]", &sources);
    let receptions = [
        reception(Signal::Waiting, None),
        reception(Signal::UdpStopped, Some(1500.0)),
        reception(Signal::NoValidD1, Some(84.0)),
        reception(Signal::ValidD1, Some(84.0)),
    ];
    samples.add("receptions", "c.Reception[]", &receptions);
}

/// The example of `OLKIV_TRACE_Task_16_Addendum.md`.
fn relay_path() -> RelayPath {
    RelayPath {
        listen: "192.168.1.77:20000".parse().unwrap(),
        receive_interface: "en7".into(),
        sender: Ipv4Addr::new(192, 168, 1, 3),
        interface: "en8".into(),
        source: Ipv4Addr::new(2, 0, 0, 53),
        destination: "2.0.0.5:20000".parse().unwrap(),
    }
}

fn relay_status(state: RelayState) -> RelayStatus {
    RelayStatus {
        state,
        path: relay_path(),
        source_port: 50_123,
        sent: 120,
        sent_bytes: 3480,
        send_errors: 0,
        last_send_error: None,
        filtered: 4,
        queue_drops: 0,
    }
}

fn add_relays(samples: &mut Samples) {
    let requests = json!([{
        "sender": "192.168.1.3",
        "source": "2.0.0.53",
        "destination": "2.0.0.5",
        "destinationPort": 20000,
    }]);
    samples.add_input::<RelayRequest>("relayRequests", "c.RelayRequest[]", requests);
    let plan = RelayPlan {
        token: "00c0ffee00c0ffee".into(),
        expires_in_seconds: 60,
        path: relay_path(),
    };
    samples.add("relayPlan", "c.RelayPlan", &plan);

    let address = Ipv4Addr::new(2, 0, 0, 53);
    let interface = || "en8".to_owned();
    let errors = [
        RelayError::NoCapture,
        RelayError::PassiveCapture,
        RelayError::ListenAddressRequired,
        RelayError::InvalidAddress {
            field: Field::Sender,
        },
        RelayError::InvalidPort,
        RelayError::NotUnicast {
            field: Field::Destination,
        },
        RelayError::OwnAddress {
            field: Field::Destination,
            interface: interface(),
        },
        RelayError::DestinationIsSender,
        RelayError::AddressNotLocal { address },
        RelayError::AmbiguousAddress { address },
        RelayError::AdapterUnsuitable {
            interface: "utun4".into(),
            kind: AdapterKind::Vpn,
        },
        RelayError::LinkDown {
            interface: interface(),
        },
        RelayError::SubnetUnknown {
            interface: interface(),
        },
        RelayError::OutsideSubnet,
        RelayError::NotDirect,
        RelayError::AdaptersUnavailable {
            reason: InventoryError::InterfaceListUnavailable,
        },
        RelayError::RouteUnavailable { os_error: Some(13) },
        RelayError::PlanRequired,
        RelayError::PlanExpired,
        RelayError::PathChanged,
        RelayError::AlreadyRunning,
        RelayError::GeneratorRunning,
        RelayError::AdapterBusy,
        RelayError::SocketFailed { os_error: None },
        RelayError::WorkerFailed,
        RelayError::InvalidAddress {
            field: Field::Source,
        },
    ];
    samples.add("relayErrors", "c.RelayError[]", &errors);
    let stopped = |reason| relay_status(RelayState::Stopped { reason });
    let states = [
        relay_status(RelayState::Running),
        stopped(StopReason::Requested),
        stopped(StopReason::CaptureEnded),
        stopped(StopReason::AdapterChange),
        stopped(StopReason::PathLost {
            error: RelayError::AddressNotLocal { address },
        }),
        RelayStatus {
            send_errors: 2,
            last_send_error: Some(65),
            queue_drops: 1,
            ..stopped(StopReason::WorkerFailed)
        },
    ];
    samples.add("relayStates", "c.RelayStatus[]", &states);
    let owner = |name: Option<&str>| PortOwner {
        pid: 4711,
        name: name.map(Into::into),
    };
    let owners = [owner(Some("Receiver")), owner(None)];
    samples.add("portOwners", "c.PortOwner[]", &owners);
}

fn add_generator(samples: &mut Samples) {
    let request = |pattern: Value| {
        json!({
            "source": "2.0.0.53",
            "destination": "2.0.0.5",
            "destinationPort": 20000,
            "signal": {
                "cameraId": 7,
                "panDeg": 90,
                "tiltDeg": -45.5,
                "rollDeg": 2.25,
                "xMm": 1234.5,
                "yMm": -567.75,
                "zMm": 1500.125,
                "zoomRaw": 1000,
                "focusRaw": 2000,
                "pattern": pattern,
                "rate": 59.94,
                "seconds": 60,
            },
        })
    };
    let axis = json!({ "kind": "AXIS", "axis": "PAN", "travel": -20.5, "periodSeconds": 4 });
    let requests = json!([
        request(axis),
        request(json!({ "kind": "FIXED" })),
        request(json!({ "kind": "ZOOM_FOCUS", "travel": 4000, "periodSeconds": 2.5 })),
    ]);
    samples.add_input::<GeneratorRequest>(
        "generatorRequests",
        "c.GeneratorRequest[]",
        requests.clone(),
    );
    let signals: Vec<TestSignal> = serde_json::from_value::<Vec<GeneratorRequest>>(requests)
        .unwrap()
        .iter()
        .map(|request| TestSignal::try_from(&request.signal).unwrap())
        .collect();
    let path = GeneratorPath {
        interface: "en8".into(),
        source: Ipv4Addr::new(2, 0, 0, 53),
        destination: "2.0.0.5:20000".parse().unwrap(),
    };
    let plans: Vec<_> = signals
        .iter()
        .map(|signal| GeneratorPlan {
            token: "00c0ffee00c0ffee".into(),
            expires_in_seconds: 60,
            path: path.clone(),
            signal: signal.clone(),
        })
        .collect();
    samples.add("generatorPlans", "c.GeneratorPlan[]", &plans);

    let field = |field| GeneratorError::Signal(SignalError::ValueOutOfRange { field });
    let errors = [
        GeneratorError::RelayRunning,
        field(D1Field::CameraId),
        field(D1Field::Pan),
        field(D1Field::Tilt),
        field(D1Field::Roll),
        field(D1Field::X),
        field(D1Field::Y),
        field(D1Field::Z),
        field(D1Field::Zoom),
        field(D1Field::Focus),
        SignalError::InvalidRate.into(),
        SignalError::InvalidDuration.into(),
        SignalError::InvalidPeriod.into(),
        RelayError::OutsideSubnet.into(),
    ];
    samples.add("generatorErrors", "c.GeneratorError[]", &errors);

    let status = |state, ended: bool| GeneratorStatus {
        state,
        path: path.clone(),
        signal: signals[0].clone(),
        source_port: 50_123,
        started_unix_micros: 1_797_000_000_000_000,
        ended_unix_micros: ended.then_some(1_797_000_012_000_000),
        sent: 718,
        send_errors: 0,
        skipped: 2,
    };
    let stopped = |reason| status(GeneratorState::Stopped { reason }, true);
    let address = Ipv4Addr::new(2, 0, 0, 53);
    let states = [
        status(GeneratorState::Running, false),
        stopped(GeneratorStopReason::Requested),
        stopped(GeneratorStopReason::Completed),
        stopped(GeneratorStopReason::PageClosed),
        stopped(GeneratorStopReason::AdapterChange),
        stopped(GeneratorStopReason::PathLost {
            error: RelayError::AddressNotLocal { address },
        }),
        GeneratorStatus {
            send_errors: 1,
            ..stopped(GeneratorStopReason::SendFailed { os_error: Some(65) })
        },
        stopped(GeneratorStopReason::Interrupted),
        stopped(GeneratorStopReason::WorkerFailed),
    ];
    samples.add("generatorStates", "c.GeneratorStatus[]", &states);
}

fn recording(state: RecordingState) -> RecordingStatus {
    RecordingStatus {
        file: "stage.jsonl".into(),
        kind: FileKind::Payloads,
        state,
        records: 3,
        bytes: 700,
        max_bytes: 1_000_000_000,
        missed: 1,
    }
}

fn add_recordings(samples: &mut Samples) {
    let full = StorageError::StorageFull;
    let statuses = [
        recording(RecordingState::Recording),
        recording(RecordingState::Stopped),
        recording(RecordingState::SizeLimitReached),
        recording(RecordingState::Failed { error: full }),
    ];
    samples.add("recordingStatuses", "c.RecordingStatus[]", &statuses);

    let errors = [
        RecordingError::InvalidName,
        RecordingError::NameTaken {
            file: "stage.jsonl".into(),
        },
        RecordingError::InvalidSizeLimit,
        RecordingError::AlreadyRecording,
        RecordingError::NotRecording,
        RecordingError::RecordingNotFound,
        RecordingError::StillRecording,
        RecordingError::RecordingInvalid,
        RecordingError::NotADiagnosis,
        RecordingError::UnsupportedDiagnosis { found: 3 },
        RecordingError::DiagnosisDamaged,
        RecordingError::InvalidEvents,
        RecordingError::FileTooLarge {
            max_bytes: 4_194_304,
        },
        RecordingError::Storage(full),
        RecordingError::Storage(StorageError::StorageFailed { os_error: Some(1) }),
    ];
    samples.add("recordingErrors", "c.RecordingError[]", &errors);

    let entry = |kind: FileKind, active| FolderEntry {
        file: format!("stage.{}", kind.extension()),
        kind,
        bytes: 700,
        modified_unix_millis: 1_797_348_170_342,
        active,
        diagnosis: false,
    };
    let list = RecordingList {
        folder: "/recordings".into(),
        files: vec![
            entry(FileKind::Pcap, true),
            entry(FileKind::Payloads, false),
            entry(FileKind::Csv, false),
            entry(FileKind::Json, false),
            FolderEntry {
                file: "diagnosis-20261226-101500.json".into(),
                diagnosis: true,
                ..entry(FileKind::Json, false)
            },
        ],
    };
    samples.add("recordingList", "c.RecordingList", &list);

    samples.add_input::<ExportFormat>("exportFormats", "c.ExportFormat[]", json!(["CSV", "JSON"]));
    let exported = |skipped_frames| Exported {
        file: "stage.csv".into(),
        summary: ExportSummary {
            packets: 3,
            skipped_frames,
            incomplete: false,
        },
    };
    let exports = [exported(None), exported(Some(SkippedFrames::default()))];
    samples.add("exports", "c.Exported[]", &exports);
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
    let port = |reason| ScanError::InvalidPorts { reason };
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
        port(PortError::NoPorts),
        port(PortError::TooManyPorts { limit: 8 }),
        port(PortError::InvalidPort { port: 0 }),
        port(PortError::DuplicatePort { port: 80 }),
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
    add_ping(samples);
    add_tcp(samples);
}

fn add_ping(samples: &mut Samples) {
    let requests = json!([{ "interface": "en7", "address": "2.0.0.5" }]);
    samples.add_input::<PingRequest>("pingRequests", "c.PingRequest[]", requests);
    let address = Ipv4Addr::new(2, 0, 0, 5);
    let offer = PingOffer {
        token: "00c0ffee00c0ffee".into(),
        interface: "en7".into(),
        address,
        expires_in_seconds: 60,
    };
    samples.add("pingOffer", "c.PingOffer", &offer);

    let ms = Duration::from_millis;
    let replied = |rtt| PingOutcome::Replied { rtt: ms(rtt) };
    let outcomes = [
        replied(2),
        replied(4),
        PingOutcome::NoReply,
        PingOutcome::SendFailed { os_error: Some(64) },
        replied(9),
        PingOutcome::Interrupted,
    ];
    let settled = |(outcome, at): (PingOutcome, u64)| PingSample {
        at: ms(at * 1000),
        unix_micros: 1_797_348_170_342_920 + at * 1_000_000,
        outcome,
    };
    let report = |state, sent, replied, rtt, samples| {
        let mut report = PingReport::new(1, "en7".into(), address);
        (report.state, report.sent, report.replied) = (state, sent, replied);
        (report.rtt, report.samples) = (rtt, samples);
        report
    };
    let rtt = RttSummary {
        min: ms(2),
        avg: ms(5),
        max: ms(9),
    };
    let error = ScanError::NotDirect { address };
    let failed = ScanState::Failed { error };
    let all = outcomes.into_iter().zip(0..).map(settled).collect();
    let reports = [
        report(ScanState::Running, 1, 0, None, vec![]),
        report(ScanState::Cancelled, 5, 3, Some(rtt), all),
        report(failed, 0, 0, None, vec![]),
    ];
    samples.add("pingReports", "c.PingReport[]", &reports);
}

fn add_tcp(samples: &mut Samples) {
    let requests = json!([{ "interface": "en7", "address": "2.0.0.5", "ports": [80, 22] }]);
    samples.add_input::<TcpRequest>("tcpRequests", "c.TcpRequest[]", requests);
    let address = Ipv4Addr::new(2, 0, 0, 5);
    let ports = vec![80, 22, 8080, 3000, 5000, 6000];
    let offer = TcpOffer {
        token: "00c0ffee00c0ffee".into(),
        interface: "en7".into(),
        address,
        ports: ports.clone(),
        expires_in_seconds: 60,
    };
    samples.add("tcpOffer", "c.TcpOffer", &offer);

    let statuses = [
        PortStatus::Open,
        PortStatus::Refused,
        PortStatus::TimedOut,
        PortStatus::Unreachable { os_error: Some(65) },
        PortStatus::Failed { os_error: None },
        PortStatus::NotChecked,
    ];
    let results = ports
        .iter()
        .zip(statuses)
        .map(|(&port, status)| PortResult {
            port,
            status,
            unix_micros: 1_797_348_170_342_920,
        });
    let report = |state, results| TcpReport {
        scan_id: 1,
        interface: "en7".into(),
        address,
        state,
        ports: ports.clone(),
        results,
    };
    let reports = [
        report(ScanState::Running, vec![]),
        report(ScanState::Cancelled, results.collect()),
    ];
    samples.add("tcpReports", "c.TcpReport[]", &reports);
}

fn add_changes(samples: &mut Samples) {
    let requests = json!([
        { "interface": "en7", "settings": { "method": "DHCP" } },
        {
            "interface": "en7",
            "settings": { "method": "STATIC", "address": "10.20.0.5/16", "router": null },
        },
    ]);
    samples.add_input::<ChangeRequest>("changeRequests", "c.ChangeRequest[]", requests);

    let fixed = |address, router| Ipv4Settings::Static {
        address: Ipv4Cidr::parse(address).unwrap(),
        router,
    };
    let original = fixed("2.0.0.10/24", Some(Ipv4Addr::new(2, 0, 0, 1)));
    let desired = fixed("10.20.0.5/16", None);
    let client_id = Some("rack 4".into());
    let dhcp = Ipv4Settings::Dhcp { client_id };
    let observed = |settings: Option<Ipv4Settings>| ObservedIpv4 {
        addresses: vec![Ipv4Assignment {
            address: Ipv4Addr::new(2, 0, 0, 10),
            prefix: Some(24),
        }],
        gateway: settings.as_ref().map(|_| Ipv4Addr::new(2, 0, 0, 1)),
        default_route: false,
        dhcp_lease: settings.as_ref().map(|_| false),
        settings,
    };
    let adapter = AdapterIdentity {
        interface: "en7".into(),
        fingerprint: "ethernet/02:00:00:00:00:01".into(),
        service_id: "8D6C".into(),
    };
    let plan = |kind, before, desired: &Ipv4Settings, default_route, warnings| ChangePlan {
        token: "00c0ffee00c0ffee".into(),
        expires_in_seconds: 60,
        change: PlannedChange {
            kind,
            adapter: adapter.clone(),
            service_name: Some("USB LAN".into()),
            before,
            desired: desired.clone(),
            default_route,
            warnings,
        },
    };
    let removed = Some(DefaultRouteEffect::MayBeRemoved);
    let added = Some(DefaultRouteEffect::MayBeAdded);
    let changed = Some(DefaultRouteEffect::MayChange);
    let overlap = Warning::SavedSubnetOverlap {
        service: "Dock LAN".into(),
    };
    let interface = "en0".into();
    let (change, recovery) = (ChangeKind::Change, ChangeKind::Recovery);
    let all_warnings = vec![
        Warning::DnsMayChange,
        Warning::PublicAddress,
        overlap,
        Warning::SubnetOverlap { interface },
        Warning::RemoteSessionUnknown,
    ];
    let before = || observed(Some(original.clone()));
    let plans = [
        plan(change, before(), &desired, removed, all_warnings),
        plan(change, before(), &dhcp, changed, vec![]),
        plan(recovery, observed(None), &original, added, vec![]),
        plan(recovery, observed(None), &desired, None, vec![]),
    ];
    samples.add("changePlans", "c.ChangePlan[]", &plans);

    let interface = || "en0".to_owned();
    let refused = |reason| ChangeError::Refused { reason };
    let os_error = Some(1001);
    let errors = [
        ChangeError::InvalidAddress {
            reason: CidrError::UnusableHost,
        },
        ChangeError::InvalidRouter,
        ChangeError::StateUnavailable {
            reason: InventoryError::NetworkStateUnavailable,
        },
        ChangeError::AdapterNotFound,
        ChangeError::NotEthernet {
            kind: AdapterKind::Wifi,
        },
        ChangeError::NoIdentity,
        ChangeError::LinkNotUp {
            link: LinkState::Down,
        },
        ChangeError::AmbiguousService { enabled: 2 },
        ChangeError::SeveralAddresses,
        ChangeError::UnsupportedSettings,
        ChangeError::SettingsNotInUse,
        ChangeError::RemoteSession,
        ChangeError::SubnetOverlap {
            interface: interface(),
        },
        ChangeError::NoChange,
        ChangeError::PlanRequired,
        ChangeError::PlanExpired,
        ChangeError::DefaultRouteApprovalRequired,
        ChangeError::AdapterChanged,
        ChangeError::StalePlan,
        refused(Refusal::PermissionDenied),
        refused(Refusal::SettingsBusy),
        refused(Refusal::AdapterChanged),
        ChangeError::SnapshotFailed {
            reason: StorageError::StorageFull,
        },
        ChangeError::RecoveryPending,
        ChangeError::NothingToRecover,
    ];
    let mut errors: Vec<_> = errors.into_iter().map(ChangeCommandError::Change).collect();
    for reason in [
        StorageError::StoreInUse,
        StorageError::UnsupportedVersion { found: 2 },
        StorageError::StorageFailed { os_error },
    ] {
        errors.push(ChangeCommandError::RecordUnavailable { reason });
    }
    samples.add("changeErrors", "c.ChangeCommandError[]", &errors);

    let write_failed = Failure::WriteFailed { os_error };
    let failures = [
        Failure::Refused {
            reason: Refusal::SettingsBusy,
        },
        write_failed,
        Failure::AdapterLost,
        Failure::StateUnavailable {
            reason: InventoryError::NetworkStateUnavailable,
        },
        Failure::NotSaved,
        Failure::NotInUse,
        Failure::OriginalAffected,
        Failure::ChangedElsewhere,
    ];
    samples.add("changeFailures", "c.ChangeFailure[]", &failures);
    let failed = |rollback| ChangeOutcome::Failed {
        cause: Failure::NotInUse,
        rollback,
    };
    let (lost, saved) = (Failure::AdapterLost, Failure::NotSaved);
    let outcomes = [
        ChangeOutcome::StaticInUse,
        ChangeOutcome::DhcpWithLease,
        ChangeOutcome::DhcpWithoutLease,
        ChangeOutcome::NotApplied {
            cause: write_failed,
        },
        failed(Restoration::Verified),
        failed(Restoration::Failed { cause: saved }),
        failed(Restoration::Unknown { cause: lost }),
        ChangeOutcome::Recovery {
            result: Restoration::Verified,
        },
        ChangeOutcome::Recovery {
            result: Restoration::Failed { cause: saved },
        },
        ChangeOutcome::Recovery {
            result: Restoration::Unknown { cause: lost },
        },
    ];
    let reports = outcomes.map(|outcome| ChangeReport {
        transaction_id: "00c0ffee00c0ffee".into(),
        outcome,
        observed: Some(before()),
        record_error: matches!(outcome, ChangeOutcome::DhcpWithoutLease)
            .then_some(StorageError::StorageFull),
    });
    samples.add("changeReports", "c.ChangeReport[]", &reports);

    let record = |state| ChangeRecord {
        transaction_id: "00c0ffee00c0ffee".into(),
        unix_millis: 1_797_348_170_342,
        state,
        adapter: adapter.clone(),
        service_name: Some("USB LAN".into()),
        original: original.clone(),
        before: before(),
        desired: desired.clone(),
    };
    let currents = [
        CurrentState::Original,
        CurrentState::Desired,
        CurrentState::Other,
        CurrentState::AdapterMissing,
        CurrentState::Unknown,
    ];
    let mut states: Vec<_> = currents
        .into_iter()
        .map(|current| ChangeState {
            recovery: Some(RecoveryOffer {
                record: record(RecordState::Pending),
                current,
            }),
            last_change: Some(record(RecordState::Pending)),
            damaged_record: None,
        })
        .collect();
    for state in [
        RecordState::Applied,
        RecordState::NotApplied,
        RecordState::Restored,
        RecordState::Dismissed,
    ] {
        states.push(ChangeState {
            recovery: None,
            last_change: Some(record(state)),
            damaged_record: Some("/adapter-change.damaged-1.json".into()),
        });
    }
    samples.add("changeStates", "c.ChangeState[]", &states);
}

/// One coherent case, the example of `OLKIV_TRACE_Task_16_Addendum.md`.
fn add_secondary(samples: &mut Samples) {
    let requests = json!([
        { "interface": "en7", "address": "2.0.0.53/24", "target": "2.0.0.5" },
        { "interface": "en7", "address": "2.0.0.53/24", "target": null },
    ]);
    samples.add_input::<SecondaryRequest>("secondaryRequests", "c.SecondaryRequest[]", requests);

    let adapter = AdapterIdentity {
        interface: "en7".into(),
        fingerprint: "ethernet/02:00:00:00:00:01".into(),
        service_id: "8D6C".into(),
    };
    let address = Ipv4Cidr::parse("2.0.0.53/24").unwrap();
    let service = NewService {
        name: "OLKIV TRACE 2.0.0.53".into(),
        address,
    };
    let assigned = |address: [u8; 4]| Ipv4Assignment {
        address: address.into(),
        prefix: Some(24),
    };
    let observed = |added: bool| {
        let mut addresses = vec![assigned([192, 168, 1, 77])];
        addresses.extend(added.then(|| assigned([2, 0, 0, 53])));
        ObservedIpv4 {
            settings: Some(Ipv4Settings::Dhcp { client_id: None }),
            addresses,
            gateway: Some(Ipv4Addr::new(192, 168, 1, 1)),
            default_route: false,
            dhcp_lease: Some(true),
        }
    };
    let plan = |kind, known: bool, warnings| SecondaryPlan {
        token: "00c0ffee00c0ffee".into(),
        expires_in_seconds: 60,
        step: PlannedStep {
            kind,
            adapter: adapter.clone(),
            service_name: Some("USB LAN".into()),
            before: observed(kind == StepKind::Remove),
            service: service.clone(),
            route: Ipv4Cidr::parse("2.0.0.0/24").unwrap(),
            default_interface: known.then(|| "en0".into()),
            name_servers: known.then(|| vec!["172.16.0.1".into()]),
            warnings,
        },
    };
    let service_name = "Dock LAN".into();
    let warnings = vec![
        Warning::PublicAddress,
        Warning::SavedSubnetOverlap {
            service: service_name,
        },
        Warning::RemoteSessionUnknown,
    ];
    let plans = [
        plan(StepKind::Add, true, warnings),
        plan(StepKind::Remove, true, vec![Warning::RemoteSessionUnknown]),
        plan(StepKind::Add, false, vec![]),
    ];
    samples.add("secondaryPlans", "c.SecondaryPlan[]", &plans);

    let os_error = Some(1001);
    let errors = [
        SecondaryError::WriteLocked,
        SecondaryError::AddressInUse {
            interface: "en0".into(),
        },
        SecondaryError::InvalidTarget,
        SecondaryError::TargetOutside,
        SecondaryError::AlreadyAdded,
        SecondaryError::NothingAdded,
        SecondaryError::NotOwned {
            ownership: Ownership::Changed,
        },
        SecondaryError::StillOwned,
        SecondaryError::RelayRunning,
        SecondaryError::NotCreated { os_error },
        ChangeError::StalePlan.into(),
    ];
    let errors = errors.map(ChangeCommandError::Secondary);
    samples.add("secondaryErrors", "c.SecondaryCommandError[]", &errors);

    let cause = Failure::OriginalAffected;
    let results = [
        Restoration::Verified,
        Restoration::Failed {
            cause: Failure::WriteFailed { os_error },
        },
        Restoration::Unknown {
            cause: Failure::AdapterLost,
        },
    ];
    let mut outcomes = vec![
        SecondaryOutcome::Added,
        SecondaryOutcome::NotAdded {
            cause: Failure::WriteFailed { os_error },
        },
    ];
    outcomes.extend(results.map(|removal| SecondaryOutcome::AddFailed { cause, removal }));
    outcomes.extend(results.map(|result| SecondaryOutcome::Removal { result }));
    let reports: Vec<_> = outcomes
        .into_iter()
        .map(|outcome| SecondaryReport {
            transaction_id: "00c0ffee00c0ffee".into(),
            outcome,
            observed: Some(observed(outcome == SecondaryOutcome::Added)),
            record_error: matches!(outcome, SecondaryOutcome::NotAdded { .. })
                .then_some(StorageError::StorageFull),
        })
        .collect();
    samples.add("secondaryReports", "c.SecondaryReport[]", &reports);

    let overview = |record, ownership, damaged: bool, write_verified| SecondaryOverview {
        state: SecondaryState {
            record,
            ownership,
            damaged_record: damaged.then(|| "/secondary-address.damaged-1.json".into()),
        },
        write_verified,
    };
    let record = |state| OwnershipRecord {
        transaction_id: "00c0ffee00c0ffee".into(),
        unix_millis: 1_797_348_170_342,
        state,
        owned: OwnedService {
            adapter: adapter.clone(),
            service_id: "9E7D".into(),
            service: service.clone(),
        },
        service_name: Some("USB LAN".into()),
        before: observed(false),
    };
    let mut states = vec![
        overview(None, None, false, false),
        overview(None, None, true, true),
    ];
    for ownership in [
        Ownership::InUse,
        Ownership::NotInUse,
        Ownership::NotFound,
        Ownership::Changed,
        Ownership::AdapterMissing,
        Ownership::AdapterChanged,
        Ownership::Unknown,
    ] {
        let state = match ownership {
            Ownership::Unknown => SecondaryRecordState::Pending,
            _ => SecondaryRecordState::Added,
        };
        states.push(overview(Some(record(state)), Some(ownership), false, true));
    }
    samples.add("secondaryStates", "c.SecondaryOverview[]", &states);
}

/// Situations as the UI reports them, each with the answer of the real rules. The UI tests
/// compare both sides, see `e2e/diagnostics.spec.ts`.
fn add_diagnoses(samples: &mut Samples) {
    let adapter = |link: &str| {
        json!({
            "state": "PRESENT",
            "name": "en7",
            "link": link,
            "speedBps": 1_000_000_000,
            "ipv4": [{ "address": "2.0.0.10", "prefix": 24 }],
        })
    };
    let probe = |outcome| json!({ "outcome": outcome, "unixMicros": 1_797_348_170_342_920_u64, "ageMs": 0 });
    let receiving = json!({
        "provider": "DIRECT_UDP",
        "state": "RUNNING",
        "listenedMs": 10_000,
        "receivedPackets": 1,
        "lastPacket": { "kind": "D1", "ageMs": 0 },
        "validPackets": 1,
        "checksumErrors": 0,
        "lastValidAgeMs": 8,
        "streamDestinations": ["2.0.0.10"],
        "relay": null,
    });
    let mut relayed = receiving.clone();
    relayed["relay"] = json!({ "destination": "192.0.2.40:20000", "running": true, "sent": 1 });
    let silent = |provider: &str, state: &str, listened_ms: u32| {
        json!({
            "provider": provider,
            "state": state,
            "listenedMs": listened_ms,
            "receivedPackets": 0,
            "lastPacket": null,
            "validPackets": 0,
            "checksumErrors": 0,
            "lastValidAgeMs": null,
            "streamDestinations": [],
            "relay": null,
        })
    };
    let mut malformed = silent("DIRECT_UDP", "RUNNING", 10_000);
    malformed["receivedPackets"] = json!(2);
    malformed["lastPacket"] = json!({ "kind": "INVALID_D1", "ageMs": 0 });
    malformed["checksumErrors"] = json!(1);
    let replied = probe(json!({ "code": "REPLIED", "rttMs": 0.41 }));
    let silent_device = probe(json!({ "code": "NO_REPLY" }));
    let none = Value::Null;
    let answer = |reacts| json!({ "reacts": reacts, "unixMillis": 1_797_348_170_342_u64 });

    let up = adapter("UP");
    let target = json!("2.0.0.20");
    let cases = [
        ("nothing", [&none, &none, &none, &none, &none, &none]),
        (
            "receiving",
            [&up, &target, &replied, &receiving, &none, &none],
        ),
        (
            "atReceiver",
            [
                &up,
                &target,
                &replied,
                &receiving,
                &json!("RECEIVER_HOST"),
                &none,
            ],
        ),
        (
            "relayed",
            [
                &up,
                &target,
                &replied,
                &relayed,
                &json!("RECEIVER_HOST"),
                &none,
            ],
        ),
        (
            "applicationSilent",
            [
                &up,
                &target,
                &replied,
                &receiving,
                &json!("RECEIVER_HOST"),
                &answer(false),
            ],
        ),
        (
            "applicationReacts",
            [
                &up,
                &target,
                &replied,
                &receiving,
                &json!("RECEIVER_HOST"),
                &answer(true),
            ],
        ),
        (
            "silentSwitchPort",
            [
                &up,
                &target,
                &silent_device,
                &silent("PCAP", "RUNNING", 12_000),
                &json!("SWITCH_PORT"),
                &none,
            ],
        ),
        ("malformed", [&up, &none, &none, &malformed, &none, &none]),
        (
            "unplugged",
            [
                &json!({ "state": "ABSENT", "name": "en7" }),
                &target,
                &replied,
                &silent("DIRECT_UDP", "RUNNING", 10_000),
                &none,
                &none,
            ],
        ),
        (
            "noPermission",
            [
                &up,
                &none,
                &none,
                &silent("PCAP", "PERMISSION_DENIED", 0),
                &none,
                &none,
            ],
        ),
    ];
    let cases: serde_json::Map<_, _> = cases
        .into_iter()
        .map(
            |(name, [adapter, target, probe, capture, point, application])| {
                let observations = json!({
                    "adapter": adapter,
                    "target": target,
                    "probe": probe,
                    "capture": capture,
                    "capturePoint": point,
                    "application": application,
                });
                let seen: Observations = serde_json::from_value(observations.clone()).unwrap();
                let case = json!({ "observations": observations, "diagnosis": diagnose(&seen) });
                (name.to_owned(), case)
            },
        )
        .collect();
    samples.add("diagnoses", "Record<string, c.DiagnosisCase>", &cases);

    let observations: Observations =
        serde_json::from_value(cases["noPermission"]["observations"].clone()).unwrap();
    let address = Ipv4Addr::new(192, 0, 2, 5);
    let every_event = vec![
        Event::CaptureStarted {
            provider: Provider::DirectUdp,
            interface: Some("en8".into()),
        },
        Event::CaptureStarted {
            provider: Provider::Pcap,
            interface: None,
        },
        Event::CaptureStopped,
        Event::UdpFirst,
        Event::ValidD1,
        Event::UdpStopped,
        Event::NoValidD1,
        Event::D1Errors { count: 4 },
        Event::AdapterLost { name: "en8".into() },
        Event::AdapterBack { name: "en8".into() },
        Event::CaptureHeld,
        Event::CaptureResumed,
        Event::PermissionDenied,
        Event::CaptureFailed {
            error: "INTERFACE_DOWN".into(),
        },
        Event::StartRefused {
            error: "BIND_FAILED".into(),
        },
        Event::PingReplied {
            address,
            rtt_ms: 0.42,
        },
        Event::PingNoReply { address },
        Event::PingSendFailed {
            address,
            os_error: Some(65),
        },
        Event::TcpPort {
            address,
            port: 2222,
            outcome: PortOutcome::Open,
        },
        Event::TcpPort {
            address,
            port: 22,
            outcome: PortOutcome::Refused,
        },
        Event::TcpPort {
            address,
            port: 23,
            outcome: PortOutcome::TimedOut,
        },
        Event::TcpPort {
            address,
            port: 24,
            outcome: PortOutcome::Unreachable,
        },
        Event::TcpPort {
            address,
            port: 25,
            outcome: PortOutcome::Failed,
        },
    ];
    let events = EventLog {
        entries: every_event
            .into_iter()
            .zip(0..)
            .map(|(event, n)| LoggedEvent {
                unix_millis: 1_798_247_700_000 + n * 1000,
                event,
            })
            .collect(),
        dropped: 3,
    };
    assert_eq!(events.check(), Ok(()));
    let saved = SavedDiagnosis {
        file: "diagnosis-20261226-101500.json".into(),
        schema_version: 2,
        app_version: "0.2.0".into(),
        time_utc: "2026-12-26T01:15:00.000000Z".into(),
        unix_micros: 1_798_247_700_000_000,
        diagnosis: diagnose(&observations),
        observations,
        events: Some(events),
    };
    samples.add("savedDiagnosis", "c.SavedDiagnosis", &saved);
    let version_1 = SavedDiagnosis {
        schema_version: 1,
        events: None,
        ..saved.clone()
    };
    samples.add("savedDiagnosisVersion1", "c.SavedDiagnosis", &version_1);

    let name = || String::from("en7");
    let address = Ipv4Addr::new(2, 0, 0, 20);
    let unix_micros = 1_797_348_170_342_920;
    let (packets, age_ms, listened_ms) = (3600, 8.5, 6000.0);
    let mut evidence = vec![
        Evidence::NoAdapterChosen,
        Evidence::AdapterUnreadable { name: name() },
        Evidence::AdapterAbsent { name: name() },
        Evidence::LinkUp {
            name: name(),
            speed_bps: None,
        },
        Evidence::LinkDown { name: name() },
        Evidence::LinkUnknown { name: name() },
        Evidence::NoTarget,
        Evidence::NoAddress { name: name() },
        Evidence::OffSubnet {
            address,
            name: name(),
        },
        Evidence::NotProbed { address },
        Evidence::Replied {
            address,
            rtt_ms: 0.41,
            unix_micros,
        },
        Evidence::ArpOnly {
            address,
            unix_micros,
        },
        Evidence::NoReply {
            address,
            unix_micros,
        },
        Evidence::SendFailed {
            address,
            os_error: None,
            unix_micros,
        },
        Evidence::AnswerOutdated,
        Evidence::AnswerBeforeLinkLoss,
        Evidence::NoCapture,
        Evidence::PermissionDenied,
        Evidence::CaptureFailed,
        Evidence::CaptureHeld,
        Evidence::CaptureEnded,
        Evidence::Waiting { listened_ms },
        Evidence::UdpReceived { packets, age_ms },
        Evidence::UdpNone { listened_ms },
        Evidence::UdpSilent { packets, age_ms },
        Evidence::UdpNotCurrent,
        Evidence::ValidD1 {
            packets,
            streams: 1,
            age_ms,
        },
        Evidence::D1Silent { age_ms },
        Evidence::NoValidD1 { packets },
        Evidence::D1Stopped { age_ms },
        Evidence::MalformedD1,
        Evidence::NotD1,
        Evidence::ChecksumErrors { count: 4 },
        Evidence::PointNotStated,
        Evidence::PointAtReceiver,
        Evidence::ArrivedAtReceiver,
        Evidence::AddressedElsewhere,
        Evidence::NothingAtReceiver,
        Evidence::NoValidD1AtReceiver,
        Evidence::ReceiverNotSettled,
        Evidence::RelayedOn {
            destination: SocketAddrV4::new(address, 20_000),
            sent: packets,
        },
        Evidence::OperatorConfirmed { unix_millis: 1 },
        Evidence::OperatorDenied { unix_millis: 1 },
        Evidence::OperatorNotAsked,
        Evidence::HostIsNotApplication,
    ];
    let points = [
        CapturePoint::SwitchPort,
        CapturePoint::MirrorPort,
        CapturePoint::Tap,
        CapturePoint::SenderHost,
        CapturePoint::ReceiverHost,
    ];
    evidence.extend(points.map(|point| Evidence::PointElsewhere { point }));
    samples.add("diagnosisEvidence", "c.Evidence[]", &evidence);
    let steps = [
        NextStep::SettleEarlierStage,
        NextStep::ChooseAdapter,
        NextStep::ConnectAdapter,
        NextStep::CheckCable,
        NextStep::EnterTarget,
        NextStep::CheckIpSettings,
        NextStep::PingTarget,
        NextStep::LookForOtherEvidence,
        NextStep::StartCapture,
        NextStep::KeepWaiting,
        NextStep::GrantCaptureAccess,
        NextStep::UseDirectUdp,
        NextStep::CheckCaptureError,
        NextStep::CheckSenderOutput,
        NextStep::SendToThisMac,
        NextStep::CheckFirewall,
        NextStep::CheckPortFilter,
        NextStep::UseMirrorOrTap,
        NextStep::CheckPort,
        NextStep::CheckSenderFormat,
        NextStep::InspectPacket,
        NextStep::StatePoint,
        NextStep::CaptureAtReceiver,
        NextStep::CheckReceiverAddress,
        NextStep::CheckRelay,
        NextStep::AskOperator,
        NextStep::CheckApplicationPort,
        NextStep::CheckApplicationCamera,
        NextStep::CheckApplicationCoordinates,
    ];
    samples.add("nextSteps", "c.NextStep[]", &steps);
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

fn reception(signal: Signal, last_packet_age_ms: Option<f64>) -> Reception {
    Reception {
        signal,
        last_packet_age_ms,
        valid_packets: 1,
        checksum_errors: 1,
        other_packets: 2,
    }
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
        pose: known.then(|| packets().remove(0).d1.unwrap()),
    };
    MetricsSnapshot {
        reception: reception(Signal::ValidD1, Some(84.0)),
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

fn add_settings(samples: &mut Samples) {
    use crate::settings::{CaptureAccess, SettingsInfo};

    let info = |passive_capture, exists| SettingsInfo {
        data_folder: "/Users/test/Library/Application Support/com.olkivlabs.trace".into(),
        recordings_folder: "/Users/test/Library/Application Support/com.olkivlabs.trace/recordings"
            .into(),
        recordings_folder_exists: exists,
        os_version: "Version 26.5 (Build 25F71)".into(),
        passive_capture,
    };
    samples.add(
        "settingsInfo",
        "c.SettingsInfo[]",
        &[
            info(CaptureAccess::Denied, true),
            info(CaptureAccess::Granted, false),
            info(CaptureAccess::Unknown, true),
        ],
    );
}

fn add_updates(samples: &mut Samples) {
    use crate::capture::Activity;
    use crate::update::{UpdateCheck, UpdateError, UpdateProgress, UpdateSettings};

    samples.add_input::<UpdateSettings>(
        "updateSettingsInput",
        "c.UpdateSettings[]",
        json!([{ "autoCheck": true, "introSeen": false }, { "autoCheck": false, "introSeen": true }]),
    );
    let settings = UpdateSettings::default();
    samples.add("updateSettings", "c.UpdateSettings", &settings);
    let checks = [
        UpdateCheck::Current {
            current: "0.4.0".into(),
        },
        UpdateCheck::Available {
            current: "0.4.0".into(),
            version: "0.4.1".into(),
            notes: Some("- Fixes".into()),
            date: Some("2026-12-27T09:00:00Z".into()),
        },
        UpdateCheck::Available {
            current: "0.4.0".into(),
            version: "0.4.1".into(),
            notes: None,
            date: None,
        },
    ];
    samples.add("updateChecks", "c.UpdateCheck[]", &checks);
    let progress = [
        UpdateProgress {
            received: 1024,
            total: Some(4096),
        },
        UpdateProgress {
            received: 1024,
            total: None,
        },
    ];
    samples.add("updateProgress", "c.UpdateProgress[]", &progress);
    let detail = || "detail".to_string();
    let mut errors = vec![
        UpdateError::Offline { detail: detail() },
        UpdateError::Server { detail: detail() },
        UpdateError::BadSignature { detail: detail() },
        UpdateError::NothingToInstall,
        UpdateError::AlreadyRunning,
        UpdateError::InstallFailed { detail: detail() },
        UpdateError::SettingsUnavailable { detail: detail() },
    ];
    for activity in [
        Activity::Capture,
        Activity::Relay,
        Activity::Signal,
        Activity::Change,
    ] {
        errors.push(UpdateError::Busy { activity });
    }
    samples.add("updateErrors", "c.UpdateError[]", &errors);
}
