use serde_json::{Value, json};
use trace_core::profile::ProfileStore;

use super::{TempDir, TestApp};

/// Exports the profiles and returns what is in the file.
fn exported(app: &TestApp, dir: &TempDir, ids: Value) -> String {
    let export = app
        .call("export_profiles", json!({ "ids": ids, "name": "site" }))
        .unwrap();
    let folder = dir.0.join("recordings");
    assert_eq!(export["folder"], folder.to_str().unwrap());
    assert_eq!(export["file"], "site.json");
    std::fs::read_to_string(folder.join("site.json")).unwrap()
}

#[test]
fn profiles_are_created_changed_exported_imported_and_deleted() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let empty = json!({ "profiles": [], "damagedFile": null });
    assert_eq!(app.call("list_profiles", json!({})), Ok(empty));

    let input = json!({ "name": "Stage", "ipv4": "10.20.30.40/8", "ports": [45127] });
    assert_eq!(
        app.call("create_profile", json!({ "input": input })),
        Ok(json!(1))
    );
    let input = json!({ "name": "Stage 2", "ipv4": "2.0.0.10/24", "cameraId": 7 });
    let update = json!({ "id": 1, "input": input });
    assert_eq!(app.call("update_profile", update), Ok(Value::Null));

    let document = exported(&app, &dir, json!([1]));
    assert_eq!(
        app.call("import_profiles", json!({ "document": document })),
        Ok(json!([2]))
    );
    assert_eq!(
        app.call("delete_profile", json!({ "id": 1 })),
        Ok(Value::Null)
    );

    let list = app.call("list_profiles", json!({})).unwrap();
    let expected = json!([{
        "id": 2,
        "profile": {
            "name": "Stage 2",
            "nic": null,
            "ipv4": "2.0.0.10/24",
            "target": null,
            "ports": [],
            "expectedRate": null,
            "cameraId": 7,
            "aliases": [],
        },
    }]);
    assert_eq!(list["profiles"], expected);
}

#[test]
fn invalid_profiles_and_stale_ids_have_typed_errors_and_change_nothing() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    for (input, reason) in [
        (json!({}), json!({ "code": "INVALID_NAME" })),
        (
            json!({ "name": "a", "ipv4": "10.0.0.1" }),
            json!({ "code": "INVALID_IPV4", "reason": { "code": "INVALID_PREFIX" } }),
        ),
        (
            json!({ "name": "a", "ports": [70000] }),
            json!({ "code": "INVALID_PORT", "port": 70000 }),
        ),
        (
            json!({ "name": "a", "cameraId": 256 }),
            json!({ "code": "INVALID_CAMERA_ID" }),
        ),
    ] {
        assert_eq!(
            app.call("create_profile", json!({ "input": input })),
            Err(json!({ "code": "INVALID_PROFILE", "reason": reason }))
        );
    }

    let not_found = json!({ "code": "PROFILE_NOT_FOUND", "id": 9 });
    for (command, args) in [
        (
            "update_profile",
            json!({ "id": 9, "input": { "name": "a" } }),
        ),
        ("delete_profile", json!({ "id": 9 })),
        ("export_profiles", json!({ "ids": [9], "name": "a" })),
    ] {
        assert_eq!(app.call(command, args), Err(not_found.clone()), "{command}");
    }

    assert_eq!(
        app.call("import_profiles", json!({ "document": "{}" })),
        Err(json!({ "code": "IMPORT_REJECTED", "reason": { "code": "MALFORMED" } }))
    );
    let list = app.call("list_profiles", json!({})).unwrap();
    assert_eq!(list["profiles"], json!([]));
    // A refused export leaves no file.
    assert!(!dir.0.join("recordings").exists());
}

