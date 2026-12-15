# FIELD_MVP — single progress ledger
ACTIVE_SCOPE: FIELD_MVP
MILESTONE: F1
STATUS: IN_PROGRESS
ITERATION: 4

The native app opens an empty window with the approved design tokens. The Free-D D1 decoder works in `trace-core` and `trace-cli decode <hex>`; the app does not use it yet. Stream identity and metrics exist in `trace_core::metrics`; only tests use them so far. `trace-cli nics --json` lists real adapters and services without changing anything; the app does not show them yet. No capture, probe or adapter change function exists. All active candidate and hardware checks NOT_RUN.

| Iteration | Milestone | Work | Test command/result | Evidence | Blocker | Next action |
|---|---|---|---|---|---|---|
| 0 | F0 | Unified handoff | NOT_RUN | design/, docs/reference/ | not assessed | inspect host/toolchain, create native app |
| 1 | F0 | Task 1: Cargo workspace, Tauri 2 app, React/TypeScript/Vite UI, lockfiles, `scripts/check.sh` | `bash scripts/check.sh` exit 0 (1 Rust test, 3 UI tests). `cargo build --locked -p olkiv-trace` gives an arm64 Mach-O. Debug app launched and logged `ui ready`. `python/tests` NOT_RUN (`psutil` missing) | docs/evidence/task01-host-toolchain.md, docs/evidence/task01-window.png (REAL) | none | Task 2: Free-D D1 decoder |
| 2 | F2 | Task 2: `trace_core::freed::decode_d1` with typed errors, `trace-cli decode <hex>` | `bash scripts/check.sh` exit 0 (17 Rust tests, 3 UI tests). Covers hand-computed vectors and 100,000 random payloads. `python/tests` NOT_RUN (`psutil` missing) | docs/evidence/task02-d1-decoder.md (FIXTURE) | none | Task 3: stream identity and metrics |
| 3 | F2 | Task 3: `trace_core::metrics` with stream key, pps, last seen, jitter, checksum errors, activity, movement and gap estimates; bounded streams and samples | `bash scripts/check.sh` exit 0 (35 Rust tests, 3 UI tests). 18 fake-clock tests; 14 of 14 mutations caught. `python/tests` NOT_RUN (`psutil` missing) | docs/evidence/task03-stream-metrics.md (FIXTURE) | none. Quiet, recovered and movement thresholds are untested on real cameras | Task 4: read-only NIC inventory |
| 4 | F1 | Task 4: `trace_net::inventory` (adapters, services, link, speed, gateway, default route, kind, fingerprint), `trace-cli nics --json`, `scripts/compare-nics.py` | `bash scripts/check.sh` exit 0 (59 Rust tests, 3 UI tests). `python3 scripts/compare-nics.py target/debug/trace-cli` exit 0, all values agree with `ifconfig`, `networksetup` and `netstat`. 15 of 15 mutations caught. `python/tests` NOT_RUN (`psutil` missing) | docs/evidence/task04-nic-inventory.md (REAL comparison, FIXTURE parsing) | none. No wired link was up, so live values of a connected Ethernet adapter are unseen | Task 5: direct UDP provider |

C01–C12: NOT_RUN. H01–H05: NOT_RUN. C02 has a REAL readback comparison and simulated removal (docs/evidence/task04-nic-inventory.md); its verdict waits for the task 19 audit. C07 has fixture evidence for decoding (docs/evidence/task02-d1-decoder.md) and multi-stream identity (docs/evidence/task03-stream-metrics.md); its verdict waits for the task 19 audit. C08 has only its fake-clock metrics part (docs/evidence/task03-stream-metrics.md). Update each separately and record actual build path and launch commands here.

Current debug build: `cargo build --locked -p olkiv-trace` after `npm ci && npm run build`. Binary: `target/debug/olkiv-trace`. Launch: `./target/debug/olkiv-trace`. No release `.app` yet.
