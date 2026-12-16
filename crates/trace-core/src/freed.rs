//! Free-D D1 decoder and encoder for one UDP payload. Contract: MASTER_PROMPT.md section 4.
//!
//! A valid result means the bytes satisfy the D1 layout. It does not identify the
//! sending device, and D1 carries no sequence number or timecode. Only the test generator
//! encodes packets.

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

/// What the packet of a test signal says.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct D1Values {
    pub camera_id: u8,
    pub pan_deg: f64,
    pub tilt_deg: f64,
    pub roll_deg: f64,
    pub x_mm: f64,
    pub y_mm: f64,
    pub z_mm: f64,
    pub zoom_raw: u32,
    pub focus_raw: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum D1Field {
    CameraId,
    Pan,
    Tilt,
    Roll,
    X,
    Y,
    Z,
    Zoom,
    Focus,
}

/// Rounds angles and positions to the nearest unit. Returns the first field whose value
/// does not fit into its 24 bits; nothing is cut off or wrapped.
pub fn encode_d1(values: &D1Values) -> Result<[u8; D1_LEN], D1Field> {
    let mut bytes = [0; D1_LEN];
    bytes[0] = D1_HEADER;
    bytes[1] = values.camera_id;
    let signed = [
        (D1Field::Pan, values.pan_deg, DEGREE_UNITS),
        (D1Field::Tilt, values.tilt_deg, DEGREE_UNITS),
        (D1Field::Roll, values.roll_deg, DEGREE_UNITS),
        (D1Field::X, values.x_mm, MILLIMETRE_UNITS),
        (D1Field::Y, values.y_mm, MILLIMETRE_UNITS),
        (D1Field::Z, values.z_mm, MILLIMETRE_UNITS),
    ];
    for (index, (field, value, units)) in signed.into_iter().enumerate() {
        let raw = (value * units).round();
        // Also refuses a value that is not a number.
        if !(-8_388_608.0..=8_388_607.0).contains(&raw) {
            return Err(field);
        }
        put_u24(&mut bytes, 2 + index * 3, raw as i32 as u32);
    }
    let unsigned = [
        (D1Field::Zoom, values.zoom_raw, 20),
        (D1Field::Focus, values.focus_raw, 23),
    ];
    for (field, raw, at) in unsigned {
        if raw > 0xFF_FFFF {
            return Err(field);
        }
        put_u24(&mut bytes, at, raw);
    }
    bytes[28] = checksum(&bytes);
    Ok(bytes)
}

/// The low 24 bits, so a negative number keeps its two's complement.
fn put_u24(bytes: &mut [u8; D1_LEN], at: usize, value: u32) {
    bytes[at..at + 3].copy_from_slice(&value.to_be_bytes()[1..]);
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
