//! Direct UDP and libpcap capture providers, sessions and recording.

pub mod session;
pub mod udp;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum CaptureError {
    /// Receiving multicast needs a group join, which this provider does not do.
    MulticastUnsupported,
    InterfaceNotFound {
        name: String,
    },
    BindFailed {
        reason: BindFailure,
        os_error: Option<i32>,
    },
    /// The socket could not be set up, or failed while receiving.
    SocketFailed {
        os_error: Option<i32>,
    },
    /// The capture thread could not start, or ended unexpectedly.
    WorkerFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BindFailure {
    /// Another socket already receives on this port.
    AddressInUse,
    /// No interface on this Mac has the address.
    AddressNotAvailable,
    PermissionDenied,
    Other,
}
