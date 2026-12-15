//! Every vector is written out by hand. The comment above it adds bytes 0..=27 in hex,
//! then applies checksum = (0x40 - sum) mod 0x100. No encoder produced any of them.

use trace_core::freed::{D1Error, D1Frame, decode_d1};

// D1 + 01 = D2; 0x140 - 0xD2 = 6E. Also given in MASTER_PROMPT.md section 4.
#[rustfmt::skip]
const ZERO: [u8; 29] = [
    0xD1, 0x01,
    0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
    0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
    0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
    0x00, 0x00,
    0x6E,
];

fn zero_frame() -> D1Frame {
    D1Frame {
        camera_id: 1,
        pan_deg: 0.0,
        tilt_deg: 0.0,
        roll_deg: 0.0,
        x_mm: 0.0,
        y_mm: 0.0,
        z_mm: 0.0,
        zoom_raw: 0,
        focus_raw: 0,
        spare: [0, 0],
        checksum: 0x6E,
    }
}

#[test]
fn zero_vector() {
    assert_eq!(decode_d1(&ZERO), Ok(zero_frame()));
}

#[test]
fn one_degree_in_both_directions_on_each_angle() {
    // 1 degree = 32768 = 00 80 00; -1 degree = 0x1000000 - 0x8000 = FF 80 00;
    // -2 degrees = 0x1000000 - 0x10000 = FF 00 00.
    // D2 + 80 + (FF + 80) + FF = 3D0; 0x140 - 0xD0 = 70.
    #[rustfmt::skip]
    let pan_up = [
        0xD1, 0x01,
        0x00, 0x80, 0x00,  0xFF, 0x80, 0x00,  0xFF, 0x00, 0x00,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00,
        0x70,
    ];
    assert_eq!(
        decode_d1(&pan_up),
        Ok(D1Frame {
            pan_deg: 1.0,
            tilt_deg: -1.0,
            roll_deg: -2.0,
            checksum: 0x70,
            ..zero_frame()
        })
    );

    // D2 + (FF + 80) + 80 + 80 = 351; 0x140 - 0x51 = EF.
    #[rustfmt::skip]
    let pan_down = [
        0xD1, 0x01,
        0xFF, 0x80, 0x00,  0x00, 0x80, 0x00,  0x00, 0x80, 0x00,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00,
        0xEF,
    ];
    assert_eq!(
        decode_d1(&pan_down),
        Ok(D1Frame {
            pan_deg: -1.0,
            tilt_deg: 1.0,
            roll_deg: 1.0,
            checksum: 0xEF,
            ..zero_frame()
        })
    );
}

#[test]
fn one_millimetre_in_both_directions_on_each_axis() {
    // 1 mm = 64 = 00 00 40; -1 mm = 0x1000000 - 0x40 = FF FF C0; 2 mm = 00 00 80.
    // D2 + 40 + (FF + FF + C0) + 80 = 450; 0x140 - 0x50 = F0.
    #[rustfmt::skip]
    let x_up = [
        0xD1, 0x01,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00, 0x40,  0xFF, 0xFF, 0xC0,  0x00, 0x00, 0x80,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00,
        0xF0,
    ];
    assert_eq!(
        decode_d1(&x_up),
        Ok(D1Frame {
            x_mm: 1.0,
            y_mm: -1.0,
            z_mm: 2.0,
            checksum: 0xF0,
            ..zero_frame()
        })
    );

    // D2 + 2BE + 40 + 2BE = 68E; 0x140 - 0x8E = B2.
    #[rustfmt::skip]
    let x_down = [
        0xD1, 0x01,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0xFF, 0xFF, 0xC0,  0x00, 0x00, 0x40,  0xFF, 0xFF, 0xC0,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00,
        0xB2,
    ];
    assert_eq!(
        decode_d1(&x_down),
        Ok(D1Frame {
            x_mm: -1.0,
            y_mm: 1.0,
            z_mm: -1.0,
            checksum: 0xB2,
            ..zero_frame()
        })
    );
}

#[test]
fn signed_24_bit_minimum() {
    // -2^23 = 80 00 00. -8388608 / 32768 = -256 deg; -8388608 / 64 = -131072 mm.
    // D2 + 6 * 80 = 3D2; 0x140 - 0xD2 = 6E.
    #[rustfmt::skip]
    let packet = [
        0xD1, 0x01,
        0x80, 0x00, 0x00,  0x80, 0x00, 0x00,  0x80, 0x00, 0x00,
        0x80, 0x00, 0x00,  0x80, 0x00, 0x00,  0x80, 0x00, 0x00,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00,
        0x6E,
    ];
    assert_eq!(
        decode_d1(&packet),
        Ok(D1Frame {
            pan_deg: -256.0,
            tilt_deg: -256.0,
            roll_deg: -256.0,
            x_mm: -131_072.0,
            y_mm: -131_072.0,
            z_mm: -131_072.0,
            ..zero_frame()
        })
    );
}

