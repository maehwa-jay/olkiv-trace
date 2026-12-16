/// Listing the commands makes each one require an explicit capability grant.
const COMMANDS: [&str; 40] = [
    "app_info",
    "list_nics",
    "read_routes",
    "read_neighbors",
    "lookup_route",
    "list_profiles",
    "create_profile",
    "update_profile",
    "delete_profile",
    "export_profiles",
    "preview_profile_import",
    "import_profiles",
    "start_capture",
    "ack_batch",
    "stop_capture",
    "port_owners",
    "plan_relay",
    "start_relay",
    "stop_relay",
    "start_recording",
    "stop_recording",
    "list_recordings",
    "export_recording",
    "reveal_recording",
    "offer_scan",
    "start_scan",
    "scan_report",
    "cancel_scan",
    "change_state",
    "plan_change",
    "plan_recovery",
    "apply_change",
    "dismiss_recovery",
    "secondary_state",
    "plan_secondary",
    "plan_secondary_removal",
    "apply_secondary",
    "forget_secondary",
    "diagnose",
    "save_diagnosis",
];

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to run the Tauri build script");
}
