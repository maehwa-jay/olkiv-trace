//! Comparison and storage of configurations, with invented values.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};
use trace_core::snapshot::{
    AdapterDifference, Configuration, Difference, DifferenceKind as Kind, Field, MAX_SNAPSHOTS,
    Match, RouteDifference, SnapshotError, SnapshotStore, compare,
};
use trace_core::storage::StorageError;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("olkiv-trace-snapshots-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wired(interface: &str) -> Value {
    json!({
        "identity": format!("ethernet/{interface}"),
        "interface": interface,
        "label": "USB LAN",
        "present": true,
        "wired": true,
        "link": true,
        "speedBps": 1_000_000_000,
        "ipv4": [{ "address": "2.0.0.10", "prefix": 24 }],
        "gateways": ["2.0.0.1"],
        "dns": ["192.0.2.1", "192.0.2.2"],
        "primary": false,
        "services": [{ "id": "A", "name": "Stage", "enabled": true, "method": "DHCP" }],
    })
}

/// Without a hardware address or a service.
fn tunnel(interface: &str) -> Value {
    with(
        wired(interface),
        &[
            ("identity", Value::Null),
            ("services", json!([])),
            ("wired", json!(false)),
        ],
    )
}

fn with(mut value: Value, changes: &[(&str, Value)]) -> Value {
    for (key, change) in changes {
        assert!(value.get(key).is_some(), "{key}");
        value[key] = change.clone();
    }
    value
}

fn route(destination: &str, prefix: u8, hop: Value, interface: &str) -> Value {
    json!({
        "destination": destination,
        "prefix": prefix,
        "hop": hop,
        "interface": interface,
        "scoped": false,
    })
}

fn gateway(address: &str) -> Value {
    json!({ "kind": "GATEWAY", "address": address })
}

fn configuration(adapters: Value, routes: Value) -> Configuration {
    let value = json!({ "adapters": adapters, "dns": ["192.0.2.1"], "routes": routes });
    serde_json::from_value(value).unwrap()
}

fn adapters(before: Value, after: Value) -> Vec<AdapterDifference> {
    compare(
        &configuration(before, json!([])),
        &configuration(after, json!([])),
    )
    .adapters
}

fn routes(before: Value, after: Value) -> Vec<RouteDifference> {
    let all = || json!([wired("en7"), wired("en0")]);
    compare(&configuration(all(), before), &configuration(all(), after)).routes
}

fn list(values: &[&str]) -> Option<Vec<String>> {
    Some(values.iter().map(ToString::to_string).collect())
}

type Found = (Field, Option<String>, Difference<String>);

/// Compares an adapter with a changed copy and returns what is not the same.
fn changed(changes: &[(&str, Value)]) -> (Kind, Vec<Found>) {
    let all = adapters(json!([wired("en7")]), json!([with(wired("en7"), changes)]));
    assert_eq!(all.len(), 1);
    let found = all.into_iter().next().unwrap();
    assert_eq!(found.matched, Match::Hardware);
    let fields = found.fields.into_iter();
    let fields = fields.filter(|field| field.difference.kind != Kind::Same);
    (
        found.kind,
        fields
            .map(|field| (field.field, field.key, field.difference))
            .collect(),
    )
}

#[test]
fn equal_configurations_have_no_difference() {
    let all = json!([wired("en7"), tunnel("utun4")]);
    let routes = json!([
        route("0.0.0.0", 0, gateway("2.0.0.1"), "en7"),
        route("2.0.0.0", 24, json!({ "kind": "DIRECT" }), "en7"),
    ]);
    let same = configuration(all, routes);
    let found = compare(&same, &same);
    assert_eq!(found.adapters.len(), 2);
    assert!(found.adapters.iter().all(|one| one.kind == Kind::Same));
    let fields = || found.adapters.iter().flat_map(|one| &one.fields);
    assert!(fields().all(|field| field.difference.kind == Kind::Same));
    assert_eq!(fields().filter(|one| one.field == Field::Speed).count(), 1);
    assert_eq!(found.dns.kind, Kind::Same);
    assert_eq!(found.routes.len(), 2);
    assert!(
        found
            .routes
            .iter()
            .all(|one| one.difference.kind == Kind::Same)
    );
    assert!(found.routes_known);
}