#[test]
fn signed_24_bit_maximum() {
    // 2^23 - 1 = 7F FF FF: one unit below 256 deg (1/32768) and 131072 mm (1/64).
    // 7F + FF + FF = 27D; D2 + 6 * 27D = FC0; 0x140 - 0xC0 = 80.
    #[rustfmt::skip]
    let packet = [
        0xD1, 0x01,
        0x7F, 0xFF, 0xFF,  0x7F, 0xFF, 0xFF,  0x7F, 0xFF, 0xFF,
        0x7F, 0xFF, 0xFF,  0x7F, 0xFF, 0xFF,  0x7F, 0xFF, 0xFF,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00,
        0x80,
    ];
    assert_eq!(
        decode_d1(&packet),
        Ok(D1Frame {
            pan_deg: 256.0 - 1.0 / 32768.0,
            tilt_deg: 256.0 - 1.0 / 32768.0,
            roll_deg: 256.0 - 1.0 / 32768.0,
            x_mm: 131_072.0 - 1.0 / 64.0,
            y_mm: 131_072.0 - 1.0 / 64.0,
            z_mm: 131_072.0 - 1.0 / 64.0,
            checksum: 0x80,
            ..zero_frame()
        })
    );
}

#[test]
fn zoom_and_focus_are_unsigned() {
    // FF FF FF = 16777215. D2 + 6 * FF = 6CC; 0x140 - 0xCC = 74.
    #[rustfmt::skip]
    let packet = [
        0xD1, 0x01,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0xFF, 0xFF, 0xFF,  0xFF, 0xFF, 0xFF,
        0x00, 0x00,
        0x74,
    ];
    assert_eq!(
        decode_d1(&packet),
        Ok(D1Frame {
            zoom_raw: 16_777_215,
            focus_raw: 16_777_215,
            checksum: 0x74,
            ..zero_frame()
        })
    );
}

#[test]
fn zoom_focus_and_spare_keep_their_order() {
    // 12 34 56 = 1193046; 80 00 00 = 8388608.
    // D2 + (12 + 34 + 56) + 80 + (AB + CD) = 366; 0x140 - 0x66 = DA.
    #[rustfmt::skip]
    let packet = [
        0xD1, 0x01,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x12, 0x34, 0x56,  0x80, 0x00, 0x00,
        0xAB, 0xCD,
        0xDA,
    ];
    assert_eq!(
        decode_d1(&packet),
        Ok(D1Frame {
            zoom_raw: 1_193_046,
            focus_raw: 8_388_608,
            spare: [0xAB, 0xCD],
            checksum: 0xDA,
            ..zero_frame()
        })
    );
}

#[test]
fn camera_ids_0_and_255() {
    // D1 + 00 = D1; 0x140 - 0xD1 = 6F.
    let mut lowest = ZERO;
    lowest[1] = 0x00;
    lowest[28] = 0x6F;
    assert_eq!(decode_d1(&lowest).unwrap().camera_id, 0);

    // D1 + FF = 1D0; 0x140 - 0xD0 = 70.
    let mut highest = ZERO;
    highest[1] = 0xFF;
    highest[28] = 0x70;
    assert_eq!(decode_d1(&highest).unwrap().camera_id, 255);
}

#[test]
fn wrong_length_is_rejected_before_anything_else() {
    let two_packets = [ZERO, ZERO].concat();
    let mut one_extra = ZERO.to_vec();
    one_extra.push(0);
    for payload in [&[][..], &ZERO[..28], &one_extra, &two_packets] {
        assert_eq!(
            decode_d1(payload),
            Err(D1Error::InvalidLength {
                actual: payload.len()
            })
        );
    }
}

#[test]
fn wrong_header_is_rejected_even_when_the_sum_is_consistent() {
    // D0 + 01 = D1; 0x140 - 0xD1 = 6F, so only the header is wrong.
    let mut packet = ZERO;
    packet[0] = 0xD0;
    packet[28] = 0x6F;
    assert_eq!(
        decode_d1(&packet),
        Err(D1Error::InvalidHeader { actual: 0xD0 })
    );
}

#[test]
fn wrong_checksum_is_rejected() {
    // D0 is the XOR of bytes 0..=27 (D1 ^ 01), which D1 does not use.
    for wrong in [0x00, 0x6D, 0x6F, 0xD0] {
        let mut packet = ZERO;
        packet[28] = wrong;
        assert_eq!(
            decode_d1(&packet),
            Err(D1Error::ChecksumMismatch {
                expected: 0x6E,
                actual: wrong
            })
        );
    }
}

