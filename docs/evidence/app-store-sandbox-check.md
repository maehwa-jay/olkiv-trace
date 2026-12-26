# Mac App Store: which TRACE features work in the App Sandbox

Date: 2026-12-26. macOS 26.5.2, arm64. Build: trace-cli 0.3.0 (same `trace-net` and `trace-capture` code as the app).

Method: one copy of `trace-cli` unsandboxed, one inside a minimal `.app` signed ad hoc with
`com.apple.security.app-sandbox`, `network.client` and `network.server` (what a Mac App Store build would get).
The sandbox was active (a container was created). Only 127.0.0.1 was sent to. No setting was changed.

| Feature | Code path | Sandboxed result |
|---|---|---|
| Adapter list, saved macOS settings, snapshot | getifaddrs, SCDynamicStore, SCPreferences (read) | WORKS, output byte-identical to unsandboxed |
| IPv4 routes, ARP table | sysctl NET_RT_DUMP / NET_RT_FLAGS | WORKS, identical |
| Route to an address | PF_ROUTE raw socket | WORKS, identical |
| DNS servers | SCDynamicStore | WORKS, identical |
| Ping, device scan | ICMP over SOCK_DGRAM | WORKS (127.0.0.1 replied) |
| Direct UDP capture (Free-D) | UDP socket | WORKS (5 of 5 packets on 127.0.0.1) |
| TCP port check, test signal, UDP relay | ordinary TCP/UDP sockets | NOT TESTED; same socket kinds as above, expected to work with network.client/server |
| Passive capture | libpcap on /dev/bpf* | FAILS: "/dev/bpf0: Operation not permitted". Unsandboxed it also needs root, and App Review 2.4.5(v) forbids asking for root |
| IP change, secondary IP | SCPreferencesCreateWithAuthorization + commit/apply | NOT TESTED (it needs an administrator password dialog). Apple's sandbox documentation lists configuring network settings as restricted; on the forums Apple DTS answered "No" for VLAN changes from a sandboxed app and said the sandbox question decides it |
| Which program owns a port | proc_pidinfo of other processes | NOT TESTED; if blocked, only that hint is lost |
| Recordings and diagnoses | app data folder | works, but the folder moves into the app's container |

## Decision (2026-12-26)

Without IP changes the app loses its main field use, so the Mac App Store edition is dropped.
TRACE is distributed from https://trace.olkivlabs.io as a Developer ID signed, notarized DMG with every feature.
The site, captions and promo no longer mention the App Store.
