//! Direct UDP and libpcap capture providers, sessions, recording, the UDP relay and the test generator.

pub mod export;
pub mod filter;
pub mod folder;
pub mod frame;
pub mod generator;
pub mod pcap;
pub mod record;
pub mod relay;
pub mod session;
pub mod udp;

use serde::{Serialize, Serializer};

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
    /// Passive capture needs read access to `/dev/bpf*`, which macOS gives only to root
    /// by default. Direct UDP works without it.
    PermissionDenied,
    InterfaceDown {
        name: String,
    },
    /// The filter has a word that is neither a keyword nor a number. libpcap would look
    /// it up as a name, possibly over the network.
    FilterNameNotAllowed {
        word: String,
    },
    /// `detail` is the text from libpcap, here and below.
    FilterInvalid {
        detail: String,
    },
    /// `link_type` is the libpcap `DLT_` value.
    UnsupportedLinkType {
        link_type: i32,
    },
    PcapFailed {
        detail: String,
    },
    /// `os_error` is `None` when the path is not a regular file.
    FileUnreadable {
        os_error: Option<i32>,
    },
    /// Not a capture file, or damaged from here on.
    FileInvalid {
        detail: String,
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

fn as_hex<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    let hex: String = bytes.iter().map(|byte| format!("{byte:02X}")).collect();
    serializer.serialize_str(&hex)
}
