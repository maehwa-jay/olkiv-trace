//! Thin desktop shell: typed commands over the workspace crates.

mod capture;
mod commands;
#[cfg(debug_assertions)]
mod loopback_check;
#[cfg(test)]
mod tests;

use tauri::webview::PageLoadEvent;
use tauri::{Builder, Context, Manager, RunEvent, Runtime};

use capture::Sessions;
use commands::{Profiles, Scans};

/// Everything except the profile directory, which tests replace.
fn with_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        .manage(Sessions::default())
        .manage(Scans::default())
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::list_nics,
            commands::list_profiles,
            commands::create_profile,
            commands::update_profile,
            commands::delete_profile,
            commands::export_profiles,
            commands::import_profiles,
            commands::start_capture,
            commands::ack_batch,
            commands::stop_capture,
            commands::offer_scan,
            commands::start_scan,
            commands::scan_report,
            commands::cancel_scan,
        ])
        .on_page_load(|webview, page| {
            // A reloaded page does not know the sessions and the scan of the old one, so it
            // could never stop them.
            if page.event() == PageLoadEvent::Started {
                webview.state::<Sessions>().stop_all();
                webview.state::<Scans>().cancel();
            }
        })
}

/// The macro may be expanded only once in a binary.
fn context<R: Runtime>() -> Context<R> {
    tauri::generate_context!()
}

fn main() {
    let builder = with_commands(Builder::default());
    #[cfg(debug_assertions)]
    let builder = loopback_check::attach(builder);
    builder
        .setup(|app| {
            app.manage(Profiles::new(app.path().app_data_dir()?));
            Ok(())
        })
        .build(context())
        .expect("failed to start OLKIV TRACE")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Sessions>().stop_all();
                app.state::<Scans>().cancel();
            }
        });
}
