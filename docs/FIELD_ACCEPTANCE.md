# Field MVP acceptance — only active matrix

PASS requires real evidence, command/date/environment; FAIL/BLOCKED/NOT_RUN separate. Mock only proves mock scope. No real OS mutations or field probes from autonomous loop. Native hardware checks are human-authorized in isolated network.

| ID | Candidate check |
|---|---|
| C01 | Actual macOS ARM64 build and launch, offline runtime, screenshots 1440x900/1280x800 matching approved UI, no clipped primary controls. |
| C02 | Native NIC enumeration, real OS readback matches, USB removal behavior tested (simulated removal separate from H01), unknown/permission error handled. |
| C03 | Safe restricted adapter manager implemented; static/DHCP validated plans, stale identity, backup/rollback, readback, authorization, no arbitrary shell. Mock OS mutations and security tests; real changes H02. If write path locked/unimplemented, FAIL/BLOCKED. |
| C04 | Profile CRUD/restart with 3 different CIDRs and ports, invalid input rejected, no OS change when editing. |
| C05 | On-link scan planning, bounded ARP/ICMP, permission confirmation, cancellation and unknown states; actual authorized loopback/local test where applicable. |
| C06 | Real local UDP socket receive on arbitrary ports, endpoint and bind conflicts, actual macOS pcap provider/permission path, independent fixture parse. |
| C07 | D1 independent positive/negative fixtures incl signed 24-bit boundaries, checksum/length/header, malformed/random payload robust, multi-stream identity. |
| C08 | Real local UDP events flow to UI; actual packet values, raw bytes, rate/last seen/jitter/errors, filtering and stale/quiet states; fake clock for metrics only. |
| C09 | Diagnostics distinguish observation, inference, receiver host and app consumption; mirror/TAP guidance. |
| C10 | Local log/packet export, size cap/disk error, JSON/CSV safe; no invented raw frames for socket provider. |
| C11 | Demo/live isolation, no simulated live data, no unauthorized network writes or sends, no arbitrary elevated IPC, no telemetry. |
| C12 | Restart, shutdown, hotplug/stale state handling, build/test logs and actual runnable path, quickstart/manual recovery, unresolved limitations. |
| C13 | Secondary IPv4 add, removal and recovery on a mock adapter: original address and DHCP kept, conflicts, permission denied, partial failure, adapter swap, app restart. |
| C14 | Real loopback sender → app receive and relay → separate receiver: original bytes, datagram count, source, sender filter, nothing sent while off, port conflict, loop prevention, nothing sent after stop, port reuse. Loopback exception not reachable in production. |
| C15 | Six-axis decoding and display: valid, corrupted, negative, boundary, multi-camera and no-signal input, including the 29-byte vector in the addendum; coordinates hidden 1.5 s after the last valid D1. |
| C16 | Existing profile compatibility, logs and export, relay off after restart, UI states and diagnostics. Local TX is never reported as destination receipt. |
| C17 | (v0.2) Profile import and export from the screen: preview, duplicate names, damaged and malicious files change nothing, existing profiles kept, no new file permission. |
| C18 | (v0.2) IPv4 route table, route lookup and ARP cache agree with `netstat`, `route` and `arp`; nothing is sent; stale or missing entries are not called offline. |
| C19 | (v0.2) Continuous ping and TCP check: approval, on-link only, limits, cancel, open, refused, timeout and unreachable kept apart, no payload sent. |
| C20 | (v0.2) Capture health: every drop counter separate, unknown never shown as zero, permission and no-packet guidance. |
| C21 | (v0.2) Configuration snapshots and comparison: real read, changes found by identity, unknown kept, nothing written to the OS. |
| C22 | (v0.2) Free-D generator: independent D1 vectors, off by default, approval, unicast on-link or 127.0.0.1 only, rate and time limits, every stop reason, never together with a relay, no replay of received data, real loopback delivery. |
| C23 | (v0.2) No regression of C01–C16, old files still load, arm64 release build and launch. |
| C24 | (v0.3) One-line explanation on every listed screen, Korean and English, Free-D capture explained. |
| C25 | (v0.3) Saved diagnoses recognised and shown as saved, read only, bad files refused with a reason, version 1 still readable. |
| C26 | (v0.3) Event log: each state change once, four kinds with a filter, 500-entry limit with dropped count, saved with the diagnosis, nothing sent. |
| C27 | (v0.3) No regression of C01–C23, arm64 release build and launch. |

## Hardware checks — separate status
- H01: Actual M4 + physical Ethernet adapter, link, interface identity, disconnect/reconnect.
- H02: On isolated authorized Ethernet with local console, change to approved static IPv4 and back to prior config/DHCP; verify other NIC connectivity/routes, rollback and recovery. No production or remote-management adapter. If unsafe, do not run; mark BLOCKED.
- H03: Actual device or separate physical test PC reachable; user-approved discovery; Direct UDP valid D1 on chosen port, compare with independent capture; actual pcap point verification where permitted.
- H04: Actual target G-KA/SEEDER/XR source as applicable; operator alone moves robot; validate observed position/rotation/lens/rate and missing stream behavior. Record tested device only.
- H05: Verify actual field topology/capture visibility and receiver/app state separately; compare with independent Wireshark or operator confirmation, record unknowns. No assumption that third-party unicast is visible.
- H06: On an approved site adapter, the operator adds a secondary IP and restores the original state; original address, gateway, DNS and default route verified before and after.
- H07: Actual XR BOX → TRACE relay → Disguise: receipt and application response confirmed at the destination, separately from TRACE's TX counter.
- H08: (v0.2) Two Macs on an isolated wired network: the generator on one, Direct UDP on the other; identical values and packet count within the stated limits. This does not replace H04.

FIELD_READY is only for the actually tested hardware and workflow when C01–C16 and H01–H07 pass. Not a universal compatibility or safety certification. No fake proof. If blocked, use macOS network settings/Wireshark as fallback.
