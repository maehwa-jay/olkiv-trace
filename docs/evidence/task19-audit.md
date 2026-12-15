# Task 19 — Acceptance audit

Checks run by the loop on 2026-12-16, 05:47 to 05:57 KST. macOS 26.5.2 (25F84), arm64, Apple M4 Pro.
The loop's own attempt to record these verdicts was denied by the permission check. The user was shown the proposed
verdicts with their limits and approved recording them on 2026-12-16. They were written down afterwards, without
running the checks again; no source file changed in between (commit f2a4f92).

No real network setting was changed, and nothing was sent to real equipment. H01–H07: NOT_RUN. Not FIELD_READY.

## Checks after the last source change
| Check | Label | Result |
|---|---|---|
| `npm ci`, `bash scripts/check.sh` with a new build directory | all | exit 0: 345 Rust, 92 UI unit, 158 Playwright tests |
| Release build, `python3 scripts/release-check.py launch` | REAL | pass, two launches, no network socket, clean quit: `task19/launch.txt` |
| `python3 scripts/loopback-check.py` | LOOPBACK | pass, 481 of 481 packets: `task19/loopback-run.txt` |
| `python3 scripts/stability-check.py restart` | LOOPBACK | pass: `task19/restart-run.txt` |
| `python3 scripts/stability-check.py load` | LOOPBACK | pass, 180,000 of 180,000 packets in 5 minutes: `task19/load-run.txt` |
| `python3 scripts/compare-nics.py` | REAL | all values agree |
| D1 against a separate calculation, `task19/d1-cross-check.py` | FIXTURE | 400 packets equal, 400 corrupted ones refused |
| `python/tests` | — | NOT_RUN, `psutil` missing. Reference code that the app does not use |

Release app: `target/release/bundle/macos/OLKIV TRACE.app`. SHA-256 of its program, read again when this was written:
`8f0371fe7df31b8f3cdedf75364c2b815903543dfc67f46cbe1319ba25d445ea`.

## Verdicts
PASS holds only for the scope named in the row. Evidence paths are relative to `docs/evidence/`.

| ID | Verdict | Scope and limit | Evidence |
|---|---|---|---|
| C01 | PASS | REAL build and launch. Pictures drawn by WebKit; none of the native window with its title bar | task18-release-build.md, task19/launch.txt |
| C02 | PASS | REAL readback comparison; removal only simulated (H01) | task04-nic-inventory.md |
| C03 | PASS | **MOCK changes and FIXTURE settings only.** The real write and the administrator dialog never ran (H02) | task13-change-transaction.md, task14-adapter-writer.md |
| C04 | PASS | FIXTURE, MOCK UI | task07-profiles.md, task12-network-ui.md |
| C05 | PASS | MOCK engine, LOOPBACK ping; no discovery over a physical link (H03) | task11-scan-engine.md, task12-network-ui.md |
| C06 | PASS | LOOPBACK UDP, REAL pcap permission path (`PERMISSION_DENIED`), FIXTURE parsing. **Passive capture never received a live frame** (H03) | task05-direct-udp.md, task06-libpcap.md |
| C07 | PASS | FIXTURE | task02-d1-decoder.md, task03-stream-metrics.md, task19/d1-cross-check.py |
| C08 | PASS | LOOPBACK from socket to screen, MOCK UI | task10-live-slice.md, task09-capture-ui.md, task19/loopback-run.txt |
| C09 | PASS | FIXTURE, MOCK UI, one LOOPBACK run | task16-diagnostics.md, task16d-acceptance.md |
| C10 | PASS | FIXTURE, LOOPBACK, REAL full disk image; no live passive recording | task15-recording-export.md |
| C11 | PASS | MOCK, LOOPBACK, REAL idle launch without a socket | task08-commands.md, task17-robustness.md, task19/restart-run.txt |
| C12 | PASS | LOOPBACK restart, shutdown and load; hotplug only MOCK (H01) | task17-robustness.md, task19/load-run.txt, ../QUICKSTART.md |
| C13 | PASS | MOCK adapter, FIXTURE macOS service; real additions NOT_RUN and locked (H06) | task16a-secondary-address.md, task16d-acceptance.md |
| C14 | PASS | LOOPBACK, FIXTURE rules; no relay over a physical adapter (H07) | task16b-udp-relay.md, task16d-acceptance.md |
| C15 | PASS | FIXTURE, LOOPBACK, MOCK UI; no real camera (H04) | task16c-live-position.md, task16d-acceptance.md |
| C16 | PASS | FIXTURE, LOOPBACK, MOCK UI | task16d-acceptance.md |

## Fixed during the audit
- A second adapter change right after the first could wait forever for a held capture (`src-tauri/src/capture.rs`, with a test).
- Two Korean names for the passive capture; outdated line in the README.

## Open limitations
- The app is signed ad hoc and not notarized. Another Mac may block it.
- The steps in `docs/QUICKSTART.md` for System Settings, BPF access and H01–H07 were written without being tried.
- One port-reopen test failed once in task 17. The likely cause was removed, not proven.
