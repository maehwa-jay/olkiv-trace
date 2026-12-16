# Task 20 — Baseline for v0.2

Date: 2026-12-16, 21:13 to 21:27 KST. macOS 26.5.2 (25F84), arm64, Apple M4 Pro. Branch `v0.2`, on commit aaf0bd8 with the
version set to 0.2.0. No feature code.

No network setting was changed and every datagram went to 127.0.0.1.

## Results
| Check | Label | Result | Output |
|---|---|---|---|
| `bash scripts/check.sh` | FIXTURE, MOCK, LOOPBACK | exit 0: 345 Rust, 92 UI unit, 158 Playwright tests. The same numbers as v0.1.0 | `task20/check-summary.txt` |
| `python3 scripts/loopback-check.py` | LOOPBACK | exit 0: 481 of 481 packets, values and endpoints identical, 59.99 pps sent | `task20/loopback-run.txt` |
| `python3 scripts/stability-check.py restart` | LOOPBACK | exit 0 | `task20/restart-run.txt` |
| `python3 scripts/stability-check.py load` | LOOPBACK | exit 0: 180,000 of 180,000 packets in 5 minutes, no app drop, CPU 29.3% of one core on average, memory 382 MB at the end | `task20/load-run.txt` |
| `python3 scripts/compare-nics.py target/debug/trace-cli` | REAL | exit 0: 143 comparisons, all agree | not saved, it lists the addresses of this Mac |
| Release build and `scripts/release-check.py launch --bundle ...` | REAL | exit 0: the bundle reports 0.2.0, two launches, no network socket, clean quit | `task20/launch.txt` |

The release build went to a folder of its own, so the v0.1.0 app in `target/release` is unchanged (SHA-256 as in
`task19-audit.md`):
`CARGO_TARGET_DIR="$PWD/target/v0.2-baseline" npx --no-install tauri build --bundles app -- --locked`.
A copy of the app that the user had open was left running.

## What v0.2 can build on
Read from the code on 2026-12-16. Nothing in this table was built in this task. "Missing command" names are
proposals; each new one also goes into `src-tauri/build.rs`, `capabilities/main.json`, the list in
`src-tauri/src/tests/permissions.rs` and `src/lib/api.ts`.

| Addendum | Exists and can be reused | Missing | Missing command |
|---|---|---|---|
| V1 profile files | `ProfileStore::export` and `import` (all or nothing, new IDs, 4 MB limit, unknown fields refused) in `trace-core/src/profile/store.rs`; commands `export_profiles`, `import_profiles` and their wrappers in `api.ts`; error texts in `errors.ts`. No screen calls them | Preview before saving: `import` parses and saves in one step. Writing the export to a file: the command returns only text, and `Folder` in `trace-capture` writes recordings only. Buttons, texts, Demo answers | `preview_profile_import`, `save_profile_export` |
| V2 routes and ARP | `macos::routes` (`NET_RT_DUMP`), `macos::neighbor` (`NET_RT_FLAGS`), `macos::is_direct` (`RTM_GET` on a routing socket) with parsers and hand-made messages as tests | `change::Route` has no gateway and no flags, and copies for single hosts are left out. `neighbor` answers for one address only and cannot tell an incomplete entry from an absent one. `is_direct` drops next hop and source address, and asks only for one interface, not for the choice of macOS | `read_routes`, `lookup_route`, `read_neighbors` |
| V3 ping and TCP | `trace_net::scan`: single-use token for 60 s, on-link check at the offer and before each probe, cancel, `Transport` trait for fakes, ICMP socket bound to the interface; cancel on page reload and quit in `main.rs` | One probe per address, so no repetition and no statistics. No TCP code. The scanner runs one job at a time, so ping, TCP check and scan have to share it or its limits | `offer_ping`, `start_ping`, `ping_report`, `offer_tcp_check`, `start_tcp_check`, `tcp_report`; `cancel_scan` can end all of them |
| V4 capture health | `SessionStats` (`queueDrops`, `kernelDrops` with `null` for unknown, `skippedFrames` by reason), `omittedPackets` in the batch, `history.evicted` in the UI, `Source::frame_link`, adapter state, `PERMISSION_DENIED` and `INTERFACE_NOT_FOUND` with texts | Link type, snaplen (262144, constant in `pcap.rs`) and source of the time stamps do not reach the UI. The skipped frames are shown only as a sum, with the reasons in a tooltip. Observation point typed by the user. One screen for all of it | none; new fields in the batch |
| V5 snapshots | `inventory::read` with fingerprints, `macos::name_servers`, `macos::routes`, `OwnedFile` (private, replaced as a whole, damaged file set aside), `Folder` and `save_diagnosis` as the model for a JSON file | Snapshot type, store with a limit, comparison. `name_servers` reads only the global resolver and reports "no entry" as an empty list; servers per adapter or domain in `scutil --dns` are not read | `list_snapshots`, `take_snapshot`, `delete_snapshot`, `compare_snapshots`, `save_comparison` |
| V6 generator | From the relay: `UdpOutlet` (source bound, interface bound, TTL 1), rules of `check_path`, token for 60 s, watch every 250 ms, stop reasons, `Sessions::hold` for an adapter change, `stop_all` on reload and quit. Disabled menu `nav.generator`. `StreamKey` for the camera ID warning | Encoder: `freed.rs` only decodes. Sending session with clock, rate and time limits. `check_path` needs a capture and a sender, refuses 127.0.0.1 and is private to the relay, so its rules have to be shared without opening loopback for the relay. Exclusion of relay and generator. Banner. Mark on own packets in the table. ADR 0004 | `plan_generator`, `start_generator`, `stop_generator`, `generator_status` |

Points to keep in mind:
- `the_app_starts_no_program_and_has_one_place_that_writes_settings` forbids words such as `RTM_ADD` in any source file.
  The new reads need only `RTM_GET` and sysctl.
- The relay is stopped by `Sessions`, because it belongs to a capture. The generator has no capture, so it needs its own
  stop on reload, quit and adapter change.
- A file picker of the page (`<input type="file">`) is supported by the installed `wry` 0.58.2 (`runOpenPanel`) and
  needs no file permission. It was not tried in the native window; Playwright does not cover that window.
- `scripts/loopback-check.py` can operate only the controls named in `src-tauri/src/loopback_check.rs`. The native runs
  of tasks 25 and 26 need more of them.

## Version
0.2.0 in `Cargo.toml` (all crates use it), `Cargo.lock`, `package.json` and `package-lock.json`. `tauri.conf.json` has
no version of its own and takes it from Cargo. Profile and recording formats have separate version numbers, unchanged.
No version of an external package changed.

## Limits
- The baseline repeats the scope of v0.1.0. Passive capture is still refused without BPF access, and no real adapter
  write, relay or probe was run. H01–H08: NOT_RUN.
- `python/tests`: NOT_RUN, `psutil` missing. Reference code that the app does not use.
