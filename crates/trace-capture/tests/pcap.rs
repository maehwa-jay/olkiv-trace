//! libpcap provider. Fixtures come from `fixtures/make.py`, not from this crate.

use std::path::{Path, PathBuf};
use std::process::Command;

use trace_capture::CaptureError;
use trace_capture::filter::validate_filter;
use trace_capture::frame::{FrameIssue, LinkType, parse_frame};
use trace_capture::pcap::{FileRecord, PcapConfig, PcapFile, PcapSource};
use trace_core::freed::decode_d1;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read(name: &str) -> (LinkType, Vec<FileRecord>) {
    let file = PcapFile::open(&fixture(name)).unwrap();
    (file.link_type(), file.map(Result::unwrap).collect())
}

/// Destination port and payload length, or the reason there is no datagram.
fn outcomes(records: &[FileRecord]) -> Vec<Result<(u16, usize), FrameIssue>> {
    records
        .iter()
        .map(|record| match (&record.datagram, record.issue) {
            (Some(datagram), None) => Ok((datagram.dst.port(), datagram.payload.len())),
            (None, Some(issue)) => Err(issue),
            other => panic!("exactly one must be set: {other:?}"),
        })
        .collect()
}

#[test]
fn ethernet_datagrams_exclude_padding_and_ip_options() {
    let (link, records) = read("ethernet.pcap");
    assert_eq!(link, LinkType::Ethernet);
    assert_eq!(
        outcomes(&records),
        [
            Ok((40000, 29)),
            Ok((40001, 2)),
            Ok((40002, 29)),
            Ok((40003, 0)),
            Ok((40004, 1472)),
        ]
    );
    let first = records[0].datagram.as_ref().unwrap();
    assert_eq!(first.src, "192.0.2.10:50000".parse().unwrap());
    assert_eq!(first.dst, "192.0.2.20:40000".parse().unwrap());
    assert_eq!(decode_d1(&first.payload).unwrap().camera_id, 7);
    assert_eq!(records[1].datagram.as_ref().unwrap().payload, b"hi");
    // The file's own times, 20 ms apart.
    assert_eq!(records[0].unix_micros, 1_700_000_000_000_000);
    assert_eq!(records[4].unix_micros, 1_700_000_000_080_000);
}

#[test]
fn vlan_loopback_and_raw_ip_frames_hold_the_same_datagram() {
    use FrameIssue::{Ipv6, OtherProtocol};
    let d1 = Ok((40000, 29));
    for (name, link, expected) in [
        (
            "vlan.pcap",
            LinkType::Ethernet,
            vec![d1, d1, d1, Err(OtherProtocol)],
        ),
        (
            "loopback.pcap",
            LinkType::Loopback,
            vec![d1, d1, Err(Ipv6), Err(OtherProtocol)],
        ),
        ("loop_big_endian.pcap", LinkType::Loopback, vec![d1]),
        ("raw_ip.pcap", LinkType::RawIp, vec![d1, Err(Ipv6)]),
    ] {
        let (actual, records) = read(name);
        assert_eq!(actual, link, "{name}");
        assert_eq!(outcomes(&records), expected, "{name}");
        for datagram in records.iter().filter_map(|record| record.datagram.as_ref()) {
            assert_eq!(decode_d1(&datagram.payload).unwrap().camera_id, 7);
        }
    }
}

#[test]
fn unusable_frames_are_reported_by_reason() {
    use FrameIssue::*;
    let (_, records) = read("issues.pcap");
    assert_eq!(
        outcomes(&records),
        [
            Ok((40001, 2)),
            Err(Fragmented),
            Err(Fragmented),
            Err(Truncated),
            Err(Truncated),
            Err(Malformed),
            Err(Malformed),
            Err(Malformed),
            Err(Malformed),
            Err(Ipv6),
            Err(OtherProtocol),
            Err(OtherProtocol),
        ]
    );
    assert_eq!((records[3].captured_len, records[3].wire_len), (50, 71));
    assert_eq!(
        PcapFile::open(&fixture("unsupported_link.pcap")).err(),
        Some(CaptureError::UnsupportedLinkType { link_type: 113 })
    );
}

