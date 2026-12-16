//! Every store here works on real files in a directory of its own under `target/`.

use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use trace_core::ipv4::{CidrError, Ipv4Cidr};
use trace_core::profile::{
    ImportError, MAX_ALIASES, MAX_PORTS, Profile, ProfileError, ProfileInput, ProfileStore,
    RelayField, StoreError,
};

fn empty_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("profiles")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn input(value: Value) -> ProfileInput {
    serde_json::from_value(value).unwrap()
}

fn named(name: &str) -> ProfileInput {
    input(json!({ "name": name }))
}

/// Three sites with different networks, the first one on a closed public block.
fn sites() -> [Value; 3] {
    [
        json!({
            "name": "로봇암 A",
            "nic": { "fingerprint": "ethernet/02:00:5e:10:00:01", "label": "USB 10/100/1000 LAN" },
            "ipv4": "2.0.0.10/24",
            "target": "2.0.0.50",
            "ports": [40000, 1],
            "expectedRate": 59.94,
            "cameraId": 0,
            "aliases": [
                { "address": "2.0.0.50", "name": "로봇 컨트롤러" },
                { "address": "2.0.0.51", "name": "XR Box" }
            ]
        }),
        json!({
            "name": "Studio B",
            "nic": null,
            "ipv4": "10.20.30.40/8",
            "target": "10.99.0.1",
            "ports": [65535],
            "expectedRate": 50.0,
            "cameraId": 255,
            "aliases": []
        }),
        json!({
            "name": "Bench",
            "nic": null,
            "ipv4": "192.168.77.129/25",
            "target": null,
            "ports": [],
            "expectedRate": null,
            "cameraId": null,
            "aliases": []
        }),
    ]
}

fn json_of(profile: &Profile) -> Value {
    serde_json::to_value(profile).unwrap()
}

fn error_of(value: Value) -> ProfileError {
    input(value).validate().unwrap_err()
}

#[test]
fn three_profiles_are_the_same_in_a_new_store() {
    let dir = empty_dir("reload");
    let mut store = ProfileStore::open(&dir).unwrap();
    assert!(store.list().is_empty(), "nothing is preset");
    let ids = sites().map(|site| store.create(input(site)).unwrap());
    let before = store.list().to_vec();
    drop(store);

    let store = ProfileStore::open(&dir).unwrap();
    assert_eq!(store.list(), before);
    assert_eq!(store.damaged_file(), None);
    for (id, site) in ids.into_iter().zip(sites()) {
        assert_eq!(json_of(store.get(id).unwrap()), site);
    }
}

#[test]
fn only_the_name_is_required_and_nothing_is_filled_in() {
    assert_eq!(
        json_of(&named("  Empty  ").validate().unwrap()),
        json!({
            "name": "Empty", "nic": null, "ipv4": null, "target": null, "ports": [],
            "expectedRate": null, "cameraId": null, "aliases": []
        })
    );
}

#[test]
fn update_and_delete_are_saved_and_ids_are_never_reused() {
    let dir = empty_dir("update");
    let mut store = ProfileStore::open(&dir).unwrap();
    let [a, b, c] = ["A", "B", "C"].map(|name| store.create(named(name)).unwrap());
    store.update(b, input(sites()[1].clone())).unwrap();
    store.delete(a).unwrap();
    store.delete(c).unwrap();
    drop(store);

    let mut store = ProfileStore::open(&dir).unwrap();
    assert_eq!(store.list().len(), 1);
    assert_eq!(json_of(store.get(b).unwrap()), sites()[1]);
    for id in [a, c] {
        let missing = StoreError::ProfileNotFound { id };
        assert_eq!(store.get(id).unwrap_err(), missing);
        assert_eq!(store.update(id, named("X")).unwrap_err(), missing);
        assert_eq!(store.delete(id).unwrap_err(), missing);
    }
    let d = store.create(named("D")).unwrap();
    assert!(![a, b, c].contains(&d));
}

