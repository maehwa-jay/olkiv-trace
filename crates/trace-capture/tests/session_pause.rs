//! A session that is paused and goes on with another source. The sources are fakes.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use trace_capture::CaptureError;
use trace_capture::frame::SkippedFrames;
use trace_capture::session::{Arrival, DEFAULT_QUEUE_CAPACITY, Session, SessionState, Source};
use trace_core::metrics::{Destination, FlowKey};

/// Delivers some packets, then stays silent.
struct Fake {
    packets: usize,
    kernel_drops: Option<u64>,
    open: Arc<AtomicBool>,
}

impl Fake {
    fn new(packets: usize, kernel_drops: Option<u64>) -> Self {
        Self {
            packets,
            kernel_drops,
            open: Arc::new(AtomicBool::new(true)),
        }
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.open.store(false, Ordering::SeqCst);
    }
}

impl Source for Fake {
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
        if self.packets == 0 {
            std::thread::sleep(Duration::from_millis(1));
            return Ok(None);
        }
        self.packets -= 1;
        Ok(Some(Arrival {
            flow: FlowKey {
                capture_point: "fake".into(),
                src: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1),
                dst: Destination {
                    address: None,
                    port: 2,
                },
            },
            payload: vec![0; 10],
            captured: None,
        }))
    }

    fn kernel_drops(&self) -> Option<u64> {
        self.kernel_drops
    }

    fn skipped_frames(&self) -> Option<SkippedFrames> {
        Some(SkippedFrames {
            ipv6: 2,
            ..SkippedFrames::default()
        })
    }
}

#[test]
fn counters_numbers_and_the_clock_go_on_after_a_pause() {
    let first = Fake::new(3, Some(4));
    let open = Arc::clone(&first.open);
    let (mut session, packets) = Session::start(first, DEFAULT_QUEUE_CAPACITY).unwrap();
    let before: Vec<_> = packets.iter().take(3).collect();
    let paused = session.pause();
    assert_eq!(paused.state, SessionState::Paused);
    assert!(!open.load(Ordering::SeqCst), "the source is released");
    assert!(packets.recv().is_err(), "nothing follows");
    assert_eq!(session.stats(), paused);
    std::thread::sleep(Duration::from_millis(30));

    let packets = session
        .resume(Fake::new(2, Some(1)), DEFAULT_QUEUE_CAPACITY)
        .unwrap();
    assert_eq!(session.stats().state, SessionState::Running);
    let after: Vec<_> = packets.iter().take(2).collect();
    assert_eq!(after.iter().map(|p| p.seq).collect::<Vec<_>>(), [4, 5]);
    assert!(after[0].at >= before[2].at + Duration::from_millis(30));
    let stats = session.stop();
    assert_eq!(stats.session_id, paused.session_id);
    assert_eq!(stats.received_packets, 5);
    assert_eq!(stats.received_bytes, 50);
    assert_eq!(stats.kernel_drops, Some(5));
    assert_eq!(stats.skipped_frames.unwrap().ipv6, 4);
}

#[test]
fn a_count_that_one_source_does_not_know_is_unknown() {
    let (mut session, _packets) =
        Session::start(Fake::new(0, Some(4)), DEFAULT_QUEUE_CAPACITY).unwrap();
    session.pause();
    let _packets = session
        .resume(Fake::new(0, None), DEFAULT_QUEUE_CAPACITY)
        .unwrap();
    assert_eq!(session.stats().kernel_drops, None);
}

#[test]
fn only_a_paused_session_can_go_on() {
    let start = || Session::start(Fake::new(0, None), DEFAULT_QUEUE_CAPACITY).unwrap();
    let (mut session, _packets) = start();
    let running = session.resume(Fake::new(0, None), DEFAULT_QUEUE_CAPACITY);
    assert_eq!(running.err(), Some(CaptureError::WorkerFailed));
    assert_eq!(session.stats().state, SessionState::Running);
    session.stop();
    let stopped = session.resume(Fake::new(0, None), DEFAULT_QUEUE_CAPACITY);
    assert_eq!(stopped.err(), Some(CaptureError::WorkerFailed));

    let (mut session, _packets) = start();
    session.pause();
    assert_eq!(session.stop().state, SessionState::Stopped);

    let (mut session, _packets) = start();
    session.pause();
    let error = CaptureError::PermissionDenied;
    let failed = SessionState::Failed {
        error: error.clone(),
    };
    assert_eq!(session.fail(error).state, failed);
    assert_eq!(session.pause().state, failed, "a failure is not hidden");
}
