# PRD — OLKIV TRACE FIELD_MVP (Ralph task list)

`MASTER_PROMPT.md` is the only scope and contract. This file only splits it into iteration-sized tasks. If they conflict, `MASTER_PROMPT.md` wins.

Problem: a field engineer must confirm, offline on an Apple Silicon Mac, the wired link, IP settings, reachable devices and real Free-D data for a robot arm / XR Box, without mistaking a guess for a measurement.

## Agent Operating Rules

1. Do exactly ONE task per iteration: the first `- [ ]` in the list. Then stop.
2. If `git log` or `progress.md` shows a `wip:` attempt at that task, continue from it. Do not restart.
3. Run every **Done when** check yourself and read the output. Run the full existing test suite too; do not break earlier tasks.
4. On success, in ONE commit: the code, the task marked `- [x]`, and a new row in the `progress.md` table (iteration, milestone, work, test command and result, evidence path, blocker, next action). Update the C01–C12 lines only with evidence you produced. Message: `feat: task <n> — <summary>`.
5. On failure, leave the task `- [ ]`, add a `progress.md` row starting `TASK <n> ATTEMPT FAILED` with the exact error, and commit as `wip: task <n> — <reason>`.
6. If `progress.md` already has an `ATTEMPT FAILED` row for this task with the same blocker, mark it `- [!]`, describe the blocker and the manual solution in `BLOCKED_REPORT.md`, and commit. A blocked task is not a pass.
7. Never edit a **Done when** line, add or remove tasks, delete or skip a test, or weaken an assertion to get a pass.
8. Evidence goes in `docs/evidence/` as text or PNG, with the command, date and OS version. Label each item `REAL`, `LOOPBACK`, `FIXTURE` or `MOCK`. A mock proves only the mock's scope.
9. Never change a real NIC, route, firewall or driver. No sudo. Never send a probe to any address other than 127.0.0.1. Never run the app's real adapter-write path, including through UI automation. Reading OS state is fine.
10. Stop any process you start, by its PID. Project dependencies through npm and cargo are approved, with lockfiles committed. System-wide installs are not.

## Architecture decisions

- Cargo workspace: `crates/trace-core` (pure: D1 decoder, metrics, rules, profile validation, scan planning), `crates/trace-net` (NIC and route reads, probes, adapter transaction), `crates/trace-capture` (UDP, pcap, sessions, recording), `crates/trace-cli` (headless use of the same crates), `src-tauri` (thin typed commands). UI in `src/`, React + TypeScript + Vite + Zustand, npm.
- All shared types are defined in Rust and mirrored in `src/lib/contracts.ts`. Errors are typed codes, never bare strings. Unknown is its own value, never false or zero.
- Capture threads push to bounded queues. Kernel drops, app queue drops and UI history eviction are three separate counters. The UI receives batches at 10 Hz.
- Adapter writes: run inside the unprivileged app through the SystemConfiguration API with `SCPreferencesCreateWithAuthorization`, so macOS shows its own administrator dialog. No root GUI, helper script, shell or password handling. The OS writer sits behind a Rust trait; every test uses a mock. Record this in `docs/adr/`.
- Passive capture: system libpcap. `/dev/bpf*` is root-only on this Mac, so `PERMISSION_DENIED` is an expected state with clear help text, while Direct UDP keeps working.
- ICMP uses the unprivileged `SOCK_DGRAM` ICMP socket bound to the chosen interface (`IP_BOUND_IF`). ARP evidence is read from the OS neighbour table after an approved probe.
- UI strings live in resource files, English default plus Korean. Design tokens come from `design/OLKIV_TRACE_Studio.html`. Reserved menus (Tracking pose, Test generator) are visibly disabled.
- Live is the default mode and starts empty. Demo is an explicit switch, always badged `SIMULATED DATA`, and shares no state with Live.

## Tasks

- [x] 1. (F0) Record the host and toolchain in `docs/evidence/`. Create the Cargo workspace, a Tauri 2 app and the React/TypeScript/Vite UI that opens an empty window with the design tokens. Commit lockfiles. Add `scripts/check.sh`, which runs rustfmt check, clippy with warnings as errors, all Rust tests, typecheck, UI tests and the UI build.
      **Done when:** `bash scripts/check.sh` exits 0, and `cargo build -p` for the Tauri crate succeeds with `file` reporting an arm64 Mach-O binary.