#[test]
fn invalid_addresses_and_prefixes_are_rejected() {
    use CidrError::{InvalidAddress, InvalidPrefix, UnusableHost};
    let cases = [
        ("", InvalidAddress),
        ("192.168.1/24", InvalidAddress),
        ("192.168.1.256/24", InvalidAddress),
        ("192.168.01.5/24", InvalidAddress),
        ("fe80::1/64", InvalidAddress),
        ("host/24", InvalidAddress),
        ("192.168.1.5", InvalidPrefix),
        ("192.168.1.5/", InvalidPrefix),
        ("192.168.1.5/0", InvalidPrefix),
        ("192.168.1.5/33", InvalidPrefix),
        ("192.168.1.5/-1", InvalidPrefix),
        ("192.168.1.5/+24", InvalidPrefix),
        ("192.168.1.5/024", InvalidPrefix),
        ("192.168.1.5/24/1", InvalidPrefix),
        ("192.168.1.5/255.255.255.0", InvalidPrefix),
        ("192.168.1.0/24", UnusableHost),
        ("192.168.1.255/24", UnusableHost),
        // 129/25 starts at 128, and 130/30 spans 128 to 131.
        ("192.168.1.128/25", UnusableHost),
        ("192.168.1.131/30", UnusableHost),
        ("0.0.0.5/24", UnusableHost),
        ("127.0.0.1/8", UnusableHost),
        ("169.254.10.1/16", UnusableHost),
        ("224.0.0.5/24", UnusableHost),
        ("240.0.0.5/24", UnusableHost),
        ("255.255.255.255/32", UnusableHost),
    ];
    for (ipv4, reason) in cases {
        let error = error_of(json!({ "name": "A", "ipv4": ipv4 }));
        assert_eq!(error, ProfileError::InvalidIpv4 { reason }, "{ipv4:?}");
    }
    for target in [
        "",
        "2.0.0",
        "2.0.0.5/24",
        "0.0.0.0",
        "239.1.1.1",
        "255.255.255.255",
    ] {
        let error = error_of(json!({ "name": "A", "target": target }));
        assert_eq!(error, ProfileError::InvalidTarget, "{target:?}");
    }
}

#[test]
fn edge_addresses_that_an_adapter_can_have_are_accepted() {
    let cases = [
        ("1.0.0.1/1", "0.0.0.0", "127.255.255.255"),
        ("192.168.0.255/23", "192.168.0.0", "192.168.1.255"),
        ("192.168.1.129/30", "192.168.1.128", "192.168.1.131"),
        ("192.168.1.130/31", "192.168.1.130", "192.168.1.131"),
        ("192.168.1.130/32", "192.168.1.130", "192.168.1.130"),
        (" 223.255.255.254/24 ", "223.255.255.0", "223.255.255.255"),
    ];
    for (text, network, broadcast) in cases {
        let cidr = Ipv4Cidr::parse_host(text).unwrap();
        assert_eq!(cidr.to_string(), text.trim());
        assert_eq!(cidr.network(), network.parse::<Ipv4Addr>().unwrap());
        assert_eq!(cidr.broadcast(), broadcast.parse::<Ipv4Addr>().unwrap());
    }
}

#[test]
fn invalid_ports_rates_and_camera_ids_are_rejected() {
    for port in [0, -1, 65_536, i64::MAX] {
        let error = error_of(json!({ "name": "A", "ports": [40000, port] }));
        assert_eq!(error, ProfileError::InvalidPort { port });
    }
    assert_eq!(
        error_of(json!({ "name": "A", "ports": [7, 8, 7] })),
        ProfileError::DuplicatePort { port: 7 }
    );
    let ports: Vec<_> = (1..=MAX_PORTS + 1).collect();
    assert_eq!(
        error_of(json!({ "name": "A", "ports": ports })),
        ProfileError::TooManyPorts
    );
    for rate in [0.0, -50.0, 0.99, 10_000.1] {
        let error = error_of(json!({ "name": "A", "expectedRate": rate }));
        assert_eq!(error, ProfileError::InvalidExpectedRate, "{rate}");
    }
    for id in [-1, 256] {
        let error = error_of(json!({ "name": "A", "cameraId": id }));
        assert_eq!(error, ProfileError::InvalidCameraId, "{id}");
    }
}

