//! Direct UDP over real sockets. Every packet is sent to 127.0.0.1 only.

use std::ffi::CStr;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::num::NonZeroUsize;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use trace_capture::session::{DEFAULT_QUEUE_CAPACITY, Packet, Session, SessionState};
use trace_capture::udp::{UdpConfig, UdpSource};
use trace_capture::{BindFailure, CaptureError};
use trace_core::freed::{D1Error, decode_d1};

const WAIT: Duration = Duration::from_secs(5);

/// D1, camera 1, 26 zero bytes, checksum 6E: the vector in MASTER_PROMPT section 4.
fn d1_zero() -> Vec<u8> {
    let mut payload = vec![0; 29];
    payload[0] = 0xD1;
    payload[1] = 0x01;
    payload[28] = 0x6E;
    payload
}

fn config(address: Ipv4Addr, port: u16) -> UdpConfig {
    UdpConfig {
        bind: SocketAddrV4::new(address, port),
        interface: None,
    }
}

fn bind_error(config: &UdpConfig) -> CaptureError {
    UdpSource::bind(config).err().expect("the bind must fail")
}

struct Listener {
    session: Session,
    packets: Receiver<Packet>,
    target: SocketAddrV4,
}

fn listen(config: &UdpConfig, capacity: NonZeroUsize) -> Listener {
    let source = UdpSource::bind(config).unwrap();
    let target = SocketAddrV4::new(Ipv4Addr::LOCALHOST, source.local_addr().port());
    let (session, packets) = Session::start(source, capacity).unwrap();
    Listener {
        session,
        packets,
        target,
    }
}

fn sender() -> (UdpSocket, SocketAddrV4) {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let SocketAddr::V4(address) = socket.local_addr().unwrap() else {
        unreachable!()
    };
    (socket, address)
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn three_ports_receive_d1_and_other_packets_at_once() {
    let wildcard = config(Ipv4Addr::UNSPECIFIED, 0);
    let loopback = config(Ipv4Addr::LOCALHOST, 0);
    let mut listeners =
        [&loopback, &wildcard, &loopback].map(|config| listen(config, DEFAULT_QUEUE_CAPACITY));
    let ports = listeners.each_ref().map(|listener| listener.target.port());
    assert!(ports[0] != ports[1] && ports[1] != ports[2] && ports[0] != ports[2]);

    let (socket, src) = sender();
    let largest_default = vec![0xAB; 9216];
    let payloads = [d1_zero(), b"not free-d".to_vec(), vec![], largest_default];
    for payload in &payloads {
        for listener in &listeners {
            socket.send_to(payload, listener.target).unwrap();
        }
    }

    for listener in &mut listeners {
        for (index, sent) in payloads.iter().enumerate() {
            let packet = listener.packets.recv_timeout(WAIT).unwrap();
            assert_eq!(packet.seq, index as u64 + 1);
            assert_eq!(&packet.payload, sent);
            assert_eq!(packet.flow.src, src);
            // Also for the wildcard listener: the address the sender really used.
            assert_eq!(packet.flow.dst.address, Some(Ipv4Addr::LOCALHOST));
            assert_eq!(packet.flow.dst.port, listener.target.port());
            assert_eq!(packet.flow.capture_point, "direct_udp:lo0");
            match index {
                0 => assert_eq!(decode_d1(&packet.payload).unwrap().camera_id, 1),
                _ => assert_eq!(
                    decode_d1(&packet.payload),
                    Err(D1Error::InvalidLength { actual: sent.len() })
                ),
            }
        }
        let stats = listener.session.stop();
        assert_eq!(stats.state, SessionState::Stopped);
        assert_eq!(stats.received_packets, 4);
        assert_eq!(stats.received_bytes, 29 + 10 + 9216);
        assert_eq!(stats.queue_drops, 0);
        assert_eq!(stats.kernel_drops, None, "unknown must not look like zero");
    }
}

#[test]
fn a_port_in_use_is_a_bind_failure_and_is_free_again_after_stop() {
    let mut listener = listen(&config(Ipv4Addr::LOCALHOST, 0), DEFAULT_QUEUE_CAPACITY);
    let port = listener.target.port();
    for address in [Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED] {
        let error = bind_error(&config(address, port));
        assert_eq!(
            error,
            CaptureError::BindFailed {
                reason: BindFailure::AddressInUse,
                os_error: Some(libc::EADDRINUSE),
            }
        );
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["code"], "BIND_FAILED");
        assert_eq!(json["reason"], "ADDRESS_IN_USE");
    }

    // The failed attempts must not disturb the running session.
    sender().0.send_to(b"still here", listener.target).unwrap();
    assert_eq!(
        listener.packets.recv_timeout(WAIT).unwrap().payload,
        b"still here"
    );

    listener.session.stop();
    UdpSource::bind(&config(Ipv4Addr::LOCALHOST, port)).unwrap();
}

