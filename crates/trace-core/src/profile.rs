//! Field profiles: what an engineer intends to use at a site.
//!
//! A profile is only a record. Saving or loading one never changes the OS, and nothing
//! in it is filled in by default.

mod store;

use std::collections::BTreeSet;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

use crate::ipv4::{CidrError, Ipv4Cidr, is_unicast};
use crate::metrics::MetricsConfig;

pub use store::{
    ImportCandidate, ImportError, MAX_IMPORT_BYTES, ProfileStore, StoreError, StoredProfile,
};

pub const MAX_PORTS: usize = 64;
pub const MAX_ALIASES: usize = 256;
const MAX_TEXT_CHARS: usize = 64;

/// A validated profile. Its JSON form is also valid [`ProfileInput`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub nic: Option<NicRef>,
    /// Address the engineer wants on the adapter, not the one it has.
    pub ipv4: Option<Ipv4Cidr>,
    pub target: Option<Ipv4Addr>,
    /// UDP ports to listen on.
    pub ports: Vec<u16>,
    /// Packets per second.
    pub expected_rate: Option<f64>,
    pub camera_id: Option<u8>,
    pub aliases: Vec<Alias>,
    /// Left out when not set, so that such a profile has the form it had before relays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<RelaySettings>,
}

/// Addresses for a relay. They are a record like the rest of a profile: the path is
/// checked and confirmed each time before a relay starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelaySettings {
    /// Address of this Mac that the capture receives on.
    pub listen: Ipv4Addr,
    /// The only address whose datagrams are handed on.
    pub sender: Ipv4Addr,
    /// Address of this Mac to send from.
    pub source: Ipv4Addr,
    pub destination: Ipv4Addr,
    pub destination_port: u16,
}

/// The adapter a profile was made for. Adapters without a fingerprint cannot be
/// referenced, because no other value identifies them reliably.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NicRef {
    pub fingerprint: String,
    /// Shown while the adapter is absent. Never used to find it.
    pub label: String,
}

/// A name for a device address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alias {
    pub address: Ipv4Addr,
    pub name: String,
}

/// A profile as typed by a user or read from a file, before validation.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ProfileInput {
    pub name: String,
    pub nic: Option<NicRef>,
    pub ipv4: Option<String>,
    pub target: Option<String>,
    pub ports: Vec<i64>,
    pub expected_rate: Option<f64>,
    pub camera_id: Option<i64>,
    pub aliases: Vec<AliasInput>,
    pub relay: Option<RelayInput>,
}

/// A relay is saved whole or not at all.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelayInput {
    pub listen: String,
    pub sender: String,
    pub source: String,
    pub destination: String,
    pub destination_port: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AliasInput {
    pub address: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProfileError {
    /// Names are 1 to 64 characters without control characters.
    InvalidName,
    InvalidNic,
    InvalidIpv4 {
        reason: CidrError,
    },
    InvalidTarget,
    InvalidPort {
        port: i64,
    },
    DuplicatePort {
        port: u16,
    },
    TooManyPorts,
    InvalidExpectedRate,
    InvalidCameraId,
    InvalidAlias {
        index: usize,
    },
    DuplicateAlias {
        index: usize,
    },
    TooManyAliases,
    InvalidRelay {
        field: RelayField,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RelayField {
    Listen,
    Sender,
    Source,
    Destination,
    DestinationPort,
}

impl ProfileInput {
    pub fn validate(self) -> Result<Profile, ProfileError> {
        let expected_rate = self.expected_rate;
        MetricsConfig::new(expected_rate, MetricsConfig::DEFAULT_WINDOW, None)
            .map_err(|_| ProfileError::InvalidExpectedRate)?;

        Ok(Profile {
            name: text(&self.name).ok_or(ProfileError::InvalidName)?,
            nic: self
                .nic
                .map(|nic| nic_ref(&nic).ok_or(ProfileError::InvalidNic))
                .transpose()?,
            ipv4: self
                .ipv4
                .map(|cidr| Ipv4Cidr::parse_host(&cidr))
                .transpose()
                .map_err(|reason| ProfileError::InvalidIpv4 { reason })?,
            target: self
                .target
                .map(|target| device_address(&target).ok_or(ProfileError::InvalidTarget))
                .transpose()?,
            ports: ports(&self.ports)?,
            expected_rate,
            camera_id: self
                .camera_id
                .map(|id| u8::try_from(id).map_err(|_| ProfileError::InvalidCameraId))
                .transpose()?,
            aliases: aliases(&self.aliases)?,
            relay: self.relay.as_ref().map(relay).transpose()?,
        })
    }
}

fn nic_ref(input: &NicRef) -> Option<NicRef> {
    Some(NicRef {
        fingerprint: text(&input.fingerprint)?,
        label: text(&input.label)?,
    })
}

fn relay(input: &RelayInput) -> Result<RelaySettings, ProfileError> {
    let invalid = |field| ProfileError::InvalidRelay { field };
    let address = |text: &str, field| device_address(text).ok_or(invalid(field));
    Ok(RelaySettings {
        listen: address(&input.listen, RelayField::Listen)?,
        sender: address(&input.sender, RelayField::Sender)?,
        source: address(&input.source, RelayField::Source)?,
        destination: address(&input.destination, RelayField::Destination)?,
        destination_port: u16::try_from(input.destination_port)
            .ok()
            .filter(|port| *port != 0)
            .ok_or(invalid(RelayField::DestinationPort))?,
    })
}

fn ports(input: &[i64]) -> Result<Vec<u16>, ProfileError> {
    if input.len() > MAX_PORTS {
        return Err(ProfileError::TooManyPorts);
    }
    let mut seen = BTreeSet::new();
    input
        .iter()
        .map(|&port| match u16::try_from(port) {
            Ok(0) | Err(_) => Err(ProfileError::InvalidPort { port }),
            Ok(port) if !seen.insert(port) => Err(ProfileError::DuplicatePort { port }),
            Ok(port) => Ok(port),
        })
        .collect()
}

fn aliases(input: &[AliasInput]) -> Result<Vec<Alias>, ProfileError> {
    if input.len() > MAX_ALIASES {
        return Err(ProfileError::TooManyAliases);
    }
    let mut seen = BTreeSet::new();
    input
        .iter()
        .enumerate()
        .map(|(index, alias)| {
            let (Some(address), Some(name)) = (device_address(&alias.address), text(&alias.name))
            else {
                return Err(ProfileError::InvalidAlias { index });
            };
            if !seen.insert(address) {
                return Err(ProfileError::DuplicateAlias { index });
            }
            Ok(Alias { address, name })
        })
        .collect()
}

/// Loopback is allowed, so a profile can describe a test on this Mac.
fn device_address(input: &str) -> Option<Ipv4Addr> {
    input.trim().parse().ok().filter(|&ip| is_unicast(ip))
}

pub(crate) fn text(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let valid = (1..=MAX_TEXT_CHARS).contains(&trimmed.chars().count())
        && !trimmed.chars().any(char::is_control);
    valid.then(|| trimmed.to_owned())
}