#[test]
fn each_kind_of_difference_is_found() {
    let one = |field, key: Option<&str>, kind, before: &[&str], after: &[&str]| {
        let difference = Difference {
            kind,
            before: list(before),
            after: list(after),
        };
        (
            Kind::Changed,
            vec![(field, key.map(Into::into), difference)],
        )
    };
    let service = |enabled: bool, method: &str| json!([{ "id": "A", "name": "Stage", "enabled": enabled, "method": method }]);
    for (key, value, expected) in [
        (
            "ipv4",
            json!([{ "address": "2.0.0.10", "prefix": 24 }, { "address": "10.0.0.5", "prefix": 8 }]),
            one(
                Field::Address,
                Some("10.0.0.5"),
                Kind::Added,
                &[],
                &["10.0.0.5/8"],
            ),
        ),
        (
            "ipv4",
            json!([]),
            one(
                Field::Address,
                Some("2.0.0.10"),
                Kind::Removed,
                &["2.0.0.10/24"],
                &[],
            ),
        ),
        (
            "ipv4",
            json!([{ "address": "2.0.0.10", "prefix": 16 }]),
            one(
                Field::Address,
                Some("2.0.0.10"),
                Kind::Changed,
                &["2.0.0.10/24"],
                &["2.0.0.10/16"],
            ),
        ),
        (
            "gateways",
            json!([]),
            one(Field::Gateway, None, Kind::Removed, &["2.0.0.1"], &[]),
        ),
        (
            "gateways",
            json!(["2.0.0.2"]),
            one(
                Field::Gateway,
                None,
                Kind::Changed,
                &["2.0.0.1"],
                &["2.0.0.2"],
            ),
        ),
        // macOS asks the servers in this order.
        (
            "dns",
            json!(["192.0.2.2", "192.0.2.1"]),
            one(
                Field::Dns,
                None,
                Kind::Changed,
                &["192.0.2.1", "192.0.2.2"],
                &["192.0.2.2", "192.0.2.1"],
            ),
        ),
        (
            "primary",
            json!(true),
            one(Field::Primary, None, Kind::Changed, &["NO"], &["YES"]),
        ),
        (
            "speedBps",
            json!(100_000_000),
            one(
                Field::Speed,
                None,
                Kind::Changed,
                &["1000000000"],
                &["100000000"],
            ),
        ),
        (
            "services",
            service(true, "STATIC"),
            one(
                Field::Method,
                Some("Stage"),
                Kind::Changed,
                &["DHCP"],
                &["STATIC"],
            ),
        ),
        (
            "services",
            service(false, "DHCP"),
            one(
                Field::Method,
                Some("Stage"),
                Kind::Changed,
                &["DHCP"],
                &["DISABLED"],
            ),
        ),
    ] {
        assert_eq!(changed(&[(key, value.clone())]), expected, "{key} {value}");
    }

    // Without a link there is no speed, which is not an unknown one.
    let (kind, fields) = changed(&[("link", json!(false)), ("speedBps", Value::Null)]);
    let kinds: Vec<_> = fields
        .iter()
        .map(|(field, _, one)| (*field, one.kind))
        .collect();
    assert_eq!(kind, Kind::Changed);
    assert_eq!(
        kinds,
        [(Field::Link, Kind::Changed), (Field::Speed, Kind::Removed)]
    );
}

#[test]
fn an_unknown_value_is_neither_the_same_nor_changed() {
    for (key, field) in [
        ("link", Field::Link),
        ("speedBps", Field::Speed),
        ("dns", Field::Dns),
    ] {
        let (kind, fields) = changed(&[(key, Value::Null)]);
        assert_eq!(kind, Kind::Unknown, "{key}");
        let unknown = fields.iter().find(|one| one.0 == field).unwrap();
        assert_eq!((unknown.2.kind, &unknown.2.after), (Kind::Unknown, &None));
        // Not even when both sides do not know it.
        let blind = json!([with(wired("en7"), &[(key, Value::Null)])]);
        let both = adapters(blind.clone(), blind);
        assert_eq!(both[0].kind, Kind::Unknown, "{key}");
    }
    let (kind, fields) = changed(&[("ipv4", json!([{ "address": "2.0.0.10", "prefix": null }]))]);
    assert_eq!((kind, fields[0].2.kind), (Kind::Unknown, Kind::Unknown));
    let no_method = json!([{ "id": "A", "name": null, "enabled": true, "method": null }]);
    let (kind, fields) = changed(&[("services", no_method)]);
    assert_eq!((kind, fields.len()), (Kind::Unknown, 1));
    assert_eq!(
        fields[0].1.as_deref(),
        Some("A"),
        "the ID stands in for the name"
    );
    // A real change is not hidden by an unknown value next to it.
    let (kind, _) = changed(&[("dns", Value::Null), ("primary", json!(true))]);
    assert_eq!(kind, Kind::Changed);

    let mut before = configuration(json!([]), json!([]));
    let after = before.clone();
    (before.dns, before.routes) = (None, None);
    let found = compare(&before, &after);
    assert_eq!(found.dns.kind, Kind::Unknown);
    assert!(!found.routes_known && found.routes.is_empty());
    assert!(!compare(&after, &before).routes_known);
}

