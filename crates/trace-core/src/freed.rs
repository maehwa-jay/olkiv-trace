//! Free-D D1 decoder for one UDP payload. Contract: MASTER_PROMPT.md section 4.
//!
//! A valid result means the bytes satisfy the D1 layout. It does not identify the
//! sending device, and D1 carries no sequence number or timecode.

use serde::Serialize;

pub const D1_LEN: usize = 29;
pub const D1_HEADER: u8 = 0xD1;

const DEGREE_UNITS: f64 = 32768.0;
const MILLIMETRE_UNITS: f64 = 64.0;

/// Angles and positions are exact: every i24 divided by a power of two fits an f64.
/// Zoom and focus stay raw because their scale depends on the vendor and lens.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct D1Frame {
    pub camera_id: u8,
    pub pan_deg: f64,
    pub tilt_deg: f64,
    pub roll_deg: f64,
    pub x_mm: f64,
    pub y_mm: f64,
    pub z_mm: f64,
    pub zoom_raw: u32,
    pub focus_raw: u32,
    pub spare: [u8; 2],
    pub checksum: u8,
}

/// Why a payload is not a valid D1 packet, in the order the checks run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum D1Error {
    InvalidLength { actual: usize },
    InvalidHeader { actual: u8 },
    ChecksumMismatch { expected: u8, actual: u8 },
}

pub fn decode_d1(payload: &[u8]) -> Result<D1Frame, D1Error> {
    let bytes: &[u8; D1_LEN] = payload.try_into().map_err(|_| D1Error::InvalidLength {
        actual: payload.len(),
    })?;
    if bytes[0] != D1_HEADER {
        return Err(D1Error::InvalidHeader { actual: bytes[0] });
    }
    let expected = checksum(bytes);
    let actual = bytes[28];
    if actual != expected {
        return Err(D1Error::ChecksumMismatch { expected, actual });
    }

    let degrees = |at| f64::from(i24(bytes, at)) / DEGREE_UNITS;
    let millimetres = |at| f64::from(i24(bytes, at)) / MILLIMETRE_UNITS;
    Ok(D1Frame {
        camera_id: bytes[1],
        pan_deg: degrees(2),
        tilt_deg: degrees(5),
        roll_deg: degrees(8),
        x_mm: millimetres(11),
        y_mm: millimetres(14),
        z_mm: millimetres(17),
        zoom_raw: u24(bytes, 20),
        focus_raw: u24(bytes, 23),
        spare: [bytes[26], bytes[27]],
        checksum: actual,
    })
}

/// 0x40 minus the sum of bytes 0..=27, modulo 256.
fn checksum(bytes: &[u8; D1_LEN]) -> u8 {
    bytes[..28]
        .iter()
        .fold(0x40, |rest: u8, byte| rest.wrapping_sub(*byte))
}

fn u24(bytes: &[u8; D1_LEN], at: usize) -> u32 {
    u32::from_be_bytes([0, bytes[at], bytes[at + 1], bytes[at + 2]])
}

fn i24(bytes: &[u8; D1_LEN], at: usize) -> i32 {
    // Load into the top 24 bits, then shift back so bit 23 extends the sign.
    i32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], 0]) >> 8
}