/// Every cut of a valid frame is truncated if the wire had more, and malformed if not.
#[test]
fn a_frame_cut_at_any_byte_is_never_a_datagram() {
    let (_, records) = read("vlan.pcap");
    assert_eq!(records[1].wire_len, 79);
    let bytes = std::fs::read(fixture("vlan.pcap")).unwrap();
    // File header 24, first record 16 + 75, then the second record's header.
    let frame = &bytes[24 + 16 + 75 + 16..][..79];
    assert!(parse_frame(LinkType::Ethernet, frame, 79).is_ok());
    for len in 0..79 {
        let cut = &frame[..len];
        assert_eq!(
            parse_frame(LinkType::Ethernet, cut, 79),
            Err(FrameIssue::Truncated),
            "{len}"
        );
        assert_eq!(
            parse_frame(LinkType::Ethernet, cut, len),
            Err(FrameIssue::Malformed),
            "{len}"
        );
    }
}

#[test]
fn random_frames_never_panic() {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state >> 16
    };
    let mut accepted = 0;
    for round in 0..100_000 {
        let mut frame: Vec<u8> = (0..next() % 96).map(|_| next() as u8).collect();
        let link = [LinkType::Ethernet, LinkType::Loopback, LinkType::RawIp][round % 3];
        // Half of them get valid first fields, so that the later checks are reached.
        if round % 2 == 0 {
            let (prefix, ip): (&[u8], usize) = match link {
                LinkType::Ethernet => (&[8, 0], 12),
                LinkType::Loopback => (&[2, 0, 0, 0], 0),
                LinkType::RawIp => (&[], 0),
            };
            let start = ip + prefix.len();
            if frame.len() >= start + 28 {
                frame[ip..start].copy_from_slice(prefix);
                frame[start] = 0x45;
                frame[start + 2..start + 4].copy_from_slice(&[0, 28 + next() as u8 % 64]);
                frame[start + 6..start + 8].fill(0);
                frame[start + 9] = 17;
                frame[start + 24..start + 26].copy_from_slice(&[0, next() as u8 % 64]);
            }
        }
        let wire_len = next() as usize % 128;
        if let Ok(datagram) = parse_frame(link, &frame, wire_len) {
            accepted += 1;
            assert!(datagram.payload.len() + 28 <= frame.len());
        }
    }
    assert!(accepted > 100, "only {accepted} reached the payload");
}

/// `tcpdump` is an independent parser of the same files.
#[test]
fn tcpdump_reads_the_same_datagrams() {
    for name in [
        "ethernet.pcap",
        "vlan.pcap",
        "loopback.pcap",
        "loop_big_endian.pcap",
        "raw_ip.pcap",
    ] {
        let output = Command::new("/usr/sbin/tcpdump")
            .args(["-nn", "-t", "-r"])
            .arg(fixture(name))
            .output()
            .unwrap();
        assert!(output.status.success());
        let theirs: String = String::from_utf8(output.stdout)
            .unwrap()
            .split_inclusive('\n')
            .filter(|line| line.starts_with("IP ") && line.contains(": UDP, "))
            .collect();
        let ours: String = read(name)
            .1
            .iter()
            .filter_map(|record| record.datagram.as_ref())
            .map(|datagram| {
                let dotted =
                    |address: std::net::SocketAddrV4| address.to_string().replace(':', ".");
                format!(
                    "IP {} > {}: UDP, length {}\n",
                    dotted(datagram.src),
                    dotted(datagram.dst),
                    datagram.payload.len()
                )
            })
            .collect();
        assert!(!ours.is_empty());
        assert_eq!(ours, theirs, "{name}");
    }
}