- [x] 2. (F2) Free-D D1 decoder in `trace-core`, per MASTER_PROMPT section 4, plus `trace-cli decode <hex>`. Fixtures are hand-computed byte vectors with their arithmetic in comments, not encoder output.
      **Done when:** tests pass for the zero vector ending `6E`, ±1 degree, ±1 mm, signed 24-bit minimum and maximum, unsigned zoom/focus maximum, camera IDs 0 and 255, wrong length, wrong header, wrong checksum, and 100,000 random payloads without a panic.
- [x] 3. (F2) Stream identity and metrics in `trace-core`: pps, last seen, interarrival jitter, checksum errors, stale/quiet/recovered, moving/static, and gap estimates only when an expected rate is set. The stream key follows MASTER_PROMPT section 4.
      **Done when:** fake-clock tests cover steady, irregular, silent and recovered streams, known jitter values, and the same camera ID from two sources staying separate; no API or label claims packet loss or latency.
- [x] 4. (F1) Read-only NIC inventory in `trace-net`: BSD name, service name, MAC, IPv4/prefix, DHCP/static/unknown, link, speed, gateway, default route, kind (ethernet, wifi, vpn, virtual), and a stable fingerprint. Add `trace-cli nics --json`.
      **Done when:** parser tests pass with fixtures for renamed, duplicate, disabled and Korean service names, and a saved `REAL` comparison shows the CLI output agreeing with `ifconfig` and `networksetup -getinfo` for every service present.
- [ ] 5. (F2) Direct UDP provider and session engine in `trace-capture`: any address and port, bounded queue, drop counters, start/stop, bind-conflict error, and destination shown as unknown when the OS does not report it. Add `trace-cli listen`.
      **Done when:** loopback tests over real sockets receive D1 and non-D1 packets on three different ports, report `BIND_FAILED` on a conflict, count drops truthfully when the consumer is stalled, and join all threads on stop.
- [ ] 6. (F2) libpcap provider and link/IP/UDP parser: Ethernet, VLAN, loopback and raw IP link types; fragmented, truncated and unsupported frames reported by reason; BPF filter validation; kernel drop counters; typed permission error. Add offline pcap reading.
      **Done when:** tests pass on committed pcap fixtures for each of those cases, with at least one fixture cross-checked against `tcpdump -r` output, and opening a real interface returns either packets or `PERMISSION_DENIED` without a crash, saved as `REAL` evidence.
- [ ] 7. (F1) Field profiles in `trace-core` with atomic local storage: name, NIC reference, IPv4/CIDR, target IP, ports, expected rate, camera ID, aliases. Create, read, update, delete, import, export. No production default addresses.
      **Done when:** tests save three profiles with different CIDRs and ports, reload them in a new store instance, reject invalid addresses, prefixes and ports, recover from a corrupt file without losing it, and show that no profile code can reach the adapter writer.
- [ ] 8. (F0) Tauri commands and batched events over the crates from tasks 2–7, with matching TypeScript contracts. Minimal capabilities, strict CSP, no shell plugin, no arbitrary file access.
      **Done when:** `scripts/check.sh` passes with command-level tests, including invalid input and stale session IDs, and a test asserts that the capability files grant no shell or unrestricted filesystem permission.
- [ ] 9. (F2) Capture workspace UI matching `design/OLKIV_TRACE_Preview.png`: toolbar, navigation, metrics, rate graph, virtualized packet table with filters, stable Inspector with raw hex, status bar, resizable panels. Display pause is separate from capture stop. Explicit empty, permission-denied, disconnected, stale and malformed states.
      **Done when:** Playwright tests pass at 1440x900 and 1280x800 with saved screenshots and no clipped primary controls, the Inspector keeps the selected packet while new ones arrive, non-D1 packets show no transform or checksum pass, and Live mode with no capture shows no numbers.
- [ ] 10. (F2) End-to-end live slice: real loopback UDP through the running native app to its UI state, with a bounded debug log of what the UI received. The D1 sender is a test fixture limited to 127.0.0.1.
      **Done when:** a script launches the built app, sends known D1 packets at about 60 pps to an arbitrary port, shows from app output that the decoded values, pps and endpoint match what was sent, and stops everything it started; the result is saved as `LOOPBACK` evidence.
