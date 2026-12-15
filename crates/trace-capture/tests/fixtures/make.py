#!/usr/bin/env python3
"""Writes the pcap fixtures next to this file. Every header byte is spelled out here,
independently of the Rust parser. Addresses are from 192.0.2.0/24 (documentation only).
IP and UDP checksums are zero, which the parser and tcpdump both accept."""
import struct
from pathlib import Path

HERE = Path(__file__).resolve().parent

# 0x40 - (0xD1 + 0x07) = -0x98 = 0x68 (mod 256)
D1 = bytes.fromhex("D107") + bytes(26) + bytes.fromhex("68")
SRC = bytes([192, 0, 2, 10])
DST = bytes([192, 0, 2, 20])
MACS = bytes.fromhex("020000000002 020000000001")


def udp(payload, port=40000, length=None):
    length = 8 + len(payload) if length is None else length
    return struct.pack(">HHHH", 50000, port, length, 0) + payload


def ip(body, protocol=17, options=b"", flags_offset=0, total=None, first=None):
    header = 20 + len(options)
    first = 0x40 | header // 4 if first is None else first
    total = header + len(body) if total is None else total
    return (
        struct.pack(">BBHHHBBH", first, 0, total, 1, flags_offset, 64, protocol, 0)
        + SRC + DST + options + body
    )


def ether(body, kind="0800"):
    return (MACS + bytes.fromhex(kind) + body).ljust(60, b"\xEE")  # visible padding


def write(name, link, frames, order="<"):
    """A frame is bytes, or (bytes, size on the wire) when the capture cut it."""
    data = struct.pack(order + "IHHiIII", 0xA1B2C3D4, 2, 4, 0, 0, 262144, link)
    for index, frame in enumerate(frames):
        frame, wire = frame if isinstance(frame, tuple) else (frame, len(frame))
        # Frames are 20 ms apart.
        data += struct.pack(order + "IIII", 1_700_000_000, index * 20_000, len(frame), wire)
        data += frame
    (HERE / name).write_bytes(data)


plain = ip(udp(D1))
write("ethernet.pcap", 1, [
    ether(plain),
    ether(ip(udp(b"hi", 40001))),                        # padded to 60 bytes
    ether(ip(udp(D1, 40002), options=b"\x01\x01\x01\x00")),
    ether(ip(udp(b"", 40003))),
    ether(ip(udp(b"x" * 1472, 40004))),                  # fills a 1500-byte MTU
])
write("vlan.pcap", 1, [
    ether(plain, "8100 0005 0800"),
    ether(plain, "88A8 0064 8100 0005 0800"),
    ether(plain, "9100 0064 8100 0005 0800"),
    ether(bytes(28), "8100 0005 0806"),                  # tagged ARP
])
v6 = bytes.fromhex("6000000000081140") + bytes(32) + udp(b"")
# DLT_NULL: address family in the byte order of the capturing host.
write("loopback.pcap", 0, [
    bytes.fromhex("02000000") + plain,
    bytes.fromhex("00000002") + plain,
    bytes.fromhex("1E000000") + v6,                      # 30, AF_INET6 on macOS
    bytes.fromhex("07000000") + plain,                   # some other family
])
# DLT_LOOP: address family always big-endian. This file is big-endian too.
write("loop_big_endian.pcap", 108, [bytes.fromhex("00000002") + plain], ">")
write("raw_ip.pcap", 101, [plain, v6])                   # LINKTYPE_RAW

write("issues.pcap", 1, [
    ether(ip(udp(b"ok", 40001))),
    ether(ip(udp(b"a" * 24, length=2008), flags_offset=0x2000)),  # first fragment
    ether(ip(b"a" * 24, flags_offset=0x0004)),           # last fragment, offset 32
    (ether(plain)[:50], 71),                             # cut inside the payload
    (ether(plain)[:30], 71),                             # cut inside the IPv4 header
    ether(ip(udp(b"hi", length=7))),                     # shorter than its own header
    ether(ip(udp(b"hi", length=20))),                    # reaches into the padding
    ether(ip(udp(b"hi"), total=1000)),                   # longer than the frame
    ether(ip(udp(b"hi"), first=0x44)),                   # 16-byte IPv4 header
    ether(v6, "86DD"),
    ether(ip(bytes(20), protocol=6)),                    # TCP
    ether(bytes(28), "0806"),                            # ARP
])
write("unsupported_link.pcap", 113, [bytes(16) + plain])  # Linux "cooked" capture
