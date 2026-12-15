//! Pure contracts and logic shared by every OLKIV TRACE crate.
//!
//! Nothing here may open a socket, read OS network state or write a file.

pub mod freed;
pub mod metrics;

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
