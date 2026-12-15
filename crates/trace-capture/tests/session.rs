//! Session life cycle. Kept to one test so no other test changes the thread count.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};

use trace_capture::CaptureError;
use trace_capture::session::{Arrival, DEFAULT_QUEUE_CAPACITY, Session, SessionState, Source};
use trace_capture::udp::{UdpConfig, UdpSource};

/// Threads of this process, as counted by the kernel.
fn thread_count() -> i32 {
    let size = size_of::<libc::proc_taskinfo>() as i32;
    // SAFETY: proc_taskinfo is plain data, and the kernel writes at most `size` bytes.
    unsafe {
        let mut info: libc::proc_taskinfo = std::mem::zeroed();
        let written = libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDTASKINFO,
            0,
            (&raw mut info).cast(),
            size,
        );
        assert_eq!(written, size);
        info.pti_threadnum
    }
}

/// The kernel may list a joined thread for a moment longer.
fn expect_threads(expected: i32) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while thread_count() != expected {
        assert!(
            Instant::now() < deadline,
            "{} threads, expected {expected}",
            thread_count()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn udp_session() -> Session {
    let source = UdpSource::bind(&UdpConfig {
        bind: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0),
        interface: None,
    })
    .unwrap();
    Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap().0
}

struct Broken(fn() -> CaptureError);

impl Source for Broken {
    fn receive(&mut self) -> Result<Option<Arrival>, CaptureError> {
        Err((self.0)())
    }

    fn kernel_drops(&self) -> Option<u64> {
        Some(7)
    }
}

#[test]
fn every_worker_ends_with_its_session() {
    let before = thread_count();

    let mut sessions: Vec<Session> = (0..8).map(|_| udp_session()).collect();
    expect_threads(before + 8);
    let mut ids: Vec<u64> = sessions.iter().map(|s| s.stats().session_id).collect();
    ids.dedup();
    assert_eq!(ids.len(), 8, "each session has its own ID");

    // Half are stopped, twice; the other half are only dropped.
    for session in &mut sessions[..4] {
        let begun = Instant::now();
        assert_eq!(session.stop().state, SessionState::Stopped);
        assert!(begun.elapsed() < Duration::from_secs(1));
        assert_eq!(session.stop().state, SessionState::Stopped);
    }
    expect_threads(before + 4);
    drop(sessions);
    expect_threads(before);

    // A source that fails, or panics, must not look like a running or stopped session.
    let failure = CaptureError::SocketFailed { os_error: Some(50) };
    let cases: [(fn() -> CaptureError, CaptureError); 2] = [
        (
            || CaptureError::SocketFailed { os_error: Some(50) },
            failure,
        ),
        (
            || panic!("expected by this test"),
            CaptureError::WorkerFailed,
        ),
    ];
    for (fail, error) in cases {
        let (mut session, packets) = Session::start(Broken(fail), DEFAULT_QUEUE_CAPACITY).unwrap();
        assert!(packets.recv().is_err(), "the receiver must disconnect");
        let stats = session.stop();
        assert_eq!(stats.state, SessionState::Failed { error });
        assert_eq!(stats.kernel_drops, Some(7));
    }
    expect_threads(before);
}