#[test]
fn invalid_names_adapters_and_aliases_are_rejected() {
    let long = "가".repeat(65);
    for text in ["", "  ", "a\nb", "a\u{0}", long.as_str()] {
        assert_eq!(error_of(json!({ "name": text })), ProfileError::InvalidName);
        for nic in [
            json!({ "fingerprint": text, "label": "LAN" }),
            json!({ "fingerprint": "ethernet/02:00:5e:10:00:01", "label": text }),
        ] {
            let error = error_of(json!({ "name": "A", "nic": nic }));
            assert_eq!(error, ProfileError::InvalidNic);
        }
        let alias = json!({ "address": "2.0.0.1", "name": text });
        assert_eq!(
            error_of(json!({ "name": "A", "aliases": [alias] })),
            ProfileError::InvalidAlias { index: 0 }
        );
    }
    assert!(named(&"가".repeat(64)).validate().is_ok());

    let alias = |address: &str| json!({ "address": address, "name": "Robot" });
    assert_eq!(
        error_of(json!({ "name": "A", "aliases": [alias("2.0.0.1"), alias("2.0.0")] })),
        ProfileError::InvalidAlias { index: 1 }
    );
    assert_eq!(
        error_of(json!({ "name": "A", "aliases": [alias("2.0.0.1"), alias("2.0.0.1")] })),
        ProfileError::DuplicateAlias { index: 1 }
    );
    let many = vec![alias("2.0.0.1"); MAX_ALIASES + 1];
    assert_eq!(
        error_of(json!({ "name": "A", "aliases": many })),
        ProfileError::TooManyAliases
    );
}

#[test]
fn a_rejected_change_leaves_the_file_and_the_list_alone() {
    let dir = empty_dir("rejected");
    let mut store = ProfileStore::open(&dir).unwrap();
    let id = store.create(input(sites()[0].clone())).unwrap();
    let file = fs::read(dir.join("profiles.json")).unwrap();

    let bad = || input(json!({ "name": "A", "ports": [0] }));
    let reason = ProfileError::InvalidPort { port: 0 };
    let error = StoreError::InvalidProfile { reason };
    assert_eq!(store.create(bad()).unwrap_err(), error);
    assert_eq!(store.update(id, bad()).unwrap_err(), error);
    assert_eq!(json_of(store.get(id).unwrap()), sites()[0]);
    assert_eq!(store.list().len(), 1);
    assert_eq!(fs::read(dir.join("profiles.json")).unwrap(), file);
}

#[test]
fn a_damaged_file_is_kept_and_the_store_still_works() {
    let dir = empty_dir("damaged");
    let mut store = ProfileStore::open(&dir).unwrap();
    for site in sites() {
        store.create(input(site)).unwrap();
    }
    drop(store);
    let file = dir.join("profiles.json");
    let good = fs::read_to_string(&file).unwrap();
    let damaged: Vec<Vec<u8>> = vec![
        good.as_bytes()[..good.len() / 2].to_vec(),
        Vec::new(),
        vec![0xFF, 0x00, 0xFE],
        b"[]".to_vec(),
        good.replace("\"schemaVersion\": 1", "\"schemaVersion\": 0")
            .into(),
        good.replace("10.20.30.40/8", "10.20.30.40/99").into(),
        good.replace("\"cameraId\"", "\"camera\"").into(),
        good.replace("\"id\": 2", "\"id\": 1").into(),
        good.replace("\"nextId\": 4", "\"nextId\": 3").into(),
        br#"{"schemaVersion":1,"nextId":0,"profiles":[]}"#.to_vec(),
        br#"{"schemaVersion":1,"nextId":9007199254740992,"profiles":[]}"#.to_vec(),
    ];
    for (index, bytes) in damaged.iter().enumerate() {
        assert_ne!(bytes, good.as_bytes(), "case {index} changes nothing");
        fs::write(&file, bytes).unwrap();
        let mut store = ProfileStore::open(&dir).unwrap();
        assert!(store.list().is_empty(), "case {index}");
        let kept = store.damaged_file().unwrap().to_owned();
        assert_eq!(&fs::read(&kept).unwrap(), bytes, "case {index}");
        let id = store.create(named("After")).unwrap();
        drop(store);

        let store = ProfileStore::open(&dir).unwrap();
        assert_eq!(store.damaged_file(), None);
        assert_eq!(store.get(id).unwrap().name, "After");
        assert_eq!(&fs::read(&kept).unwrap(), bytes, "case {index}");
    }
    // Every damaged file is still there, each under its own name.
    for (index, bytes) in damaged.iter().enumerate() {
        let kept = dir.join(format!("profiles.damaged-{}.json", index + 1));
        assert_eq!(&fs::read(kept).unwrap(), bytes);
    }
}