#[test]
fn a_radio_has_no_speed_to_compare() {
    let wifi = |speed: u64| {
        json!([with(
            wired("en0"),
            &[("wired", json!(false)), ("speedBps", json!(speed))]
        )])
    };
    let found = adapters(wifi(97_000_000), wifi(433_000_000));
    assert_eq!(found[0].kind, Kind::Same);
}

#[test]
fn a_renamed_adapter_still_matches_and_a_taken_over_name_does_not() {
    let identity = |name: &str, hardware: &str| with(wired(name), &[("identity", json!(hardware))]);
    // The adapter moved from en7 to en8, and a different one now is en7.
    let found = adapters(
        json!([identity("en7", "ethernet/one")]),
        json!([
            with(identity("en7", "ethernet/two"), &[("services", json!([]))]),
            identity("en8", "ethernet/one"),
        ]),
    );
    assert_eq!(found.len(), 2);
    assert_eq!(
        (found[0].matched, found[0].kind),
        (Match::Hardware, Kind::Changed)
    );
    assert_eq!(found[0].interface.as_deref(), Some("en8"));
    let renamed: Vec<_> = found[0]
        .fields
        .iter()
        .filter(|field| field.difference.kind != Kind::Same)
        .collect();
    assert_eq!(renamed.len(), 1);
    assert_eq!(renamed[0].field, Field::Interface);
    assert_eq!(renamed[0].difference.before, list(&["en7"]));
    assert_eq!(
        (found[1].matched, found[1].kind),
        (Match::None, Kind::Added)
    );
    assert_eq!(found[1].interface.as_deref(), Some("en7"));

    // The same service on other hardware is another adapter.
    let found = adapters(
        json!([identity("en7", "ethernet/one")]),
        json!([identity("en7", "ethernet/two")]),
    );
    let kinds: Vec<_> = found.iter().map(|one| one.kind).collect();
    assert_eq!(kinds, [Kind::Removed, Kind::Added]);
}

#[test]
fn an_adapter_without_hardware_address_is_matched_by_service_or_marked_as_by_name() {
    let vpn = |name: Value, service: &str| {
        let services =
            json!([{ "id": service, "name": "VPN", "enabled": true, "method": "OTHER" }]);
        with(tunnel("x"), &[("interface", name), ("services", services)])
    };
    let one = |before: Value, after: Value| {
        let found = adapters(json!([before]), json!([after]));
        found.iter().map(|one| one.matched).collect::<Vec<_>>()
    };
    // Reconnected, with another interface or none.
    assert_eq!(
        one(vpn(json!("utun4"), "V"), vpn(json!("utun6"), "V")),
        [Match::Service]
    );
    assert_eq!(
        one(vpn(json!("utun4"), "V"), vpn(Value::Null, "V")),
        [Match::Service]
    );
    // Two different services are two things, even with one name.
    assert_eq!(
        one(vpn(json!("utun4"), "V"), vpn(json!("utun4"), "W")),
        [Match::None, Match::None]
    );
    assert_eq!(one(tunnel("utun4"), tunnel("utun4")), [Match::Name]);
    assert_eq!(
        one(tunnel("utun4"), tunnel("utun5")),
        [Match::None, Match::None]
    );
    // An adapter with an identity never goes by its name.
    let bare = with(wired("en7"), &[("services", json!([]))]);
    assert_eq!(one(bare, tunnel("en7")), [Match::None, Match::None]);
}

