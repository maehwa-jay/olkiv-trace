//! Repeated starts and stops of a relay. The only test in this file, because it counts the
//! open files and threads of its whole process. Every datagram stays on 127.0.0.1.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use trace_capture::relay::{
    MacGate, Outlet, RelayDesk, RelayError, RelayGate, RelayPath, RelayRequest, StopReason,
};
use trace_capture::session::{DEFAULT_QUEUE_CAPACITY, Session};
use trace_capture::udp::{UdpConfig, UdpSource};

const LOCALHOST: Ipv4Addr = Ipv4Addr::LOCALHOST;
const WAIT: Duration = Duration::from_secs(5);

/// Allows 127.0.0.1, unlike the app, and sends through the same socket as the app.
struct LoopbackGate;

impl RelayGate for LoopbackGate {
    fn now(&self) -> Duration {
        Duration::ZERO
    }

    fn check(&self, listen: SocketAddrV4, request: &RelayRequest) -> Result<RelayPath, RelayError> {
        Ok(RelayPath {
            listen,
            receive_interface: "lo0".into(),
            sender: LOCALHOST,
            interface: "lo0".into(),
            source: LOCALHOST,
            destination: SocketAddrV4::new(LOCALHOST, request.destination_port as u16),
        })
    }

    fn open(&self, path: &RelayPath) -> io::Result<Box<dyn Outlet>> {
        assert!(path.destination.ip().is_loopback());
        MacGate::default().open(path)
    }
}

fn socket() -> (UdpSocket, u16) {
    let socket = UdpSocket::bind((LOCALHOST, 0)).unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    let port = socket.local_addr().unwrap().port();
    (socket, port)
}

/// A capture, and what is needed to relay it.
struct Rig {
    session: Session,
    config: UdpConfig,
    desk: RelayDesk,
}

impl Rig {
    fn new() -> Self {
        let mut config = UdpConfig {
            bind: SocketAddrV4::new(LOCALHOST, 0),
            interface: None,
        };
        let source = UdpSource::bind(&config).unwrap();
        config.bind = source.local_addr();
        // Nobody reads the packets, so the queue only fills up.
        let (session, _) = Session::start(source, DEFAULT_QUEUE_CAPACITY).unwrap();
        Self {
            session,
            config,
            desk: RelayDesk::new(LoopbackGate),
        }
    }

    fn begin(&mut self, destination_port: u16) -> u16 {
        let request = RelayRequest {
            sender: LOCALHOST.to_string(),
            source: LOCALHOST.to_string(),
            destination: LOCALHOST.to_string(),
            destination_port: destination_port.into(),
        };
        let id = self.session.stats().session_id;
        let plan = self.desk.plan(id, &self.config, request).unwrap();
        let prepared = self.desk.prepare(&plan.token).unwrap();
        self.session.relay().begin(prepared).unwrap().source_port
    }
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
    let (sender, _) = socket();
    let (receiver, destination) = socket();
    let outside = resources();
    let mut rig = Rig::new();
    let idle = resources();
    let mut ports = Vec::new();
    for cycle in 0..100_u8 {
        let port = rig.begin(destination);
        ports.push(port);
        if cycle == 0 {
            let running = resources();
            assert_eq!(running, (idle.0 + 1, idle.1 + 2), "the count sees a relay");
        }
        sender.send_to(&[cycle], rig.config.bind).unwrap();
        let mut buffer = [0; 8];
        let (length, from) = receiver.recv_from(&mut buffer).unwrap();
        assert_eq!(buffer[..length], [cycle]);
        assert_eq!(from, SocketAddr::from((LOCALHOST, port)));
        let ended = rig.session.relay().stop(StopReason::Requested).unwrap();
        assert_eq!(
            (ended.sent, ended.send_errors, ended.queue_drops),
            (1, 0, 0)
        );
    }
    let after = settled(idle);
    println!("(files, threads): idle {idle:?}, after 100 cycles {after:?}");
    assert_eq!(after, idle);
    for port in ports {
        UdpSocket::bind((LOCALHOST, port)).expect("the sending port is free");
    }

    // The capture outlived all of them. Captures and their relays end together as well.
    assert_eq!(rig.session.stats().received_packets, 100);
    drop(rig);
    for _ in 0..20 {
        let mut rig = Rig::new();
        rig.begin(destination);
        rig.session.stop();
    }
    let after = settled(outside);
    println!("after 20 captures with a relay {after:?}, before them {outside:?}");
    assert_eq!(after, outside);
}
