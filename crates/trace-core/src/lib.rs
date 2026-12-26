//! Pure contracts and logic shared by every OLKIV TRACE crate.
//!
//! Nothing here may open a socket, read or change OS network state, or run a program.
//! Only `storage` touches files, in the directory its caller names.

// No FFI either, so this crate cannot reach an OS API behind the dependency list.
#![forbid(unsafe_code)]

pub mod diagnosis;
pub mod events;
pub mod freed;
pub mod ipv4;
pub mod metrics;
pub mod profile;
pub mod scan;
pub mod signal;
pub mod snapshot;
pub mod storage;

use serde::Serialize;

/// Identity of the running build. Mirrored in `src/lib/contracts.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
}

impl AppInfo {
    /// Values are fixed at compile time, so they describe the binary, not the host.
    pub const fn current() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_serializes_to_the_typescript_contract() {
        let info = AppInfo {
            version: "1.2.3",
            os: "macos",
            arch: "aarch64",
        };
        assert_eq!(
            serde_json::to_string(&info).unwrap(),
            r#"{"version":"1.2.3","os":"macos","arch":"aarch64"}"#
        );
    }
}
