//! Asks the product page whether a newer version exists, and installs it when the user says
//! so. Nothing here runs on its own: the UI calls `check_update` at launch and once a day
//! only while the user leaves automatic checks on, and it installs or restarts only when the
//! user presses the button.
//!
//! The request is a plain GET of a fixed address. Its user agent names the updater plugin,
//! not this app, and nothing about the Mac or the network is sent; the server sees the
//! address it comes from (`scripts/update-check.py` prints the headers). The package is installed only if its signature
//! matches the public key in `tauri.conf.json` and was made for the version announced.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_updater::{Error as PluginError, Update, UpdaterExt};

use crate::capture::{Activity, Sessions};

const SETTINGS_FILE: &str = "update-settings.json";
/// A check is a few hundred bytes. A site without internet should not wait for it.
const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
/// The package is about 10 MB, which takes long only on a very slow line.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(900);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    /// Checks at launch and once a day. On until the user turns it off.
    pub auto_check: bool,
    /// Whether the user has seen the note that the app checks for updates.
    pub intro_seen: bool,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            intro_seen: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum UpdateCheck {
    Current {
        current: String,
    },
    Available {
        current: String,
        version: String,
        /// What changed, as written in the release.
        notes: Option<String>,
        /// RFC 3339.
        date: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub received: u64,
    /// `None` when the server does not say.
    pub total: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum UpdateError {
    /// No connection to the server, for example on a site network without internet.
    Offline { detail: String },
    /// The server answered, but not with a usable release.
    Server { detail: String },
    /// The package is not signed with our key, or not for the version announced. Nothing
    /// was installed.
    BadSignature { detail: String },
    /// Installing or restarting would end this work.
    Busy { activity: Activity },
    /// There is no checked update to install.
    NothingToInstall,
    /// Another check or installation runs.
    AlreadyRunning,
    /// The package was valid but could not replace the app. The old app is still in place.
    InstallFailed { detail: String },
    /// The settings could not be saved.
    SettingsUnavailable { detail: String },
}

impl From<PluginError> for UpdateError {
    fn from(error: PluginError) -> Self {
        let detail = error.to_string();
        match error {
            PluginError::Reqwest(_) | PluginError::Network(_) | PluginError::Http(_) => {
                Self::Offline { detail }
            }
            PluginError::Minisign(_)
            | PluginError::Base64(_)
            | PluginError::SignatureUtf8(_)
            | PluginError::SignedVersionMismatch { .. }
            | PluginError::MissingSignedVersion => Self::BadSignature { detail },
            PluginError::ReleaseNotFound
            | PluginError::Serialization(_)
            | PluginError::Semver(_)
            | PluginError::UrlParse(_)
            | PluginError::TargetNotFound(_)
            | PluginError::TargetsNotFound(_)
            | PluginError::InvalidUpdaterFormat => Self::Server { detail },
            _ => Self::InstallFailed { detail },
        }
    }
}

/// One per app.
pub struct Updates {
    dir: PathBuf,
    /// The last update found, until it is installed.
    found: Mutex<Option<Update>>,
    /// The version installed, which takes effect at the next start.
    installed: Mutex<Option<String>>,
    working: AtomicBool,
}

/// Cleared when the work ends, also by an early return.
pub(crate) struct Working<'a>(&'a AtomicBool);

impl Drop for Working<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Updates {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            found: Mutex::default(),
            installed: Mutex::default(),
            working: AtomicBool::new(false),
        }
    }

    /// The defaults when the file is missing or unreadable.
    pub fn settings(&self) -> UpdateSettings {
        fs::read(self.dir.join(SETTINGS_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, settings: UpdateSettings) -> Result<UpdateSettings, UpdateError> {
        let unavailable = |error: std::io::Error| UpdateError::SettingsUnavailable {
            detail: error.to_string(),
        };
        fs::create_dir_all(&self.dir).map_err(unavailable)?;
        let path = self.dir.join(SETTINGS_FILE);
        let temporary = path.with_extension("json.tmp");
        let text = serde_json::to_vec_pretty(&settings).expect("plain fields serialize");
        fs::write(&temporary, text).map_err(unavailable)?;
        fs::rename(&temporary, &path).map_err(unavailable)?;
        Ok(settings)
    }

    pub(crate) fn begin(&self) -> Result<Working<'_>, UpdateError> {
        match self.working.swap(true, Ordering::SeqCst) {
            true => Err(UpdateError::AlreadyRunning),
            false => Ok(Working(&self.working)),
        }
    }

    fn found(&self) -> MutexGuard<'_, Option<Update>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn installed(&self) -> MutexGuard<'_, Option<String>> {
        self.installed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn idle(sessions: &Sessions) -> Result<(), UpdateError> {
    match sessions.activity() {
        Some(activity) => Err(UpdateError::Busy { activity }),
        None => Ok(()),
    }
}

fn updater<R: Runtime>(app: &AppHandle<R>) -> Result<tauri_plugin_updater::Updater, UpdateError> {
    #[allow(unused_mut)]
    let mut builder = app.updater_builder().timeout(CHECK_TIMEOUT);
    // Only `scripts/update-check.py` sets these, and only debug builds read them, so that
    // a check can use a server and a key of its own on 127.0.0.1.
    #[cfg(debug_assertions)]
    {
        if let Some(endpoint) = std::env::var_os("OLKIV_TRACE_UPDATE_ENDPOINT") {
            let endpoint = endpoint
                .to_string_lossy()
                .parse()
                .map_err(PluginError::from)?;
            builder = builder.endpoints(vec![endpoint])?;
        }
        if let Some(key) = std::env::var_os("OLKIV_TRACE_UPDATE_PUBKEY") {
            builder = builder.pubkey(key.to_string_lossy());
        }
    }
    Ok(builder.build()?)
}

#[tauri::command]
pub fn update_settings(updates: State<'_, Updates>) -> UpdateSettings {
    updates.settings()
}

#[tauri::command]
pub fn save_update_settings(
    updates: State<'_, Updates>,
    settings: UpdateSettings,
) -> Result<UpdateSettings, UpdateError> {
    updates.save(settings)
}

/// One request to the product page. Remembers what it found for `install_update`.
#[tauri::command]
pub async fn check_update<R: Runtime>(
    app: AppHandle<R>,
    updates: State<'_, Updates>,
) -> Result<UpdateCheck, UpdateError> {
    let _working = updates.begin()?;
    let current = app.package_info().version.to_string();
    let checked = async { updater(&app)?.check().await.map_err(UpdateError::from) };
    // The UI keeps a failed automatic check off the screen; the log keeps why.
    let found = checked.await.inspect_err(|error| {
        eprintln!("[trace] update check failed: {error:?}");
    })?;
    let Some(update) = found else {
        *updates.found() = None;
        return Ok(UpdateCheck::Current { current });
    };
    let check = UpdateCheck::Available {
        current,
        version: update.version.clone(),
        notes: update.body.clone(),
        date: update.raw_json["pub_date"].as_str().map(String::from),
    };
    *updates.found() = Some(update);
    Ok(check)
}

/// Downloads and verifies the update found by the last check, then replaces the bundle.
/// The new version runs after `restart_app`. Resolves with that version.
#[tauri::command]
pub async fn install_update(
    updates: State<'_, Updates>,
    sessions: State<'_, Sessions>,
    on_progress: Channel<UpdateProgress>,
) -> Result<String, UpdateError> {
    if let Some(version) = updates.installed().clone() {
        return Ok(version);
    }
    idle(&sessions)?;
    let _working = updates.begin()?;
    let Some(mut update) = updates.found().clone() else {
        return Err(UpdateError::NothingToInstall);
    };
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let mut received = 0;
    let bytes = update
        .download(
            |chunk, total| {
                received += chunk as u64;
                let _ = on_progress.send(UpdateProgress { received, total });
            },
            || {},
        )
        .await
        .inspect_err(|error| eprintln!("[trace] update download failed: {error}"))?;
    // A capture may have started during the download.
    idle(&sessions)?;
    update
        .install(bytes)
        .inspect_err(|error| eprintln!("[trace] update install failed: {error}"))?;
    *updates.found() = None;
    *updates.installed() = Some(update.version.clone());
    eprintln!("[trace] update {} installed", update.version);
    Ok(update.version)
}

/// Starts the app again, which runs the installed version. Refuses while work runs.
#[tauri::command]
pub fn restart_app<R: Runtime>(
    app: AppHandle<R>,
    sessions: State<'_, Sessions>,
) -> Result<(), UpdateError> {
    idle(&sessions)?;
    eprintln!("[trace] restarting");
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_to_automatic_checks_and_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("trace-update-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let updates = Updates::new(dir.clone());
        assert_eq!(updates.settings(), UpdateSettings::default());
        assert!(updates.settings().auto_check);

        let off = UpdateSettings {
            auto_check: false,
            intro_seen: true,
        };
        assert_eq!(updates.save(off), Ok(off));
        assert_eq!(Updates::new(dir.clone()).settings(), off);

        fs::write(dir.join(SETTINGS_FILE), b"{broken").unwrap();
        assert_eq!(updates.settings(), UpdateSettings::default());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_one_check_or_installation_runs_at_a_time() {
        let updates = Updates::new(std::env::temp_dir());
        let first = updates.begin().unwrap();
        assert_eq!(updates.begin().err(), Some(UpdateError::AlreadyRunning));
        drop(first);
        assert!(updates.begin().is_ok());
    }

    #[test]
    fn failures_of_the_plugin_get_codes_the_ui_can_explain() {
        let code = |error: PluginError| match UpdateError::from(error) {
            UpdateError::Offline { .. } => "OFFLINE",
            UpdateError::Server { .. } => "SERVER",
            UpdateError::BadSignature { .. } => "BAD_SIGNATURE",
            _ => "OTHER",
        };
        assert_eq!(code(PluginError::Network("timed out".into())), "OFFLINE");
        assert_eq!(code(PluginError::ReleaseNotFound), "SERVER");
        assert_eq!(code(PluginError::MissingSignedVersion), "BAD_SIGNATURE");
        let mismatch = PluginError::SignedVersionMismatch {
            signed: "0.4.0".into(),
            announced: "0.4.1".into(),
        };
        assert_eq!(code(mismatch), "BAD_SIGNATURE");
        assert_eq!(code(PluginError::UnsupportedOs), "OTHER");
    }

    #[test]
    fn errors_serialize_with_a_code() {
        let busy = UpdateError::Busy {
            activity: Activity::Signal,
        };
        assert_eq!(
            serde_json::to_string(&busy).unwrap(),
            r#"{"code":"BUSY","activity":"SIGNAL"}"#
        );
        let check = UpdateCheck::Current {
            current: "0.4.0".into(),
        };
        assert_eq!(
            serde_json::to_string(&check).unwrap(),
            r#"{"state":"CURRENT","current":"0.4.0"}"#
        );
    }
}