#[test]
fn three_profiles_go_to_a_file_and_into_another_app() {
    let sites = json!([
        { "name": "로봇암 A", "ipv4": "2.0.0.10/24", "ports": [40000, 1], "expectedRate": 59.94 },
        { "name": "Studio B", "ipv4": "10.20.30.40/8", "ports": [65535], "cameraId": 255 },
        { "name": "Relay", "relay": {
            "listen": "192.168.1.77", "sender": "192.168.1.3", "source": "2.0.0.53",
            "destination": "2.0.0.5", "destinationPort": 20000,
        } },
    ]);
    let (source_dir, target_dir) = (TempDir::new(), TempDir::new());
    let source = TestApp::with_profiles(&source_dir.0);
    for input in sites.as_array().unwrap() {
        source
            .call("create_profile", json!({ "input": input }))
            .unwrap();
    }
    let document = exported(&source, &source_dir, json!([1, 2, 3]));

    let target = TestApp::with_profiles(&target_dir.0);
    let own = json!({ "name": "Studio B" });
    target
        .call("create_profile", json!({ "input": own }))
        .unwrap();
    let profiles =
        |app: &TestApp| app.call("list_profiles", json!({})).unwrap()["profiles"].clone();
    let before = profiles(&target);
    let args = json!({ "document": document });
    let preview = target.call("preview_profile_import", args.clone()).unwrap();
    assert_eq!(profiles(&target), before, "a preview saves nothing");
    let same_name: Vec<_> = (0..3).map(|at| preview[at]["nameSaved"].clone()).collect();
    assert_eq!(same_name, [false, true, false]);

    assert_eq!(target.call("import_profiles", args), Ok(json!([2, 3, 4])));
    let (sent, received) = (profiles(&source), profiles(&target));
    assert_eq!(received[0], before[0], "the existing profile stays");
    for at in 0..3 {
        assert_eq!(received[at + 1]["profile"], sent[at]["profile"]);
        assert_eq!(preview[at]["profile"], sent[at]["profile"]);
    }
    // Nothing was started or written by an import.
    assert!(!target_dir.0.join("recordings").exists());
}

#[test]
fn an_export_stays_in_its_folder_and_replaces_no_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let input = json!({ "name": "A" });
    app.call("create_profile", json!({ "input": input }))
        .unwrap();
    for name in ["", "../a", "/tmp/a", "a/b", ".a", "a:b"] {
        assert_eq!(
            app.call("export_profiles", json!({ "ids": [1], "name": name })),
            Err(json!({ "code": "INVALID_NAME" })),
            "{name:?}"
        );
    }
    let files =
        || ["a", "b"].map(|name| app.call("export_profiles", json!({ "ids": [1], "name": name })));
    let first = files().map(|file| file.unwrap()["file"].clone());
    assert_eq!(first, ["a.json", "b.json"]);
    let second = files().map(|file| file.unwrap()["file"].clone());
    assert!(!first.contains(&second[0]) && !first.contains(&second[1]));
    let list = app.call("list_recordings", json!({})).unwrap();
    assert_eq!(list["files"].as_array().unwrap().len(), 4);
    let file = dir.0.join("recordings/a.json");
    let mode = std::fs::metadata(file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_store_in_use_is_reported_and_opened_once_it_is_free() {
    let dir = TempDir::new();
    let other_instance = ProfileStore::open(&dir.0).unwrap();

    let app = TestApp::with_profiles(&dir.0);
    let in_use = json!({ "code": "STORE_IN_USE" });
    assert_eq!(app.call("list_profiles", json!({})), Err(in_use));
    drop(other_instance);
    assert!(app.call("list_profiles", json!({})).is_ok());
}

#[test]
fn a_damaged_file_is_named_to_the_user() {
    let dir = TempDir::new();
    std::fs::write(dir.0.join("profiles.json"), "{").unwrap();
    let app = TestApp::with_profiles(&dir.0);
    let list = app.call("list_profiles", json!({})).unwrap();
    let damaged = list["damagedFile"].as_str().unwrap();
    assert_eq!(std::fs::read_to_string(damaged).unwrap(), "{");
}