#[test]
fn an_unplugged_adapter_is_not_shown_as_unknown() {
    let gone = with(
        wired("en7"),
        &[
            ("present", json!(false)),
            ("link", Value::Null),
            ("speedBps", Value::Null),
            ("ipv4", json!([])),
            ("gateways", json!([])),
            ("dns", json!([])),
        ],
    );
    let found = adapters(json!([wired("en7")]), json!([gone]));
    assert_eq!(found[0].kind, Kind::Changed);
    let unknown =
        |one: &&trace_core::snapshot::FieldDifference| one.difference.kind == Kind::Unknown;
    assert_eq!(found[0].fields.iter().find(unknown), None);
    // Gone from the list as well: all its values are removed.
    let found = adapters(json!([wired("en7")]), json!([]));
    assert_eq!(found[0].kind, Kind::Removed);
    assert!(
        found[0]
            .fields
            .iter()
            .all(|one| one.difference.kind == Kind::Removed)
    );
}

#[test]
fn routes_are_compared_by_destination_and_follow_a_renamed_adapter() {
    let direct = || json!({ "kind": "DIRECT" });
    let default = |address: &str, name: &str| route("0.0.0.0", 0, gateway(address), name);
    let kinds = |before: Value, after: Value| {
        let found = routes(before, after);
        found
            .iter()
            .map(|one| one.difference.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kinds(
            json!([default("2.0.0.1", "en7")]),
            json!([default("2.0.0.2", "en7")])
        ),
        [Kind::Changed]
    );
    // The same destination through another adapter is a changed route.
    let moved = routes(
        json!([default("2.0.0.1", "en7")]),
        json!([
            default("2.0.0.1", "en0"),
            route("10.0.0.0", 8, direct(), "en7")
        ]),
    );
    let found: Vec<_> = moved
        .iter()
        .map(|one| (one.prefix, one.difference.kind))
        .collect();
    assert_eq!(found, [(Some(0), Kind::Changed), (Some(8), Kind::Added)]);
    assert_eq!(
        moved[0].difference.before.as_ref().unwrap()[0]
            .interface
            .as_deref(),
        Some("en7")
    );
    assert_eq!(
        moved[0].difference.after.as_ref().unwrap()[0]
            .interface
            .as_deref(),
        Some("en0")
    );
    let net = |prefix| json!([route("10.0.0.0", prefix, direct(), "en7")]);
    assert_eq!(kinds(net(8), net(16)), [Kind::Removed, Kind::Added]);
    assert_eq!(kinds(net(8), json!([])), [Kind::Removed]);

    // Two defaults that only bound traffic uses do not hide each other.
    let scoped = |name: &str| with(default("2.0.0.1", name), &[("scoped", json!(true))]);
    assert_eq!(
        kinds(
            json!([scoped("en7"), default("2.0.0.1", "en7")]),
            json!([scoped("en0"), default("2.0.0.1", "en7")])
        ),
        [Kind::Same, Kind::Removed, Kind::Added]
    );
    // The order of the kernel does not count.
    let (a, b) = (default("2.0.0.1", "en7"), default("2.0.0.1", "en0"));
    assert_eq!(kinds(json!([a, b]), json!([b, a])), [Kind::Same]);

    // What has no interface or no readable gateway is unknown, unless it came or went.
    let blind = json!([with(
        default("2.0.0.1", "en7"),
        &[("interface", Value::Null)]
    )]);
    assert_eq!(kinds(blind.clone(), blind.clone()), [Kind::Unknown]);
    assert_eq!(kinds(blind, json!([])), [Kind::Removed]);
    let other = json!([route(
        "0.0.0.0",
        0,
        json!({ "kind": "GATEWAY", "address": null }),
        "en7"
    )]);
    assert_eq!(kinds(other.clone(), other), [Kind::Unknown]);

    // en7 is called en8 now, and its routes are still the same.
    let hardware = |name: &str| json!([with(wired(name), &[("identity", json!("ethernet/one"))])]);
    let table = |name: &str| json!([default("2.0.0.1", name), scoped(name)]);
    let found = compare(
        &configuration(hardware("en7"), table("en7")),
        &configuration(hardware("en8"), table("en8")),
    );
    let kinds: Vec<_> = found.routes.iter().map(|one| one.difference.kind).collect();
    assert_eq!(kinds, [Kind::Same, Kind::Same]);
}

#[test]
fn snapshots_survive_a_restart_and_ids_are_not_reused() {
    let dir = TempDir::new();
    let mut store = SnapshotStore::open(&dir.0).unwrap();
    let full = configuration(
        json!([wired("en7"), tunnel("utun4")]),
        json!([route("0.0.0.0", 0, gateway("2.0.0.1"), "en7")]),
    );
    let mut unknown = full.clone();
    (unknown.dns, unknown.routes) = (None, None);
    assert_eq!(store.add("  설치 전 ", 5, full.clone()), Ok(1));
    assert_eq!(store.add("After", 6, unknown.clone()), Ok(2));
    assert!(matches!(
        SnapshotStore::open(&dir.0),
        Err(SnapshotError::Storage(StorageError::StoreInUse))
    ));
    let before = store.list().to_vec();
    drop(store);

    let mut store = SnapshotStore::open(&dir.0).unwrap();
    assert_eq!(store.list(), before);
    assert_eq!(store.damaged_file(), None);
    let first = store.get(1).unwrap();
    assert_eq!(
        (first.name.as_str(), first.taken_unix_millis),
        ("설치 전", 5)
    );
    assert_eq!(first.configuration, full);
    assert_eq!(
        store.get(2).unwrap().configuration,
        unknown,
        "unknown stays unknown"
    );
    assert_eq!(store.delete(2), Ok(()));
    let gone = SnapshotError::SnapshotNotFound { id: 2 };
    assert_eq!(store.delete(2), Err(gone.clone()));
    assert_eq!(store.get(2), Err(gone));
    drop(store);
    let mut store = SnapshotStore::open(&dir.0).unwrap();
    assert_eq!(store.add("Third", 7, full), Ok(3));
}

#[test]
fn a_damaged_file_is_kept_and_a_newer_one_is_left_alone() {
    let damaged = [
        "{".to_owned(),
        r#"{"schemaVersion":1,"nextId":1,"snapshots":[],"extra":1}"#.to_owned(),
        r#"{"schemaVersion":1,"nextId":0,"snapshots":[]}"#.to_owned(),
        {
            let empty = json!({ "adapters": [], "dns": null, "routes": null });
            let one = json!({ "id": 2, "name": "A", "takenUnixMillis": 1, "configuration": empty });
            json!({ "schemaVersion": 1, "nextId": 2, "snapshots": [one] }).to_string()
        },
    ];
    for text in damaged {
        let dir = TempDir::new();
        fs::write(dir.0.join("snapshots.json"), &text).unwrap();
        let mut store = SnapshotStore::open(&dir.0).unwrap();
        assert!(store.list().is_empty());
        let kept = store
            .damaged_file()
            .expect("the file was damaged")
            .to_owned();
        store
            .add("New", 1, configuration(json!([]), json!([])))
            .unwrap();
        assert_eq!(fs::read_to_string(kept).unwrap(), text);
    }

    let dir = TempDir::new();
    let newer = r#"{"schemaVersion":2,"anything":[]}"#;
    let path = dir.0.join("snapshots.json");
    fs::write(&path, newer).unwrap();
    let error = SnapshotStore::open(&dir.0).unwrap_err();
    let expected = StorageError::UnsupportedVersion { found: 2 };
    assert_eq!(error, SnapshotError::Storage(expected));
    assert_eq!(fs::read_to_string(path).unwrap(), newer);
}

#[test]
fn a_full_store_refuses_and_deletes_nothing() {
    let dir = TempDir::new();
    let mut store = SnapshotStore::open(&dir.0).unwrap();
    let empty = configuration(json!([]), json!([]));
    for name in ["", "  ", "a\nb", &"x".repeat(65)] {
        let refused = store.add(name, 1, empty.clone());
        assert_eq!(refused, Err(SnapshotError::InvalidSnapshotName), "{name:?}");
    }
    for at in 0..MAX_SNAPSHOTS {
        // The same name twice is fine: the time tells them apart.
        store.add("Same", at as u64, empty.clone()).unwrap();
    }
    let limit = MAX_SNAPSHOTS;
    let full = Err(SnapshotError::TooManySnapshots { limit });
    assert_eq!(store.add("One more", 99, empty.clone()), full);
    assert_eq!(store.list().len(), MAX_SNAPSHOTS);
    assert_eq!(store.list()[0].id, 1, "the oldest is still there");
    store.delete(1).unwrap();
    assert!(store.add("One more", 99, empty).is_ok());
}