#[test]
fn a_file_from_a_newer_version_is_not_touched() {
    let dir = empty_dir("newer");
    fs::create_dir_all(&dir).unwrap();
    let newer = r#"{"schemaVersion":2,"sites":{}}"#;
    fs::write(dir.join("profiles.json"), newer).unwrap();
    assert_eq!(
        ProfileStore::open(&dir).unwrap_err(),
        StoreError::UnsupportedVersion { found: 2 }
    );
    assert_eq!(
        fs::read_to_string(dir.join("profiles.json")).unwrap(),
        newer
    );
}

#[test]
fn an_unreadable_file_is_an_error_not_damage() {
    let dir = empty_dir("unreadable");
    fs::create_dir_all(dir.join("profiles.json")).unwrap();
    assert!(matches!(
        ProfileStore::open(&dir).unwrap_err(),
        StoreError::StorageFailed { os_error: Some(_) }
    ));
    assert!(dir.join("profiles.json").is_dir());
}

#[test]
fn a_failed_write_keeps_the_previous_profiles() {
    let dir = empty_dir("write-failure");
    let mut store = ProfileStore::open(&dir).unwrap();
    let id = store.create(named("Kept")).unwrap();
    // A directory in the place of the temporary file makes the next write fail.
    fs::create_dir(dir.join("profiles.json.tmp")).unwrap();
    for error in [
        store.create(named("Lost")).unwrap_err(),
        store.update(id, named("Lost")).unwrap_err(),
        store.delete(id).unwrap_err(),
    ] {
        assert!(matches!(error, StoreError::StorageFailed { .. }));
    }
    assert_eq!(store.list().len(), 1);
    assert_eq!(store.get(id).unwrap().name, "Kept");
    drop(store);

    // What a crash during a write leaves behind is ignored, then overwritten.
    fs::remove_dir(dir.join("profiles.json.tmp")).unwrap();
    fs::write(dir.join("profiles.json.tmp"), "{\"schemaV").unwrap();
    let mut store = ProfileStore::open(&dir).unwrap();
    assert_eq!(store.damaged_file(), None);
    assert_eq!(store.get(id).unwrap().name, "Kept");
    store.create(named("Next")).unwrap();
    assert!(!dir.join("profiles.json.tmp").exists());
}

#[test]
fn a_second_store_cannot_open_the_same_profiles() {
    let dir = empty_dir("in-use");
    let first = ProfileStore::open(&dir).unwrap();
    assert_eq!(
        ProfileStore::open(&dir).unwrap_err(),
        StoreError::StoreInUse
    );
    drop(first);
    assert!(ProfileStore::open(&dir).is_ok());
}

