//! Repeated starts and stops of the test generator. The only test in this file, because it
//! counts the open files and threads of its whole process. Every datagram stays on
//! 127.0.0.1.

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use trace_capture::generator::{Generator, GeneratorDesk, GeneratorState, StopReason};
use trace_capture::relay::MacGate;

const LOCALHOST: Ipv4Addr = Ipv4Addr::LOCALHOST;
const WAIT: Duration = Duration::from_secs(5);

/// Plans, confirms and starts a signal of ten minutes, through the gate of the app.
fn begin(desk: &mut GeneratorDesk, port: u16) -> Generator {
    let request = json!({
        "source": "127.0.0.1", "destination": "127.0.0.1", "destinationPort": port,
        "signal": {
            "cameraId": 7, "panDeg": 0, "tiltDeg": 0, "rollDeg": 0,
            "xMm": 0, "yMm": 0, "zMm": 0, "zoomRaw": 0, "focusRaw": 0,
            "pattern": { "kind": "FIXED" }, "rate": 120, "seconds": 600,
        },
    });
    let plan = desk.plan(1, serde_json::from_value(request).unwrap());
    let prepared = desk.prepare(&plan.unwrap().token).unwrap();
    Generator::start(prepared).unwrap()
}

/// Open files, sockets among them, and threads of this process.
fn resources() -> (usize, i32) {
    let files = std::fs::read_dir("/dev/fd").unwrap().count();
    // SAFETY: the struct is plain integers, and the call gets its exact size.
    let threads = unsafe {
        let mut info: libc::proc_taskinfo = std::mem::zeroed();
        let size = size_of::<libc::proc_taskinfo>() as libc::c_int;
        let used = libc::proc_pidinfo(
            std::process::id() as libc::c_int,
            libc::PROC_PIDTASKINFO,
            0,
            (&raw mut info).cast(),
            size,
        );
        assert_eq!(used, size);
        info.pti_threadnum
    };
    (files, threads)
}

/// The resources, once they are the expected ones. macOS counts a joined thread for a
/// moment longer.
fn settled(expected: (usize, i32)) -> (usize, i32) {
    let deadline = Instant::now() + WAIT;
    while resources() != expected && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    resources()
}

#[test]
fn a_hundred_starts_and_stops_leave_no_socket_and_no_thread() {
    let receiver = UdpSocket::bind((LOCALHOST, 0)).unwrap();
    receiver.set_read_timeout(Some(WAIT)).unwrap();
    let port = receiver.local_addr().unwrap().port();
    let mut desk = GeneratorDesk::new(MacGate::default());
    let idle = resources();
    let mut sources = Vec::new();
    let mut buffer = [0; 64];
    for cycle in 0..100 {
        let mut generator = begin(&mut desk, port);
        if cycle == 0 {
            assert_eq!(
                resources(),
                (idle.0 + 1, idle.1 + 2),
                "the count sees a signal"
            );
        }
        let source = generator.status().source_port;
        sources.push(source);
        let (length, from) = receiver.recv_from(&mut buffer).unwrap();
        assert_eq!((length, buffer[0]), (29, 0xD1));
        assert_eq!(from, SocketAddr::from((LOCALHOST, source)));

        // Every other one ends by its drop, as at a reload of the page.
        if cycle % 2 == 0 {
            let ended = generator.stop(StopReason::Requested);
            let reason = StopReason::Requested;
            assert_eq!(ended.state, GeneratorState::Stopped { reason });
            assert_eq!(ended.send_errors, 0);
        }
        drop(generator);
        // What was sent before the stop has arrived. Nothing follows.
        receiver.set_nonblocking(true).unwrap();
        while receiver.recv(&mut buffer).is_ok() {}
        thread::sleep(Duration::from_millis(20));
        assert!(receiver.recv(&mut buffer).is_err(), "sent after the stop");
        receiver.set_nonblocking(false).unwrap();
    }
    let after = settled(idle);
    println!("(files, threads): idle {idle:?}, after 100 cycles {after:?}");
    assert_eq!(after, idle);
    for source in sources {
        UdpSocket::bind((LOCALHOST, source)).expect("the sending port is free");
    }
}
