//! Thin desktop shell: typed commands over the workspace crates.

mod awake;
mod capture;
mod change;
mod commands;
#[cfg(debug_assertions)]
mod loopback_check;
mod settings;
mod snapshots;
#[cfg(test)]
mod tests;
mod update;

use tauri::webview::PageLoadEvent;
use tauri::{Builder, Context, Manager, RunEvent, Runtime};

use capture::Sessions;
use change::Changes;
use commands::{Generators, Profiles, Relays, Scans};
use snapshots::Snapshots;
use trace_capture::folder::Folder;
use trace_capture::relay::MacGate;
use trace_net::system::MacSystem;
use update::Updates;

/// Everything except the captures, the folders, the rules for relays and the generator, and
/// the access to the OS settings, which tests set up on their own.
fn with_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        .manage(Scans::default())
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::list_nics,
            snapshots::list_snapshots,
            snapshots::take_snapshot,
            snapshots::delete_snapshot,
            snapshots::compare_snapshots,
            snapshots::save_comparison,
            commands::read_routes,
            commands::read_neighbors,
            commands::lookup_route,
            commands::list_profiles,
            commands::create_profile,
            commands::update_profile,
            commands::delete_profile,
            commands::export_profiles,
            commands::preview_profile_import,
            commands::import_profiles,
            commands::start_capture,
            commands::ack_batch,
            commands::stop_capture,
            commands::port_owners,
            commands::plan_relay,
            commands::start_relay,
            commands::stop_relay,
            commands::plan_generator,
            commands::start_generator,
            commands::stop_generator,
            commands::generator_status,
            commands::start_recording,
            commands::stop_recording,
            commands::list_recordings,
            commands::export_recording,
            commands::reveal_recording,
            commands::offer_scan,
            commands::offer_ping,
            commands::offer_tcp_check,
            commands::start_scan,
            commands::scan_report,
            commands::ping_report,
            commands::tcp_report,
            commands::cancel_scan,
            commands::diagnose,
            commands::save_diagnosis,
            commands::read_diagnosis,
            change::change_state,
            change::plan_change,
            change::plan_recovery,
            change::apply_change,
            change::dismiss_recovery,
            change::secondary_state,
            change::plan_secondary,
            change::plan_secondary_removal,
            change::apply_secondary,
            change::forget_secondary,
            update::update_settings,
            update::save_update_settings,
            update::check_update,
            update::install_update,
            update::restart_app,
            settings::settings_info,
            settings::reveal_folder,
        ])
        .on_page_load(|webview, page| {
            // A reloaded page does not know the sessions, the generator and the scan of the
            // old one, so it could never stop them.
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let sessions = Sessions::default();
            app.manage(sessions.clone());
            app.manage(Relays::new(MacGate::default()));
            app.manage(Generators::new(MacGate::default()));
            app.manage(Profiles::new(dir.clone()));
            app.manage(Snapshots::new(dir.clone()));
            app.manage(Updates::new(dir.clone()));
            app.manage(Folder::new(dir.join("recordings")));
            app.manage(Changes::new(
                dir,
                || Box::new(MacSystem::default()),
                sessions,
            ));
            Ok(())
        })
        .build(context())
        .expect("failed to start OLKIV TRACE")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Sessions>().stop_all();
                app.state::<Scans>().cancel();
                eprintln!("[trace] stopped");
            }
        });
}