#[test]
fn unusable_addresses_and_interfaces_are_typed_errors() {
    // TEST-NET-1 is reserved for documentation, so no interface has it.
    assert_eq!(
        bind_error(&config(Ipv4Addr::new(192, 0, 2, 1), 0)),
        CaptureError::BindFailed {
            reason: BindFailure::AddressNotAvailable,
            os_error: Some(libc::EADDRNOTAVAIL),
        }
    );
    assert_eq!(
        bind_error(&config(Ipv4Addr::new(239, 1, 2, 3), 0)),
        CaptureError::MulticastUnsupported
    );
    for name in ["nosuch0", "", "lo0\0"] {
        let error = bind_error(&UdpConfig {
            interface: Some(name.into()),
            ..config(Ipv4Addr::LOCALHOST, 0)
        });
        assert_eq!(error, CaptureError::InterfaceNotFound { name: name.into() });
    }
}

#[test]
fn a_chosen_interface_excludes_packets_from_the_others() {
    let on = |name: &str| UdpConfig {
        interface: Some(name.into()),
        ..config(Ipv4Addr::UNSPECIFIED, 0)
    };
    let loopback = listen(&on("lo0"), DEFAULT_QUEUE_CAPACITY);
    let elsewhere = listen(&on(&other_interface()), DEFAULT_QUEUE_CAPACITY);
    let (socket, _) = sender();
    socket.send_to(b"a", elsewhere.target).unwrap();
    socket.send_to(b"b", loopback.target).unwrap();

    assert_eq!(loopback.packets.recv_timeout(WAIT).unwrap().payload, b"b");
    assert_eq!(
        elsewhere.packets.recv_timeout(Duration::from_millis(300)),
        Err(RecvTimeoutError::Timeout)
    );
    assert_eq!(elsewhere.session.stats().received_packets, 0);
}

fn other_interface() -> String {
    (1..100)
        .filter_map(|index| {
            let mut name = [0 as libc::c_char; libc::IF_NAMESIZE];
            // SAFETY: the buffer has the required size; non-null means it holds a name.
            unsafe {
                (!libc::if_indextoname(index, name.as_mut_ptr()).is_null())
                    .then(|| CStr::from_ptr(name.as_ptr()).to_str().unwrap().to_owned())
            }
        })
        .find(|name| name != "lo0")
        .expect("a Mac has more than the loopback interface")
}

#[test]
fn a_stalled_consumer_loses_packets_that_are_counted() {
    const SENT: u64 = 100;
    const CAPACITY: u64 = 8;
    let mut listener = listen(
        &config(Ipv4Addr::LOCALHOST, 0),
        NonZeroUsize::new(CAPACITY as usize).unwrap(),
    );
    let (socket, _) = sender();
    // One at a time, so the kernel buffer cannot be what drops a packet.
    let mut send = |number: u64| {
        socket
            .send_to(&number.to_be_bytes(), listener.target)
            .unwrap();
        wait_until("the worker to read the packet", || {
            listener.session.stats().received_packets == number
        });
    };

    (1..=SENT).for_each(&mut send);
    let stats = listener.session.stats();
    assert_eq!(stats.state, SessionState::Running);
    assert_eq!(stats.queue_drops, SENT - CAPACITY);

    let mut expect = |number: u64| {
        let packet = listener.packets.recv_timeout(WAIT).unwrap();
        assert_eq!(packet.seq, number);
        assert_eq!(packet.payload, number.to_be_bytes());
    };
    (1..=CAPACITY).for_each(&mut expect);

    // Once there is room again, the jump in `seq` shows where the loss was.
    send(SENT + 1);
    expect(SENT + 1);
    let stats = listener.session.stop();
    assert_eq!(stats.received_packets, SENT + 1);
    assert_eq!(stats.queue_drops, SENT - CAPACITY);
    assert_eq!(listener.packets.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn queued_packets_stay_readable_after_stop() {
    let mut listener = listen(&config(Ipv4Addr::LOCALHOST, 0), DEFAULT_QUEUE_CAPACITY);
    sender().0.send_to(b"kept", listener.target).unwrap();
    wait_until("the packet", || {
        listener.session.stats().received_packets == 1
    });
    listener.session.stop();
    let kept: Vec<Packet> = listener.packets.iter().collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].payload, b"kept");
}