#[test]
fn damaged_and_unreadable_files_are_typed_errors() {
    let dir = std::env::temp_dir().join(format!("trace-pcap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let bytes = std::fs::read(fixture("ethernet.pcap")).unwrap();
    let cut = dir.join("cut.pcap");
    std::fs::write(&cut, &bytes[..bytes.len() - 1]).unwrap();
    let records: Vec<_> = PcapFile::open(&cut).unwrap().collect();
    assert_eq!(records.len(), 5);
    assert!(records[..4].iter().all(Result::is_ok));
    assert!(matches!(records[4], Err(CaptureError::FileInvalid { .. })));

    for content in [&b""[..], b"not a capture file, only some text"] {
        let path = dir.join("text.pcap");
        std::fs::write(&path, content).unwrap();
        let error = PcapFile::open(&path).err();
        assert!(matches!(error, Some(CaptureError::FileInvalid { .. })));
    }
    assert_eq!(
        PcapFile::open(&dir.join("missing.pcap")).err(),
        Some(CaptureError::FileUnreadable {
            os_error: Some(libc::ENOENT)
        })
    );
    assert_eq!(
        PcapFile::open(&dir).err(),
        Some(CaptureError::FileUnreadable { os_error: None })
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn filters_are_checked_without_a_capture() {
    for filter in [
        "",
        "udp",
        "udp port 40000",
        "udp and (dst port 40000 or portrange 6000-6010)",
        "not arp and host 192.0.2.10",
        "net 192.0.2.0/24",
        "net 192.0.2.0 mask 255.255.255.0",
        "ether host 02:00:00:00:00:01",
        "ether proto 0x0800",
        "udp[8] = 0xd1 and udp[4:2] = 37",
        "ip[0] & 0xf != 5",
        "vlan 5 and udp",
        "ip6 host 2001:db8::1",
        "less 100",
    ] {
        assert_eq!(
            validate_filter(filter, LinkType::Ethernet),
            Ok(()),
            "{filter}"
        );
    }
    for filter in ["udp port", "port 70000", "(udp", "udp udp", "udp\0"] {
        let result = validate_filter(filter, LinkType::Ethernet);
        assert!(
            matches!(
                result,
                Err(CaptureError::FilterInvalid { .. } | CaptureError::FilterNameNotAllowed { .. })
            ),
            "{filter}: {result:?}"
        );
    }
    // The link type matters.
    assert_eq!(validate_filter("vlan 5", LinkType::Ethernet), Ok(()));
    assert!(validate_filter("vlan 5", LinkType::RawIp).is_err());
}

/// libpcap would resolve each of these, possibly by DNS.
#[test]
fn filters_with_names_are_refused_before_libpcap_sees_them() {
    for (filter, word) in [
        ("host camera.example", "camera.example"),
        ("host cafe", "cafe"),
        ("host dead.beef", "dead.beef"),
        ("host 1-2", "1-2"),
        ("host 3com.example", "3com.example"),
        ("host 1.2.3.4.5", "1.2.3.4.5"),
        ("host 10.", "10."),
        ("host cafe:beef", "cafe:beef"),
        ("host \\udp", "\\udp"),
        ("udp port domain", "domain"),
        ("portrange a-b", "a-b"),
        ("host UDP", "UDP"),
        ("host 카메라", "카메라"),
    ] {
        assert_eq!(
            validate_filter(filter, LinkType::Ethernet),
            Err(CaptureError::FilterNameNotAllowed { word: word.into() }),
        );
    }
    // Were one of the accepted words not a keyword, libpcap would look it up here.
    for keyword in [
        "and",
        "or",
        "not",
        "src",
        "dst",
        "host",
        "net",
        "mask",
        "port",
        "portrange",
        "proto",
        "ether",
        "ip",
        "ip6",
        "arp",
        "icmp",
        "igmp",
        "tcp",
        "udp",
        "vlan",
        "broadcast",
        "multicast",
        "len",
        "less",
        "greater",
    ] {
        match validate_filter(&format!("host {keyword}"), LinkType::Ethernet) {
            Err(CaptureError::FilterInvalid { detail }) => {
                assert!(detail.contains("syntax error"), "{keyword}: {detail}");
            }
            other => panic!("{keyword}: {other:?}"),
        }
    }
}

fn config(interface: &str, filter: Option<&str>) -> PcapConfig {
    PcapConfig {
        interface: interface.into(),
        filter: filter.map(Into::into),
        promiscuous: false,
    }
}

/// Opens the real loopback interface. Whether that is permitted depends on this Mac.
#[test]
fn a_real_interface_opens_or_reports_missing_permission() {
    match PcapSource::open(&config("lo0", Some("udp"))) {
        Ok(source) => assert_eq!(source.link_type(), LinkType::Loopback),
        Err(error) => assert_eq!(error, CaptureError::PermissionDenied),
    }
    assert_eq!(
        PcapSource::open(&config("nope9", None)).err(),
        Some(CaptureError::InterfaceNotFound {
            name: "nope9".into()
        })
    );
    assert_eq!(
        PcapSource::open(&config("lo0", Some("host camera"))).err(),
        Some(CaptureError::FilterNameNotAllowed {
            word: "camera".into()
        })
    );
}