#[test]
fn only_the_user_can_read_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = empty_dir("permissions");
    let mut store = ProfileStore::open(&dir).unwrap();
    store.create(named("A")).unwrap();
    let mode = fs::metadata(dir.join("profiles.json"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn an_export_can_be_imported_by_another_store() {
    let mut source = ProfileStore::open(&empty_dir("export-source")).unwrap();
    let ids = sites().map(|site| source.create(input(site)).unwrap());
    let document = source.export(&[ids[0], ids[2]]).unwrap();
    assert_eq!(
        source.export(&[99]).unwrap_err(),
        StoreError::ProfileNotFound { id: 99 }
    );

    let dir = empty_dir("export-target");
    let mut target = ProfileStore::open(&dir).unwrap();
    // The same name stays: an import never replaces a profile.
    let existing = target.create(named("Bench")).unwrap();
    let imported = target.import(&document).unwrap();
    drop(target);

    let target = ProfileStore::open(&dir).unwrap();
    assert_eq!(target.list().len(), 3);
    assert_eq!(json_of(target.get(imported[0]).unwrap()), sites()[0]);
    assert_eq!(json_of(target.get(imported[1]).unwrap()), sites()[2]);
    assert_eq!(target.get(existing).unwrap().ipv4, None);
}

#[test]
fn a_bad_import_adds_nothing() {
    let dir = empty_dir("bad-import");
    let mut store = ProfileStore::open(&dir).unwrap();
    store.create(named("Kept")).unwrap();
    let file = fs::read(dir.join("profiles.json")).unwrap();

    let document = |version: u64, format: &str, profiles: Value| {
        json!({ "format": format, "schemaVersion": version, "profiles": profiles }).to_string()
    };
    let format = "olkiv-trace-profiles";
    let reason = ProfileError::InvalidPort { port: 70_000 };
    let second_is_bad = json!([{ "name": "Good" }, { "name": "Bad", "ports": [70000] }]);
    let cases = [
        ("not json".to_owned(), ImportError::Malformed),
        (document(1, "other", json!([])), ImportError::Malformed),
        (
            document(1, format, json!([{ "name": "A", "command": "x" }])),
            ImportError::Malformed,
        ),
        (
            document(2, format, json!([])),
            ImportError::UnsupportedVersion { found: 2 },
        ),
        (
            document(1, format, second_is_bad),
            ImportError::InvalidProfile { index: 1, reason },
        ),
        (" ".repeat(4 * 1024 * 1024 + 1), ImportError::TooLarge),
    ];
    for (text, reason) in cases {
        let error = store.import(&text).unwrap_err();
        assert_eq!(error, StoreError::ImportRejected { reason });
        assert_eq!(store.preview_import(&text).unwrap_err(), error);
    }
    let many = vec![json!({ "name": "A" }); 1000];
    assert_eq!(
        store.import(&document(1, format, json!(many))).unwrap_err(),
        StoreError::TooManyProfiles
    );
    assert_eq!(
        store
            .preview_import(&document(1, format, json!(many)))
            .unwrap_err(),
        StoreError::TooManyProfiles
    );
    assert_eq!(store.list().len(), 1);
    assert_eq!(fs::read(dir.join("profiles.json")).unwrap(), file);
}

#[test]
fn a_preview_names_what_an_import_adds_and_saves_nothing() {
    let dir = empty_dir("preview");
    let mut store = ProfileStore::open(&dir).unwrap();
    store.create(named("Studio B")).unwrap();
    let before = fs::read(dir.join("profiles.json")).unwrap();

    let mut profiles = sites().to_vec();
    // Spaces around a name are not part of it.
    profiles.push(json!({ "name": " Bench " }));
    let document = json!({
        "format": "olkiv-trace-profiles", "schemaVersion": 1, "profiles": profiles,
    })
    .to_string();
    let preview = store.preview_import(&document).unwrap();
    let shown: Vec<_> = preview
        .iter()
        .map(|one| (one.profile.name.as_str(), one.name_saved, one.name_repeated))
        .collect();
    let expected = [
        ("로봇암 A", false, false),
        ("Studio B", true, false),
        ("Bench", false, true),
        ("Bench", false, true),
    ];
    assert_eq!(shown, expected);
    assert_eq!(store.list().len(), 1);
    assert_eq!(fs::read(dir.join("profiles.json")).unwrap(), before);

    let ids = store.import(&document).unwrap();
    for (id, one) in ids.iter().zip(&preview) {
        assert_eq!(store.get(*id).unwrap(), &one.profile);
    }
    assert_eq!(
        store.get(1).unwrap(),
        &named("Studio B").validate().unwrap()
    );
}

#[test]
fn unknown_fields_are_refused_at_every_level() {
    let mut store = ProfileStore::open(&empty_dir("unknown-fields")).unwrap();
    let profile = json!({
        "name": "A",
        "nic": { "fingerprint": "ethernet/02:00:5e:10:00:01", "label": "LAN" },
        "aliases": [{ "address": "2.0.0.5", "name": "Receiver" }],
        "relay": relay(),
    });
    let document = json!({
        "format": "olkiv-trace-profiles", "schemaVersion": 1, "profiles": [profile],
    });
    assert_eq!(
        store.preview_import(&document.to_string()).unwrap().len(),
        1
    );
    for place in [
        "",
        "/profiles/0",
        "/profiles/0/nic",
        "/profiles/0/aliases/0",
        "/profiles/0/relay",
    ] {
        let mut document = document.clone();
        document.pointer_mut(place).unwrap()["autoStart"] = json!(true);
        let text = document.to_string();
        let reason = ImportError::Malformed;
        let refused = StoreError::ImportRejected { reason };
        assert_eq!(store.preview_import(&text).unwrap_err(), refused, "{place}");
        assert_eq!(store.import(&text).unwrap_err(), refused, "{place}");
    }
    // Cut off at any point.
    let text = document.to_string();
    for end in 0..text.len() {
        assert!(store.import(&text[..end]).is_err(), "{end}");
    }
    assert!(store.import(&"[".repeat(100_000)).is_err());
    assert_eq!(store.list(), []);
}

/// Written by the code of the tag `v0.1.0`.
#[test]
fn an_export_of_version_0_1_0_is_imported_and_exported_unchanged() {
    let path = "tests/fixtures/profiles-export-v0.1.0.json";
    let old = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    let mut store = ProfileStore::open(&empty_dir("v0.1.0")).unwrap();
    assert_eq!(store.preview_import(&old).unwrap().len(), 3);
    let ids = store.import(&old).unwrap();
    assert_eq!(store.export(&ids).unwrap(), old);
}

#[test]
fn errors_serialize_with_stable_codes() {
    let reason = ProfileError::InvalidIpv4 {
        reason: CidrError::UnusableHost,
    };
    assert_eq!(
        serde_json::to_value(StoreError::ImportRejected {
            reason: ImportError::InvalidProfile { index: 3, reason }
        })
        .unwrap(),
        json!({
            "code": "IMPORT_REJECTED",
            "reason": {
                "code": "INVALID_PROFILE",
                "index": 3,
                "reason": { "code": "INVALID_IPV4", "reason": { "code": "UNUSABLE_HOST" } }
            }
        })
    );
    assert_eq!(
        serde_json::to_value(StoreError::StorageFailed { os_error: Some(13) }).unwrap(),
        json!({ "code": "STORAGE_FAILED", "osError": 13 })
    );
}

/// The adapter writer belongs to `trace-net`. Profile code could reach it, or the OS API
/// behind it, only through a dependency, FFI or another program.
#[test]
fn profile_code_cannot_reach_the_adapter_writer() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tree = Command::new(env!("CARGO"))
        .args(["tree", "--offline", "--locked", "--package", "trace-core"])
        .args(["--edges", "normal,build", "--target", "all"])
        .args(["--prefix", "none", "--format", "{p}"])
        .current_dir(manifest_dir)
        .output()
        .unwrap();
    assert!(tree.status.success(), "{tree:?}");
    let tree = String::from_utf8(tree.stdout).unwrap();
    let packages: Vec<_> = tree
        .lines()
        .filter_map(|line| line.split(' ').next())
        .collect();
    assert!(packages.contains(&"trace-core") && packages.contains(&"serde_json"));
    for package in packages {
        let reaches_the_os = package != "trace-core" && package.starts_with("trace-")
            || [
                "system-configuration",
                "core-foundation",
                "security-framework",
            ]
            .iter()
            .any(|name| package.starts_with(name))
            || ["olkiv-trace", "libc", "nix", "rustix", "socket2"].contains(&package);
        assert!(!reaches_the_os, "trace-core depends on {package}");
    }

    let source = |name: &str| fs::read_to_string(manifest_dir.join("src").join(name)).unwrap();
    assert!(source("lib.rs").contains("\n#![forbid(unsafe_code)]\n"));
    for name in [
        "profile.rs",
        "profile/store.rs",
        "snapshot.rs",
        "snapshot/compare.rs",
        "snapshot/store.rs",
        "storage.rs",
        "ipv4.rs",
    ] {
        let source = source(name);
        for word in ["process", "Command", "extern", "UdpSocket", "TcpStream"] {
            assert!(!source.contains(word), "{name} mentions {word}");
        }
    }
}

/// Both files were written by the code of task 7 (commit d13fd49), before relays existed.
#[test]
fn profiles_of_the_first_format_load_unchanged() {
    let fixture = |name: &str| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        fs::read_to_string(dir.join(name)).unwrap()
    };
    let old = fixture("profiles-task07.json");
    let dir = empty_dir("task07");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("profiles.json"), &old).unwrap();
    let mut store = ProfileStore::open(&dir).unwrap();
    assert_eq!(store.damaged_file(), None);
    let read = || fs::read_to_string(dir.join("profiles.json")).unwrap();
    assert_eq!(read(), old, "opening writes nothing");

    let expected: Value = serde_json::from_str(&old).unwrap();
    let loaded = serde_json::to_value(store.list()).unwrap();
    assert_eq!(loaded, expected["profiles"]);
    assert!(store.list().iter().all(|s| s.profile.relay.is_none()));
    let ids: Vec<_> = store.list().iter().map(|stored| stored.id).collect();
    assert_eq!(ids, [1, 3]);
    let export = fixture("profiles-export-task07.json");
    assert_eq!(store.export(&ids).unwrap(), export);

    // Saved again without a relay, the file is the same one, byte for byte.
    let same = expected["profiles"][0]["profile"].clone();
    store.update(1, input(same)).unwrap();
    assert_eq!(read(), old);
    let imported = store.import(&export).unwrap();
    assert_eq!(imported, [4, 5]);
    assert_eq!(store.get(4).unwrap(), store.get(1).unwrap());
}

