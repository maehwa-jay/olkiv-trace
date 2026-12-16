//! The packets of the test generator. Every expected byte is written out by hand from
//! MASTER_PROMPT section 4; the decoder is used only in the last test, as a second opinion.

use trace_core::freed::{D1Field, D1Values, decode_d1, encode_d1};

const ZERO: D1Values = D1Values {
    camera_id: 1,
    pan_deg: 0.0,
    tilt_deg: 0.0,
    roll_deg: 0.0,
    x_mm: 0.0,
    y_mm: 0.0,
    z_mm: 0.0,
    zoom_raw: 0,
    focus_raw: 0,
};

#[test]
fn zero_vector() {
    // D1 + 01 = D2; 0x140 - 0xD2 = 6E. The vector of MASTER_PROMPT section 4.
    let mut expected = [0; 29];
    expected[..2].copy_from_slice(&[0xD1, 0x01]);
    expected[28] = 0x6E;
    assert_eq!(encode_d1(&ZERO), Ok(expected));
}

#[test]
fn the_vector_of_the_task_16_addendum() {
    // Pan 90 * 32768 = 2949120 = 2D0000. Tilt -45.5 * 32768 = -1490944 = 1000000 - 16C000 = E94000.
    // Roll 2.25 * 32768 = 73728 = 012000. X 1234.5 * 64 = 79008 = 0134A0.
    // Y -567.75 * 64 = -36336 = 1000000 - 8DF0 = FF7210. Z 1500.125 * 64 = 96008 = 017708.
    // D1+07=D8; +2D=105; +E9+40=22E; +01+20=24F; +01+34+A0=324; +FF+72+10=4A5; +01+77+08=525.
    // 0x140 - 0x125 = 1B.
    #[rustfmt::skip]
    let expected = [
        0xD1, 0x07,
        0x2D, 0x00, 0x00,  0xE9, 0x40, 0x00,  0x01, 0x20, 0x00,
        0x01, 0x34, 0xA0,  0xFF, 0x72, 0x10,  0x01, 0x77, 0x08,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00,
        0x1B,
    ];
    let values = D1Values {
        camera_id: 7,
        pan_deg: 90.0,
        tilt_deg: -45.5,
        roll_deg: 2.25,
        x_mm: 1234.5,
        y_mm: -567.75,
        z_mm: 1500.125,
        ..ZERO
    };
    assert_eq!(encode_d1(&values), Ok(expected));
}

#[test]
fn one_unit_below_zero_and_each_field_at_its_own_place() {
    // -1/32768 degree = -1 = FFFFFF; 1/32768 = 000001; -2/32768 = FFFFFE.
    // -1/64 mm = FFFFFF; 2/64 = 000002; -3/64 = FFFFFD. Zoom 0A0B0C, focus 0D0E0F.
    // Sum: D1+FF=1D0; +2FD=4CD; +01=4CE; +2FC=7CA; +2FD=AC7; +02=AC9; +2FB=DC4;
    // +21=DE5; +2A=E0F. 0x40 - 0x0F = 31.
    #[rustfmt::skip]
    let expected = [
        0xD1, 0xFF,
        0xFF, 0xFF, 0xFF,  0x00, 0x00, 0x01,  0xFF, 0xFF, 0xFE,
        0xFF, 0xFF, 0xFF,  0x00, 0x00, 0x02,  0xFF, 0xFF, 0xFD,
        0x0A, 0x0B, 0x0C,  0x0D, 0x0E, 0x0F,
        0x00, 0x00,
        0x31,
    ];
    let values = D1Values {
        camera_id: 255,
        pan_deg: -1.0 / 32768.0,
        tilt_deg: 1.0 / 32768.0,
        roll_deg: -2.0 / 32768.0,
        x_mm: -1.0 / 64.0,
        y_mm: 2.0 / 64.0,
        z_mm: -3.0 / 64.0,
        zoom_raw: 0x0A0B0C,
        focus_raw: 0x0D0E0F,
    };
    assert_eq!(encode_d1(&values), Ok(expected));
}

