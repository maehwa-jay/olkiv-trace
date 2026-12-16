//! A Free-D test signal: which packet is due at which moment. Sends nothing and reads no
//! clock. Every value comes from the settings of the user, never from a received packet.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::freed::{D1_LEN, D1Field, D1Values, encode_d1};

pub const MAX_RATE: f64 = 120.0;
pub const MIN_RATE: f64 = 1.0;
pub const MAX_SECONDS: i64 = 600;
pub const MIN_PERIOD_SECONDS: f64 = 1.0;
pub const MAX_PERIOD_SECONDS: f64 = 600.0;

/// As typed by the user, before validation.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignalRequest {
    pub camera_id: i64,
    pub pan_deg: f64,
    pub tilt_deg: f64,
    pub roll_deg: f64,
    pub x_mm: f64,
    pub y_mm: f64,
    pub z_mm: f64,
    pub zoom_raw: i64,
    pub focus_raw: i64,
    pub pattern: Pattern,
    /// Packets per second.
    pub rate: f64,
    pub seconds: i64,
}

/// `travel` is the distance from the typed value to the far end. The value goes there and
/// back once in each period.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Pattern {
    Fixed,
    Axis {
        axis: Axis,
        /// Degrees or millimetres.
        travel: f64,
        period_seconds: f64,
    },
    /// Both raw values travel together.
    ZoomFocus {
        travel: i64,
        period_seconds: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Axis {
    Pan,
    Tilt,
    Roll,
    X,
    Y,
    Z,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "code",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum SignalError {
    /// The typed value, or the far end of its travel, does not fit into the packet.
    ValueOutOfRange { field: D1Field },
    /// Outside 1 to 120 packets per second.
    InvalidRate,
    /// Outside 1 to 600 seconds.
    InvalidDuration,
    /// Outside 1 to 600 seconds.
    InvalidPeriod,
}

/// A checked signal. Each of its packets can be encoded.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestSignal {
    /// Where the pattern starts.
    values: D1Values,
    pattern: Pattern,
    rate: f64,
    seconds: u64,
    /// Planned for the whole time.
    packets: u64,
}

impl TryFrom<&SignalRequest> for TestSignal {
    type Error = SignalError;

    fn try_from(request: &SignalRequest) -> Result<Self, SignalError> {
        let out_of_range = |field| SignalError::ValueOutOfRange { field };
        let raw = |value: i64, field| {
            u32::try_from(value).map_err(|_| SignalError::ValueOutOfRange { field })
        };
        let values = D1Values {
            camera_id: u8::try_from(request.camera_id)
                .map_err(|_| out_of_range(D1Field::CameraId))?,
            pan_deg: request.pan_deg,
            tilt_deg: request.tilt_deg,
            roll_deg: request.roll_deg,
            x_mm: request.x_mm,
            y_mm: request.y_mm,
            z_mm: request.z_mm,
            zoom_raw: raw(request.zoom_raw, D1Field::Zoom)?,
            focus_raw: raw(request.focus_raw, D1Field::Focus)?,
        };
        if !(MIN_RATE..=MAX_RATE).contains(&request.rate) {
            return Err(SignalError::InvalidRate);
        }
        if !(1..=MAX_SECONDS).contains(&request.seconds) {
            return Err(SignalError::InvalidDuration);
        }
        if let Pattern::Axis { period_seconds, .. } | Pattern::ZoomFocus { period_seconds, .. } =
            request.pattern
            && !(MIN_PERIOD_SECONDS..=MAX_PERIOD_SECONDS).contains(&period_seconds)
        {
            return Err(SignalError::InvalidPeriod);
        }
        // Everything between two values that fit does fit as well.
        encode_d1(&values).map_err(out_of_range)?;
        let far_end = moved(values, request.pattern, 1.0).map_err(out_of_range)?;
        encode_d1(&far_end).map_err(out_of_range)?;

        let seconds = request.seconds.unsigned_abs();
        Ok(Self {
            values,
            pattern: request.pattern,
            rate: request.rate,
            seconds,
            // The first packet is due at once, and none at the very end.
            packets: (seconds as f64 * request.rate).ceil() as u64,
        })
    }
}

impl TestSignal {
    pub fn packets(&self) -> u64 {
        self.packets
    }

    /// When the packet with this number is due, from the start. The first one is 0.
    pub fn due(&self, number: u64) -> Duration {
        Duration::from_secs_f64(number as f64 / self.rate)
    }

    pub fn values(&self, number: u64) -> D1Values {
        let (Pattern::Axis { period_seconds, .. } | Pattern::ZoomFocus { period_seconds, .. }) =
            self.pattern
        else {
            return self.values;
        };
        let turn = (number as f64 / self.rate / period_seconds).fract();
        // 0 at the start of a period, 1 in its middle, and 0 again at its end.
        let distance = 1.0 - (2.0 * turn - 1.0).abs();
        moved(self.values, self.pattern, distance).expect("both ends were checked")
    }

    pub fn packet(&self, number: u64) -> [u8; D1_LEN] {
        encode_d1(&self.values(number)).expect("both ends were checked")
    }
}

/// `distance` is the part of the travel, from 0 to 1.
fn moved(mut values: D1Values, pattern: Pattern, distance: f64) -> Result<D1Values, D1Field> {
    match pattern {
        Pattern::Fixed => {}
        Pattern::Axis { axis, travel, .. } => {
            let value = match axis {
                Axis::Pan => &mut values.pan_deg,
                Axis::Tilt => &mut values.tilt_deg,
                Axis::Roll => &mut values.roll_deg,
                Axis::X => &mut values.x_mm,
                Axis::Y => &mut values.y_mm,
                Axis::Z => &mut values.z_mm,
            };
            *value += travel * distance;
        }
        Pattern::ZoomFocus { travel, .. } => {
            let shift = |raw: u32, field| {
                let moved = f64::from(raw) + (travel as f64 * distance).round();
                let fits = (0.0..=f64::from(u32::MAX)).contains(&moved);
                fits.then_some(moved as u32).ok_or(field)
            };
            values.zoom_raw = shift(values.zoom_raw, D1Field::Zoom)?;
            values.focus_raw = shift(values.focus_raw, D1Field::Focus)?;
        }
    }
    Ok(values)
}