/// The example of `OLKIV_TRACE_Task_16_Addendum.md`.
fn relay() -> Value {
    json!({
        "listen": "192.168.1.77",
        "sender": "192.168.1.3",
        "source": "2.0.0.53",
        "destination": "2.0.0.5",
        "destinationPort": 20000,
    })
}

#[test]
fn relay_settings_are_saved_exported_and_taken_away_again() {
    let dir = empty_dir("relay");
    let mut store = ProfileStore::open(&dir).unwrap();
    let mut site = sites()[0].clone();
    site["relay"] = relay();
    let id = store.create(input(site.clone())).unwrap();
    drop(store);
    let mut store = ProfileStore::open(&dir).unwrap();
    assert_eq!(json_of(store.get(id).unwrap()), site);
    let export = store.export(&[id]).unwrap();
    let copy = store.import(&export).unwrap()[0];
    assert_eq!(store.get(copy).unwrap(), store.get(id).unwrap());

    site["relay"] = Value::Null;
    store.update(id, input(site)).unwrap();
    assert_eq!(json_of(store.get(id).unwrap()), sites()[0]);
}

#[test]
fn a_relay_that_is_incomplete_or_not_between_devices_is_rejected() {
    let cases = [
        ("listen", RelayField::Listen),
        ("sender", RelayField::Sender),
        ("source", RelayField::Source),
        ("destination", RelayField::Destination),
    ];
    for (key, field) in cases {
        for address in ["", "2.0.0", "0.0.0.0", "239.1.1.1", "255.255.255.255"] {
            let mut relay = relay();
            relay[key] = json!(address);
            let error = error_of(json!({ "name": "A", "relay": relay }));
            assert_eq!(error, ProfileError::InvalidRelay { field }, "{address:?}");
        }
        let mut relay = relay();
        relay.as_object_mut().unwrap().remove(key);
        let profile = json!({ "name": "A", "relay": relay });
        assert!(serde_json::from_value::<ProfileInput>(profile).is_err());
    }
    for port in [0, -1, 65_536, i64::MAX] {
        let mut relay = relay();
        relay["destinationPort"] = json!(port);
        let field = RelayField::DestinationPort;
        let error = error_of(json!({ "name": "A", "relay": relay }));
        assert_eq!(error, ProfileError::InvalidRelay { field });
    }
    // Nothing in a profile can ask for a start.
    let mut relay = relay();
    relay["enabled"] = json!(true);
    let profile = json!({ "name": "A", "relay": relay });
    assert!(serde_json::from_value::<ProfileInput>(profile).is_err());
}