#[test]
fn the_extremes_of_every_field() {
    // Minimum: -256 degrees and -131072 mm are 800000. D1 + 00 + 6 * 80 = 3D1; 0x140 - 0xD1 = 6F.
    let mut lowest = [0; 29];
    lowest[0] = 0xD1;
    for at in [2, 5, 8, 11, 14, 17] {
        lowest[at] = 0x80;
    }
    lowest[28] = 0x6F;
    let values = D1Values {
        camera_id: 0,
        pan_deg: -256.0,
        tilt_deg: -256.0,
        roll_deg: -256.0,
        x_mm: -131_072.0,
        y_mm: -131_072.0,
        z_mm: -131_072.0,
        zoom_raw: 0,
        focus_raw: 0,
    };
    assert_eq!(encode_d1(&values), Ok(lowest));

    // Maximum: one unit less is 7FFFFF, and zoom and focus are FFFFFF.
    // D1 + 01 = D2; 6 * (7F + FF + FF = 27D) = EEE; 6 * FF = 5FA; sum 15BA; 0x140 - 0xBA = 86.
    let mut highest = [0xFF; 29];
    highest[..2].copy_from_slice(&[0xD1, 0x01]);
    for at in [2, 5, 8, 11, 14, 17] {
        highest[at] = 0x7F;
    }
    highest[26..].copy_from_slice(&[0x00, 0x00, 0x86]);
    let degrees = 256.0 - 1.0 / 32768.0;
    let millimetres = 131_072.0 - 1.0 / 64.0;
    let values = D1Values {
        camera_id: 1,
        pan_deg: degrees,
        tilt_deg: degrees,
        roll_deg: degrees,
        x_mm: millimetres,
        y_mm: millimetres,
        z_mm: millimetres,
        zoom_raw: 0xFF_FFFF,
        focus_raw: 0xFF_FFFF,
    };
    assert_eq!(encode_d1(&values), Ok(highest));
}

#[test]
fn values_are_rounded_to_the_nearest_unit() {
    // 0.1 degree = 3276.8 units = 3277 = 000CCD; -0.1 = -3277 = FFF333. 0.01 mm = 0.64 = 1.
    let values = D1Values {
        pan_deg: 0.1,
        tilt_deg: -0.1,
        x_mm: 0.01,
        y_mm: -0.007,
        ..ZERO
    };
    let packet = encode_d1(&values).unwrap();
    assert_eq!(packet[2..8], [0x00, 0x0C, 0xCD, 0xFF, 0xF3, 0x33]);
    assert_eq!(packet[11..17], [0x00, 0x00, 0x01, 0x00, 0x00, 0x00]);
}

#[test]
fn a_value_that_does_not_fit_is_refused_by_name() {
    type Change = fn(&mut D1Values, f64);
    let angles: [(D1Field, Change); 3] = [
        (D1Field::Pan, |values, value| values.pan_deg = value),
        (D1Field::Tilt, |values, value| values.tilt_deg = value),
        (D1Field::Roll, |values, value| values.roll_deg = value),
    ];
    let positions: [(D1Field, Change); 3] = [
        (D1Field::X, |values, value| values.x_mm = value),
        (D1Field::Y, |values, value| values.y_mm = value),
        (D1Field::Z, |values, value| values.z_mm = value),
    ];
    for (fields, limit) in [(angles, 256.0), (positions, 131_072.0)] {
        for (field, change) in fields {
            for value in [limit, -limit - 0.02, f64::NAN, f64::INFINITY, -1e300] {
                let mut values = ZERO;
                change(&mut values, value);
                assert_eq!(encode_d1(&values), Err(field), "{value}");
            }
        }
    }
    let zoom = D1Values {
        zoom_raw: 0x100_0000,
        ..ZERO
    };
    assert_eq!(encode_d1(&zoom), Err(D1Field::Zoom));
    let focus = D1Values {
        focus_raw: u32::MAX,
        ..ZERO
    };
    assert_eq!(encode_d1(&focus), Err(D1Field::Focus));
}

#[test]
fn the_decoder_reads_the_same_values() {
    for step in -40..=40 {
        let part = f64::from(step) / 40.0;
        let values = D1Values {
            camera_id: (step + 40) as u8,
            pan_deg: part * 255.5,
            tilt_deg: -part * 90.25,
            roll_deg: part * 0.5,
            x_mm: part * 131_000.0,
            y_mm: -part * 12.5,
            z_mm: part * 4000.0,
            zoom_raw: (step + 40) as u32 * 209_715,
            focus_raw: 0xFF_FFFF - (step + 40) as u32,
        };
        let frame = decode_d1(&encode_d1(&values).unwrap()).unwrap();
        assert_eq!(frame.camera_id, values.camera_id);
        for (got, sent, unit) in [
            (frame.pan_deg, values.pan_deg, 32768.0),
            (frame.tilt_deg, values.tilt_deg, 32768.0),
            (frame.roll_deg, values.roll_deg, 32768.0),
            (frame.x_mm, values.x_mm, 64.0),
            (frame.y_mm, values.y_mm, 64.0),
            (frame.z_mm, values.z_mm, 64.0),
        ] {
            assert!((got - sent).abs() <= 0.5 / unit, "{got} for {sent}");
        }
        assert_eq!(frame.zoom_raw, values.zoom_raw);
        assert_eq!(frame.focus_raw, values.focus_raw);
    }
}