#[test]
fn one_hundred_thousand_random_payloads_never_panic() {
    // xorshift64 with a fixed seed, so a failure can be reproduced.
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    let (mut accepted, mut bad_length, mut bad_header, mut bad_checksum) = (0, 0, 0, 0);
    for round in 0..100_000 {
        // A third is fully random; the rest is shaped to get past the earlier checks.
        let shape = round % 3;
        let length = if shape == 0 { next() % 64 } else { 29 };
        let mut payload: Vec<u8> = (0..length).map(|_| (next() >> 32) as u8).collect();
        if shape == 2 {
            payload[0] = 0xD1;
        }

        match decode_d1(&payload) {
            Ok(frame) => {
                accepted += 1;
                let total: u32 = payload.iter().map(|byte| u32::from(*byte)).sum();
                assert_eq!((payload.len(), payload[0]), (29, 0xD1));
                assert_eq!(total % 256, 0x40);
                assert!((-256.0..256.0).contains(&frame.pan_deg));
                assert!((-131_072.0..131_072.0).contains(&frame.z_mm));
            }
            Err(D1Error::InvalidLength { actual }) => {
                bad_length += 1;
                assert_eq!(actual, payload.len());
                assert_ne!(actual, 29);
            }
            Err(D1Error::InvalidHeader { actual }) => {
                bad_header += 1;
                assert_ne!(actual, 0xD1);
            }
            Err(D1Error::ChecksumMismatch { expected, actual }) => {
                bad_checksum += 1;
                assert_ne!(expected, actual);
            }
        }
    }
    assert_eq!(accepted + bad_length + bad_header + bad_checksum, 100_000);
    for reached in [accepted, bad_length, bad_header, bad_checksum] {
        assert!(reached > 0, "the random payloads must reach every outcome");
    }
}

#[test]
fn frames_and_errors_serialize_with_stable_names() {
    assert_eq!(
        serde_json::to_string(&decode_d1(&ZERO).unwrap()).unwrap(),
        concat!(
            r#"{"cameraId":1,"panDeg":0.0,"tiltDeg":0.0,"rollDeg":0.0,"#,
            r#""xMm":0.0,"yMm":0.0,"zMm":0.0,"zoomRaw":0,"focusRaw":0,"#,
            r#""spare":[0,0],"checksum":110}"#
        )
    );
    let json = |error: D1Error| serde_json::to_string(&error).unwrap();
    assert_eq!(
        json(D1Error::InvalidLength { actual: 28 }),
        r#"{"code":"INVALID_LENGTH","actual":28}"#
    );
    assert_eq!(
        json(D1Error::InvalidHeader { actual: 208 }),
        r#"{"code":"INVALID_HEADER","actual":208}"#
    );
    assert_eq!(
        json(D1Error::ChecksumMismatch {
            expected: 110,
            actual: 0
        }),
        r#"{"code":"CHECKSUM_MISMATCH","expected":110,"actual":0}"#
    );
}

/// The vector of `OLKIV_TRACE_Task_16_Addendum.md`.
#[test]
fn six_axes_of_the_addendum_vector() {
    // Pan 90 * 32768 = 2949120 = 2D 00 00; tilt -45.5 * 32768 = -1490944, plus 2^24 is
    // 15286272 = E9 40 00; roll 2.25 * 32768 = 73728 = 01 20 00.
    // X 1234.5 * 64 = 79008 = 01 34 A0; Y -567.75 * 64 = -36336, plus 2^24 is
    // 16740880 = FF 72 10; Z 1500.125 * 64 = 96008 = 01 77 08.
    // D8 + 2D + 129 + 21 + D5 + 181 + 80 = 525; 0x140 - 0x25 = 11B.
    #[rustfmt::skip]
    let packet = [
        0xD1, 0x07,
        0x2D, 0x00, 0x00,  0xE9, 0x40, 0x00,  0x01, 0x20, 0x00,
        0x01, 0x34, 0xA0,  0xFF, 0x72, 0x10,  0x01, 0x77, 0x08,
        0x00, 0x00, 0x00,  0x00, 0x00, 0x00,
        0x00, 0x00,
        0x1B,
    ];
    let frame = D1Frame {
        camera_id: 7,
        pan_deg: 90.0,
        tilt_deg: -45.5,
        roll_deg: 2.25,
        x_mm: 1234.5,
        y_mm: -567.75,
        z_mm: 1500.125,
        checksum: 0x1B,
        ..zero_frame()
    };
    assert_eq!(decode_d1(&packet), Ok(frame));
    // Any single changed byte is refused, also in the spare bytes and the checksum.
    for index in 0..packet.len() {
        let mut damaged = packet;
        damaged[index] ^= 0x01;
        assert!(decode_d1(&damaged).is_err(), "byte {index}");
    }
}
