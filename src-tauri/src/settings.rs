//! What the settings screen shows about this Mac and the app's folders. Reads only: it
//! opens no device, creates no folder and changes no permission.

use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSProcessInfo, NSString, NSURL};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use trace_capture::folder::{Folder, RecordingError};

/// The device that libpcap opens first for a passive capture.
pub const CAPTURE_DEVICE: &str = "/dev/bpf0";

/// Whether this user may open the capture device, as macOS answers without opening it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CaptureAccess {
    Granted,
    Denied,
    /// The device is missing, or macOS gave another answer.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInfo {
    /// Profiles, snapshots, update settings and the recordings folder are in it.
    pub data_folder: String,
    pub recordings_folder: String,
    /// Whether the recordings folder exists yet. It is made by the first saved file.
    pub recordings_folder_exists: bool,
    /// As macOS describes itself, for example "Version 26.5 (Build 25F71)".
    pub os_version: String,
    pub passive_capture: CaptureAccess,
}

/// Asks with `access(2)`, which checks the permission of the real user and opens nothing,
/// so no capture device is taken from another program.
pub fn capture_access(device: &Path) -> CaptureAccess {
    let Ok(path) = CString::new(device.as_os_str().as_bytes()) else {
        return CaptureAccess::Unknown;
    };
    // SAFETY: `path` is a valid C string that lives for the call.
    if unsafe { libc::access(path.as_ptr(), libc::R_OK | libc::W_OK) } == 0 {
        return CaptureAccess::Granted;
    }
    match io::Error::last_os_error().raw_os_error() {
        Some(libc::EACCES | libc::EPERM) => CaptureAccess::Denied,
        _ => CaptureAccess::Unknown,
    }
}

/// The folder itself, or the nearest folder above it that exists. Nothing is created.
pub fn existing_folder(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .find(|path| path.is_dir())
        .map(Path::to_owned)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[tauri::command(async)]
pub fn settings_info(folder: State<'_, Folder>) -> SettingsInfo {
    let recordings = folder.path();
    let data = recordings.parent().unwrap_or(recordings);
    SettingsInfo {
        data_folder: text(data),
        recordings_folder: text(recordings),
        recordings_folder_exists: recordings.is_dir(),
        os_version: NSProcessInfo::processInfo()
            .operatingSystemVersionString()
            .to_string(),
        passive_capture: capture_access(Path::new(CAPTURE_DEVICE)),
    }
}

/// Selects the recordings folder in Finder, or the nearest folder above it while it does
/// not exist yet. Nothing is opened or created.
#[tauri::command(async)]
pub fn reveal_folder<R: Runtime>(
    app: AppHandle<R>,
    folder: State<'_, Folder>,
) -> Result<(), RecordingError> {
    let path = existing_folder(folder.path()).ok_or(RecordingError::RecordingNotFound)?;
    let path = text(&path);
    // This fails only while the app quits.
    let _ = app.run_on_main_thread(move || {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path));
        NSWorkspace::sharedWorkspace()
            .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("trace-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn access_is_read_from_the_permissions() {
        let dir = temporary("access");
        let file = dir.join("device");
        fs::write(&file, b"").unwrap();
        assert_eq!(capture_access(&file), CaptureAccess::Granted);

        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o400)).unwrap();
        assert_eq!(
            capture_access(&file),
            CaptureAccess::Denied,
            "read only is not enough"
        );
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(capture_access(&file), CaptureAccess::Denied);

        assert_eq!(capture_access(&dir.join("missing")), CaptureAccess::Unknown);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_capture_device_is_not_opened() {
        // On this Mac /dev/bpf* belongs to root. Opening it would take one of the few
        // devices; `access(2)` does not, so the answer is the same every time.
        let first = capture_access(Path::new(CAPTURE_DEVICE));
        for _ in 0..300 {
            assert_eq!(capture_access(Path::new(CAPTURE_DEVICE)), first);
        }
        let source = include_str!("settings.rs");
        let code = &source[..source.find("#[cfg(test)]").unwrap()];
        for opener in ["File::open", "OpenOptions", "libc::open", "fs::read"] {
            assert!(!code.contains(opener), "{opener} is not used");
        }
    }

    #[test]
    fn a_missing_folder_is_shown_by_the_folder_above_and_not_created() {
        let dir = temporary("folder");
        let recordings = dir.join("recordings");
        assert_eq!(existing_folder(&recordings), Some(dir.clone()));
        assert!(!recordings.exists(), "nothing was created");
        fs::create_dir(&recordings).unwrap();
        assert_eq!(existing_folder(&recordings), Some(recordings.clone()));
        fs::remove_dir_all(dir).unwrap();
    }
}
