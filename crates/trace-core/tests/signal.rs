//! Patterns, rates and limits of the test signal. No clock and no socket.

use std::time::Duration;

use trace_core::freed::{D1Field, decode_d1};
use trace_core::signal::{Axis, Pattern, SignalError, SignalRequest, TestSignal};

fn request() -> SignalRequest {
    SignalRequest {
        camera_id: 1,
        pan_deg: 10.0,
        tilt_deg: 0.0,
        roll_deg: 0.0,
        x_mm: 0.0,
        y_mm: 0.0,
        z_mm: 1500.0,
        zoom_raw: 1000,
        focus_raw: 2000,
        pattern: Pattern::Fixed,
        rate: 50.0,
        seconds: 60,
    }
}

fn check(change: impl FnOnce(&mut SignalRequest)) -> Result<TestSignal, SignalError> {
    let mut request = request();
    change(&mut request);
    TestSignal::try_from(&request)
}

fn out_of_range(field: D1Field) -> Result<TestSignal, SignalError> {
    Err(SignalError::ValueOutOfRange { field })
}

#[test]
fn the_limits_of_rate_and_time() {
    for rate in [0.0, 0.99, 120.01, 1e9, -50.0, f64::NAN, f64::INFINITY] {
        let refused = check(|request| request.rate = rate);
        assert_eq!(refused, Err(SignalError::InvalidRate), "{rate}");
    }
    for seconds in [0, -1, 601, i64::MAX, i64::MIN] {
        let refused = check(|request| request.seconds = seconds);
        assert_eq!(refused, Err(SignalError::InvalidDuration), "{seconds}");
    }
    let most = check(|request| (request.rate, request.seconds) = (120.0, 600)).unwrap();
    assert_eq!(most.packets(), 72_000);
    let least = check(|request| (request.rate, request.seconds) = (1.0, 1)).unwrap();
    assert_eq!(least.packets(), 1);
}

#[test]
fn packets_are_due_at_the_typed_rate_and_none_at_the_end() {
    let signal = check(|request| (request.rate, request.seconds) = (59.94, 10)).unwrap();
    // 59.94 * 10 = 599.4, so the last of 600 packets is due at 599 / 59.94 = 9.9933 s.
    assert_eq!(signal.packets(), 600);
    assert_eq!(signal.due(0), Duration::ZERO);
    assert!(signal.due(599) < Duration::from_secs(10));
    assert!(signal.due(600) >= Duration::from_secs(10));
    // 5994 packets in 100 seconds.
    assert_eq!(signal.due(5994), Duration::from_secs(100));
}

#[test]
fn a_fixed_signal_repeats_one_packet() {
    let signal = check(|_| {}).unwrap();
    assert_eq!(signal.packet(0), signal.packet(2999));
    let frame = decode_d1(&signal.packet(7)).unwrap();
    assert_eq!((frame.pan_deg, frame.z_mm), (10.0, 1500.0));
    assert_eq!((frame.zoom_raw, frame.focus_raw), (1000, 2000));
}

#[test]
fn one_axis_goes_out_and_back_and_the_others_stay() {
    // 50 packets per second and 4 s there and back, so 100 packets to the far end.
    let axes = [Axis::Pan, Axis::Tilt, Axis::Roll, Axis::X, Axis::Y, Axis::Z];
    for (index, axis) in axes.into_iter().enumerate() {
        let signal = check(|request| {
            request.pattern = Pattern::Axis {
                axis,
                travel: -40.0,
                period_seconds: 4.0,
            }
        })
        .unwrap();
        for (number, moved) in [
            (0, 0.0),
            (50, -20.0),
            (100, -40.0),
            (150, -20.0),
            (200, 0.0),
        ] {
            let frame = decode_d1(&signal.packet(number)).unwrap();
            let mut expected = [10.0, 0.0, 0.0, 0.0, 0.0, 1500.0];
            expected[index] += moved;
            let shown = [
                frame.pan_deg,
                frame.tilt_deg,
                frame.roll_deg,
                frame.x_mm,
                frame.y_mm,
                frame.z_mm,
            ];
            assert_eq!(shown, expected, "{axis:?} packet {number}");
            assert_eq!((frame.zoom_raw, frame.focus_raw), (1000, 2000));
        }
    }
}

#[test]
fn zoom_and_focus_go_out_and_back_together() {
    let signal = check(|request| {
        request.pattern = Pattern::ZoomFocus {
            travel: -1000,
            period_seconds: 2.0,
        }
    })
    .unwrap();
    for (number, zoom, focus) in [
        (0, 1000, 2000),
        (25, 500, 1500),
        (50, 0, 1000),
        (75, 500, 1500),
    ] {
        let frame = decode_d1(&signal.packet(number)).unwrap();
        assert_eq!((frame.zoom_raw, frame.focus_raw), (zoom, focus), "{number}");
        assert_eq!(frame.pan_deg, 10.0);
    }
}

#[test]
fn every_value_has_to_fit_also_at_the_far_end() {
    for id in [-1, 256] {
        let refused = check(|request| request.camera_id = id);
        assert_eq!(refused, out_of_range(D1Field::CameraId));
    }
    assert_eq!(
        check(|request| request.tilt_deg = 256.0),
        out_of_range(D1Field::Tilt)
    );
    for raw in [-1, 0x100_0000, i64::MAX] {
        assert_eq!(
            check(|request| request.zoom_raw = raw),
            out_of_range(D1Field::Zoom)
        );
    }
    let pan = |travel| {
        check(|request| {
            request.pattern = Pattern::Axis {
                axis: Axis::Pan,
                travel,
                period_seconds: 4.0,
            }
        })
    };
    assert!(pan(-266.0).is_ok());
    for travel in [246.0, -266.1, f64::NAN, f64::INFINITY] {
        assert_eq!(pan(travel), out_of_range(D1Field::Pan), "{travel}");
    }
    let lens = |travel| {
        check(|request| {
            request.pattern = Pattern::ZoomFocus {
                travel,
                period_seconds: 4.0,
            }
        })
    };
    assert!(lens(-1000).is_ok());
    assert_eq!(lens(-1001), out_of_range(D1Field::Zoom));
    assert_eq!(lens(0xFF_FFFF - 1999), out_of_range(D1Field::Focus));
    assert_eq!(lens(i64::MIN), out_of_range(D1Field::Zoom));

    for period_seconds in [0.0, 0.99, 600.1, -4.0, f64::NAN] {
        let refused = check(|request| {
            request.pattern = Pattern::Axis {
                axis: Axis::X,
                travel: 1.0,
                period_seconds,
            }
        });
        assert_eq!(refused, Err(SignalError::InvalidPeriod));
    }
}
