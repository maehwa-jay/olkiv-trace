//! Snapshots of this Mac through the IPC handler. They read and change nothing.

use std::fs;

use serde_json::{Value, json};
use trace_core::snapshot::SnapshotStore;

use super::{TempDir, TestApp};

fn take(app: &TestApp, name: &str) -> Result<Value, Value> {
    app.call("take_snapshot", json!({ "name": name }))
}

fn list(app: &TestApp) -> Value {
    app.call("list_snapshots", json!({})).unwrap()
}

#[test]
fn a_snapshot_is_taken_kept_compared_saved_and_deleted() {
    let dir = TempDir::new();
    let app = TestApp::with_profiles(&dir.0);
    let empty = json!({ "snapshots": [], "limit": 50, "damagedFile": null });
    assert_eq!(list(&app), empty);

    let first = take(&app, " 설치 전 ").unwrap();
    assert_eq!(
        (&first["id"], &first["name"]),
        (&json!(1), &json!("설치 전"))
    );

    // As after a restart. The first app of this test still holds its own folder.
    let next = TempDir::new();
    fs::copy(dir.0.join("snapshots.json"), next.0.join("snapshots.json")).unwrap();
    let (dir, app) = (&next, TestApp::with_profiles(&next.0));
    assert_eq!(list(&app)["snapshots"], json!([first]));
    let now = json!({ "before": 1, "after": null });
    let report = app.call("compare_snapshots", now.clone()).unwrap();
    assert_eq!(report["before"]["snapshot"], first);
    assert_eq!(report["after"]["snapshot"], Value::Null);
    assert!(report["after"]["takenUnixMillis"].as_u64() >= first["takenUnixMillis"].as_u64());
    let adapters = report["comparison"]["adapters"].as_array().unwrap();
    let loopback = adapters.iter().find(|one| one["interface"] == "lo0");
    let fields = loopback.unwrap()["fields"].as_array().unwrap();
    let address = json!({
        "field": "ADDRESS",
        "key": "127.0.0.1",
        "kind": "SAME",
        "before": ["127.0.0.1/8"],
        "after": ["127.0.0.1/8"],
    });
    assert!(fields.contains(&address), "{fields:?}");
    assert_eq!(report["comparison"]["routesKnown"], true);

    // The file holds exactly what was shown, and only the last comparison can be saved.
    let save =
        |id: &Value, name: &str| app.call("save_comparison", json!({ "id": id, "name": name }));
    assert_eq!(save(&report["id"], "before"), Ok(json!("before.json")));
    let text = fs::read_to_string(dir.0.join("recordings/before.json")).unwrap();
    let mut saved: Value = serde_json::from_str(&text).unwrap();
    let saved = saved.as_object_mut().unwrap();
    assert_eq!(
        saved.remove("format"),
        Some(json!("olkiv-trace-comparison"))
    );
    assert_eq!(saved.remove("schemaVersion"), Some(json!(1)));
    assert_eq!(
        saved.remove("app").unwrap()["version"],
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(json!(saved), report);
    assert_eq!(
        save(&report["id"], "../a"),
        Err(json!({ "code": "INVALID_NAME" }))
    );
    let newer = app.call("compare_snapshots", now).unwrap();
    let old = json!({ "code": "COMPARISON_NOT_FOUND" });
    assert_eq!(save(&report["id"], "a"), Err(old));
    assert_eq!(save(&newer["id"], "before"), Ok(json!("before-2.json")));

    let second = take(&app, "설치 후").unwrap();
    let both = json!({ "before": 2, "after": 1 });
    let report = app.call("compare_snapshots", both).unwrap();
    assert_eq!(report["before"]["snapshot"], second);
    assert_eq!(report["after"]["snapshot"], first);

    let delete = |id: u64| app.call("delete_snapshot", json!({ "id": id }));
    assert_eq!(delete(1), Ok(Value::Null));
    let gone = json!({ "code": "SNAPSHOT_NOT_FOUND", "id": 1 });
    assert_eq!(delete(1), Err(gone.clone()));
    for (before, after) in [(1, json!(2)), (2, json!(1)), (1, Value::Null)] {
        let args = json!({ "before": before, "after": after });
        assert_eq!(app.call("compare_snapshots", args), Err(gone.clone()));
    }
    assert_eq!(list(&app)["snapshots"], json!([second]));
    assert_eq!(app.writes(), 0, "nothing was written to macOS");
}

#[test]
fn refusals_have_typed_errors_and_save_nothing() {
    let dir = TempDir::new();
    let other_instance = SnapshotStore::open(&dir.0).unwrap();
    let app = TestApp::with_profiles(&dir.0);
    assert_eq!(take(&app, "A"), Err(json!({ "code": "STORE_IN_USE" })));
    drop(other_instance);
    let invalid = json!({ "code": "INVALID_SNAPSHOT_NAME" });
    assert_eq!(take(&app, " "), Err(invalid));
    let none = app.call("save_comparison", json!({ "id": 0, "name": "a" }));
    assert_eq!(none, Err(json!({ "code": "COMPARISON_NOT_FOUND" })));
    assert_eq!(list(&app)["snapshots"], json!([]));
    assert!(!dir.0.join("recordings").exists());
}

#[test]
fn a_damaged_file_is_kept_and_named_to_the_user() {
    let dir = TempDir::new();
    fs::write(dir.0.join("snapshots.json"), "{").unwrap();
    let app = TestApp::with_profiles(&dir.0);
    let damaged = list(&app)["damagedFile"].clone();
    take(&app, "New").unwrap();
    assert_eq!(fs::read_to_string(damaged.as_str().unwrap()).unwrap(), "{");
}
