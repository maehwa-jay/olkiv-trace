use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tauri::WebviewWindowBuilder;

use super::{TestApp, call};
use crate::capture::Sessions;
use crate::update::Updates;
use tauri::Manager;

fn source_file(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn read_json(path: &str) -> Value {
    serde_json::from_slice(&fs::read(source_file(path)).unwrap()).unwrap()
}

fn granted_commands() -> Vec<String> {
    let capability = read_json("capabilities/main.json");
    let permissions = capability["permissions"].as_array().unwrap();
    permissions
        .iter()
        .map(|permission| {
            // A string without a colon names a permission of this app. Permissions of a
            // plugin, such as `shell:allow-execute`, have a colon, and scoped ones are objects.
            let name = permission.as_str().expect("no scoped permission");
            assert!(!name.contains(':'), "{name} belongs to a plugin");
            let command = name.strip_prefix("allow-").expect("a single command");
            command.replace('-', "_")
        })
        .collect()
}

#[test]
fn capability_files_grant_no_shell_or_file_system_permission() {
    let files: Vec<_> = fs::read_dir(source_file("capabilities"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(
        files,
        ["main.json"],
        "every capability file is checked here"
    );

    let capability = read_json("capabilities/main.json");
    assert_eq!(capability["windows"], json!(["main"]));
    assert_eq!(capability.get("webviews"), None);
    assert_eq!(capability.get("remote"), None, "no web page gets access");

    let mut granted = granted_commands();
    granted.sort();
    assert_eq!(
        granted,
        [
            "ack_batch",
            "app_info",
            "apply_change",
            "apply_secondary",
            "cancel_scan",
            "change_state",
            "check_update",
            "compare_snapshots",
            "create_profile",
            "delete_profile",
            "delete_snapshot",
            "diagnose",
            "dismiss_recovery",
            "export_profiles",
            "export_recording",
            "forget_secondary",
            "generator_status",
            "import_profiles",
            "install_update",
            "list_nics",
            "list_profiles",
            "list_recordings",
            "list_snapshots",
            "lookup_route",
            "offer_ping",
            "offer_scan",
            "offer_tcp_check",
            "ping_report",
            "plan_change",
            "plan_generator",
            "plan_recovery",
            "plan_relay",
            "plan_secondary",
            "plan_secondary_removal",
            "port_owners",
            "preview_profile_import",
            "read_diagnosis",
            "read_neighbors",
            "read_routes",
            "restart_app",
            "reveal_folder",
            "reveal_recording",
            "save_comparison",
            "save_diagnosis",
            "save_update_settings",
            "scan_report",
            "secondary_state",
            "settings_info",
            "start_capture",
            "start_generator",
            "start_recording",
            "start_relay",
            "start_scan",
            "stop_capture",
            "stop_generator",
            "stop_recording",
            "stop_relay",
            "take_snapshot",
            "tcp_report",
            "update_profile",
            "update_settings",
        ]
    );

    let config = read_json("tauri.conf.json");
    // The updater is configured from Rust only: no permission of it is granted above, so
    // the page cannot reach it, and it asks one fixed address and needs a signed version.
    let plugins = config["plugins"].as_object().unwrap();
    assert_eq!(plugins.keys().collect::<Vec<_>>(), ["updater"]);
    let updater = plugins["updater"].as_object().unwrap();
    let mut keys: Vec<_> = updater.keys().collect();
    keys.sort();
    assert_eq!(keys, ["endpoints", "pubkey", "requireSignedVersion"]);
    assert_eq!(
        updater["endpoints"],
        json!(["https://trace.olkivlabs.io/updates/latest.json"])
    );
    assert_eq!(updater["requireSignedVersion"], json!(true));
    assert!(!updater["pubkey"].as_str().unwrap().is_empty());
    assert_eq!(config["app"].get("withGlobalTauri"), None);
    let security = config["app"]["security"].as_object().unwrap();
    let keys: Vec<_> = security.keys().collect();
    assert_eq!(keys, ["csp"], "no inline capability or asset protocol");

    // A plugin could also be linked without being granted.
    let lock = fs::read_to_string(source_file("../Cargo.lock")).unwrap();
    let linked: Vec<_> = lock
        .lines()
        .filter_map(|line| line.strip_prefix("name = \""))
        .filter(|name| name.starts_with("tauri-plugin-"))
        .collect();
    assert_eq!(
        linked,
        ["tauri-plugin-updater\""],
        "only the updater is linked"
    );
}

#[test]
fn the_content_policy_allows_only_bundled_files_and_ipc() {
    let config = read_json("tauri.conf.json");
    let csp = config["app"]["security"]["csp"].as_str().unwrap();
    let directives: Vec<_> = csp.split(';').map(str::trim).collect();
    assert_eq!(
        directives,
        [
            "default-src 'none'",
            "script-src 'self'",
            "style-src 'self'",
            "img-src 'self'",
            "connect-src ipc: http://ipc.localhost",
            "base-uri 'none'",
            "form-action 'none'",
        ]
    );
}

#[test]
fn granted_commands_exist_and_everything_else_is_refused() {
    let app = TestApp::new();
    // Three commands act without arguments: one would ask the product page, one would
    // start the test binary again, one would show a folder in Finder. Each is reached here
    // but refused before it acts. The last needs a folder with no existing folder above
    // it, which only a relative path has.
    let nowhere = TestApp::with_profiles(Path::new("no-such-folder-of-trace"));
    assert_eq!(
        nowhere.call("reveal_folder", json!({})).unwrap_err(),
        json!({"code": "RECORDING_NOT_FOUND"})
    );
    let updates = app.app.state::<Updates>();
    let checking = updates.begin().unwrap();
    let sessions = app.app.state::<Sessions>();
    sessions.hold("en0");
    for command in granted_commands() {
        if command == "reveal_folder" {
            continue;
        }
        // A missing argument is fine here: it shows that the command was reached.
        match app.call(&command, json!({})) {
            Err(Value::String(error)) => {
                assert!(error.starts_with("invalid args"), "{command}: {error}")
            }
            Err(error) if command == "check_update" => {
                assert_eq!(error, json!({"code": "ALREADY_RUNNING"}))
            }
            Err(error) if command == "restart_app" => {
                assert_eq!(error, json!({"code": "BUSY", "activity": "CHANGE"}))
            }
            _ => assert!(!["check_update", "restart_app"].contains(&command.as_str())),
        }
    }
    sessions.resume();
    drop(checking);
    for command in [
        "plugin:shell|execute",
        "plugin:shell|open",
        "plugin:fs|read_file",
        "plugin:fs|write_file",
        "plugin:event|listen",
        "plugin:webview|create_webview_window",
        "plugin:path|resolve_directory",
        "plugin:updater|check",
        "plugin:updater|download_and_install",
        "plugin:process|restart",
        "read_file",
    ] {
        let error = app.call(command, json!({})).unwrap_err();
        let error = error.as_str().unwrap();
        assert!(error.contains("not allowed"), "{command}: {error}");
    }
}

#[test]
fn another_window_may_call_nothing() {
    let app = TestApp::new();
    let other = WebviewWindowBuilder::new(&app.app, "other", Default::default())
        .build()
        .unwrap();
    for command in granted_commands() {
        let error = call(&other, &command, json!({})).unwrap_err();
        assert!(error.as_str().unwrap().contains("not allowed"), "{command}");
    }
}

#[test]
fn the_adapters_of_this_mac_are_listed() {
    let inventory = TestApp::new().call("list_nics", json!({})).unwrap();
    let adapters = inventory["adapters"].as_array().unwrap();
    let loopback = adapters.iter().find(|nic| nic["bsdName"] == "lo0").unwrap();
    assert_eq!(loopback["kind"], "VIRTUAL");
    assert_eq!(loopback["present"], true);
}

#[test]
fn the_routes_of_this_mac_are_read_and_looked_up() {
    let app = TestApp::new();
    let routes = app.call("read_routes", json!({})).unwrap();
    let loopback = json!({
        "destination": "127.0.0.0",
        "prefix": 8,
        "nextHop": { "kind": "DIRECT" },
        "interface": "lo0",
        "scoped": false,
        "cloned": false,
    });
    assert!(routes.as_array().unwrap().contains(&loopback));
    assert!(app.call("read_neighbors", json!({})).unwrap().is_array());

    let answer = app.call("lookup_route", json!({ "target": " 127.0.0.1 " }));
    let answer = answer.unwrap();
    assert_eq!(answer["target"], "127.0.0.1");
    assert_eq!(answer["state"], "ROUTED");
    assert_eq!(answer["source"], "127.0.0.1");
    assert_eq!(
        app.call("lookup_route", json!({ "target": "localhost" })),
        Err(json!({ "code": "INVALID_ADDRESS" }))
    );
}
