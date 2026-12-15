# Task 6 — libpcap provider and frame parser

Date: 2026-12-16 00:34 KST. macOS 26.5.2 (25F84), arm64, Darwin 25.5.0. System libpcap 1.10.1.

**No live packet has been captured.** `/dev/bpf*` is root-only on this Mac and no sudo was used. The live
path is proven only up to the permission error.

| Part | Label |
|---|---|
| Opening real interfaces, below | REAL |
| `crates/trace-capture/tests/pcap.rs`, the unit tests in `src/pcap.rs`, `trace-cli read` | FIXTURE |
| `crates/trace-capture/tests/session_frames.rs` | MOCK source |

## REAL: opening an interface
Run as uid 501.

```
$ ls -l /dev/bpf0
crw-------  1 root  wheel  0x17000000 12월 15 21:09 /dev/bpf0
$ target/debug/trace-cli capture en0 --seconds 1       (the same for en8, lo0 and utun0)
{"code":"PERMISSION_DENIED"}
exit 1
$ target/debug/trace-cli capture nope9
{"code":"INTERFACE_NOT_FOUND","name":"nope9"}
exit 1
$ tcpdump -i en0 -c 1
tcpdump: en0: You don't have permission to capture on that device
((cannot open BPF device) /dev/bpf0: Permission denied)
```

## Checks
`bash scripts/check.sh` exit 0: 87 Rust tests, 3 UI tests. The `trace-capture` and `trace-cli` tests also
passed 5 times in a row. 22 deliberate code changes, one at a time, were all caught. One was missed at
first, a UDP length that reaches into the Ethernet padding; the fixture was corrected to cover it.

| Done when | Fixture or test |
|---|---|
| Ethernet | `ethernet.pcap`: padding, IP options, empty and 1472-byte payloads |
| VLAN | `vlan.pcap`: 802.1Q, 802.1ad and 0x9100 with an inner tag |
| Loopback | `loopback.pcap` (both byte orders), `loop_big_endian.pcap` |
| Raw IP | `raw_ip.pcap` |
| Fragmented, truncated, malformed, IPv6, not UDP | `issues.pcap` |
| Unsupported link type | `unsupported_link.pcap`: `UNSUPPORTED_LINK_TYPE` with the number 113 |
| Filter validation | `filters_are_checked_without_a_capture`, `filters_with_names_are_refused_before_libpcap_sees_them` |
| Typed permission error | `a_real_interface_opens_or_reports_missing_permission` |
| Robustness | 100,000 random frames, and one frame cut at every byte |

The fixtures are written by `tests/fixtures/make.py`, which shares no code with the Rust parser.

## Cross-check with `tcpdump -r`
`tcpdump_reads_the_same_datagrams` compares addresses, ports and payload length of every IPv4 UDP datagram
in the Ethernet, VLAN, loopback and raw IP fixtures. They are identical. For `issues.pcap`
(`tcpdump -nn -t -r` beside `trace-cli read`):

| # | tcpdump | trace-cli |
|---|---|---|
| 1 | `192.0.2.10.50000 > 192.0.2.20.40001: UDP, length 2` | the same datagram |
| 2 | `UDP, length 2000` | `FRAGMENTED` (first fragment, 24 bytes present) |
| 3 | `ip-proto-17` | `FRAGMENTED` (last fragment) |
| 4 | `UDP, length 29` | `TRUNCATED` (50 of 71 bytes captured) |
| 5 | `[\|ip]` | `TRUNCATED` |
| 6 | `truncated-udplength 7` | `MALFORMED` |
| 7 | `UDP, bad length 12 > 2` | `MALFORMED` |
| 8 | `truncated-ip - 954 bytes missing!` | `MALFORMED` |
| 9 | `bad-hlen 16` | `MALFORMED` |
| 10 | `IP6 ::.50000 > ::.40000: UDP, length 0` | `IPV6` |
| 11 | `tcp 20` | `OTHER_PROTOCOL` |
| 12 | `ARP` | `OTHER_PROTOCOL` |

tcpdump prints the claimed length in rows 2 and 4. TRACE reports no datagram there, because the payload is
not complete.

## Behaviour to know
- Filters accept only keywords and numbers. libpcap would resolve any other word, possibly with a DNS query.
  Names such as `port domain` and escapes such as `\ip` are therefore refused.
- The filter `udp` does not match VLAN-tagged frames. This is how BPF works. Without a filter they are seen.
- Packet times come from the kernel, because libpcap hands packets over in groups. Reading times would
  distort pps and jitter.
- IP and UDP checksums are not verified. The VLAN ID is not shown.

## Limits
- Reception, the kernel drop counter, promiscuous mode, timeouts on a silent interface and unplugging
  during a capture are untested on a live interface. Kernel drops are tested only through a mock source.
- pcapng reading is left to libpcap and has no fixture here.
