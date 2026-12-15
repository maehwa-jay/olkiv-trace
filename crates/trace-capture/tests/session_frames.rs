//! What a session does with capture times, skipped frames and kernel drops. MOCK source.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use trace_capture::CaptureError;
use trace_capture::frame::SkippedFrames;
use trace_capture::session::{Arrival, DEFAULT_QUEUE_CAPACITY, Session, SessionState, Source};
use trace_core::metrics::{Destination, FlowKey};

/// Delivers a prepared list at once, then fails.
struct Batch {
    arrivals: std::array::IntoIter<Option<SystemTime>, 4>,
    drops: Option<u64>,
}

impl Source for Batch {
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
        // Makes sure the session is older than every capture time below.
        if self.arrivals.len() == 4 {
            std::thread::sleep(Duration::from_millis(60));
        }
        let Some(captured) = self.arrivals.next() else {
            self.drops = None;
            return Err(CaptureError::PermissionDenied);
        };
        Ok(Some(Arrival {
            flow: FlowKey {
                capture_point: "pcap:test".into(),
                src: "192.0.2.10:50000".parse().unwrap(),
                dst: Destination {
                    address: None,
                    port: 40000,
                },
            },
            payload: vec![1],
            captured,
        }))
    }

    fn kernel_drops(&self) -> Option<u64> {
        self.drops
    }

    fn skipped_frames(&self) -> Option<SkippedFrames> {
        Some(SkippedFrames {
            fragmented: 3,
            ..SkippedFrames::default()
        })
    }
}

#[test]
fn capture_times_survive_a_batched_read() {
    let now = SystemTime::now();
    let times = [
        Some(now + Duration::from_millis(10)),
        Some(now + Duration::from_millis(30)),
        None,
        // The wall clock was set back after this capture.
        Some(now + Duration::from_secs(3600)),
    ];
    let source = Batch {
        arrivals: times.into_iter(),
        drops: Some(5),
    };
    let (mut session, packets) = Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap();
    let packets: Vec<_> = packets.iter().collect();
    assert_eq!(packets.len(), 4);

    // Read together, yet still 20 ms apart.
    let interval = packets[1].at - packets[0].at;
    assert!(
        interval.abs_diff(Duration::from_millis(20)) < Duration::from_millis(5),
        "{interval:?}"
    );
    let micros = times[0].unwrap().duration_since(UNIX_EPOCH).unwrap();
    assert_eq!(u128::from(packets[0].unix_micros), micros.as_micros());
    assert!(packets[2].at >= Duration::from_millis(60));
    assert!(packets[3].at >= packets[2].at);
    assert!(packets[3].at <= session.elapsed());

    let stats = session.stop();
    assert_eq!(
        stats.state,
        SessionState::Failed {
            error: CaptureError::PermissionDenied
        }
    );
    assert_eq!(stats.received_packets, 4);
    assert_eq!(stats.kernel_drops, Some(5), "the last known count is kept");
    assert_eq!(stats.skipped_frames.unwrap().fragmented, 3);
}