- [ ] 11. (F1) Scan and ping engine: approval token required, on-link range check on the chosen NIC, at most 256 addresses, 20 probes per second and 8 in flight, timeout, cancel, ARP and ICMP evidence. No reply means unknown.
      **Done when:** fake-transport tests prove every limit, cancellation, refusal of off-link and gateway-routed targets, and refusal without approval, and a real ping to 127.0.0.1 succeeds without root.
- [ ] 12. (F1) Network workspace UI: adapter table, adapter Inspector, profile editor, scan panel with the exact range and approval step, single-target ping, and evidence with timestamps. Wi-Fi, VPN and virtual adapters are visible but locked for writes.
      **Done when:** Playwright tests pass at both sizes with screenshots, editing a profile triggers no adapter command, and a scan cannot start without approval.
- [ ] 13. (F1) Adapter change transaction in `trace-net` against a mock OS writer: validation, subnet and VPN overlap check, default-route approval, single-use plan expiring in 60 seconds, identity re-check, durable snapshot, apply, readback, rollback with verified/failed/unknown result, and crash journal that only offers recovery.
      **Done when:** mock tests cover each step failing, expired and reused plans, adapter swapped or unplugged mid-apply, rollback success, failure and unknown, DHCP set without a lease, and refusal of Wi-Fi, VPN, virtual and multi-address adapters.
- [ ] 14. (F1) macOS SystemConfiguration writer behind the same trait, plus the change UI: current versus desired, diff, warnings, separate default-route approval, capture pause and rebind with a recorded gap, result, manual recovery steps. The writer accepts only typed static or DHCP requests for one verified physical Ethernet service.
      **Done when:** the writer compiles into the app and its request-to-dictionary mapping is tested without committing preferences, security tests show no string or argv reaches the privileged call, UI tests pass with a mock writer, and `progress.md` states that real writes are NOT_RUN pending H02.
- [ ] 15. (F2) Recording and export: pcap for libpcap sessions, a separate JSONL payload format for UDP sessions, CSV and JSON export, size cap, disk-full handling, formula-safe CSV, path validation.
      **Done when:** tests round-trip a pcap checked with `tcpdump -r`, prove UDP sessions never produce invented frames, enforce the size cap, handle a write error without a crash, and neutralize spreadsheet formulas.
- [ ] 16. (F2) Diagnostics: rules and UI that separate link, reachability, UDP observed, D1 validity, receiver host and application confirmation, each with evidence, certainty and next step, including mirror/TAP guidance. Application confirmation comes only from the operator.
      **Done when:** rule tests cover each stage as confirmed, failed and unknown, a receiver-host observation never becomes application confirmation, and UI tests with screenshots pass.
- [ ] 17. (F3) Robustness and isolation: NIC removal during capture (simulated), stale states, restart with saved profiles and layout, clean shutdown, Demo/Live separation, Korean locale, keyboard focus, and 10 streams at 60 pps over loopback for 5 minutes.
      **Done when:** automated tests pass for each item, the load run records CPU, memory, drops and throughput in evidence, and switching Demo to Live leaves no simulated value in any store.
- [ ] 18. (F3) Release build and real launch of the arm64 `.app`, without network access at run time. Capture the native window if macOS allows it; otherwise record that limit. Compare with the approved design.
      **Done when:** the release `.app` builds, launches from Finder's `open`, reports its UI as ready in its log, quits cleanly, makes no outbound connection as shown by `lsof`, and `progress.md` lists its exact path and launch command.
- [ ] 19. (F3) Independent acceptance audit. Re-run every check from scratch, compare each of C01–C12 and M01–M10 with its evidence, and set PASS, FAIL, BLOCKED or NOT_RUN. Fix small defects found. Write `docs/QUICKSTART.md` in Korean with field steps, BPF permission options, manual IP recovery and the H01–H05 procedure.
      **Done when:** `progress.md` has a verdict and evidence path for each of C01–C12, H01–H05 remain NOT_RUN, `scripts/check.sh` passes, and `TRACE_FIELD_MVP_CANDIDATE_COMPLETE` is written only if all twelve are PASS.
