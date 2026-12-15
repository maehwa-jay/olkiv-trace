//! Thin desktop shell: typed commands over the workspace crates.

use trace_core::AppInfo;

/// The UI calls this once it has mounted, so the log line marks a working window.
#[tauri::command]
fn app_info() -> AppInfo {
    eprintln!("[trace] ui ready");
    AppInfo::current()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("failed to run OLKIV TRACE");
}
