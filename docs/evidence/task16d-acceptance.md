# Task 16D — Acceptance of TRACE-16-EXT (C13–C16)

Date: 2026-12-16 04:57 KST. macOS 26.5.2 (25F84), arm64, rustc 1.97.1, Playwright 1.66.0.

**H06 and H07: NOT_RUN.** No network setting was changed, no administrator dialog was opened, and every datagram went
to 127.0.0.1. The verdicts cover the candidate checks only, not real adapters, an XR BOX or Disguise.

## Verdicts
| ID | Verdict | Label | Tests and evidence |
|---|---|---|---|
| C13 | PASS | MOCK adapter, FIXTURE macOS service | `crates/trace-net/tests/secondary.rs`, `system::tests`, `src-tauri/src/tests/changes.rs`, `e2e/secondary.spec.ts`. Each condition: task16a-secondary-address.md |
| C14 | PASS | LOOPBACK, FIXTURE rules | `crates/trace-capture/src/relay/tests.rs`, `tests/relay_path.rs`, `src-tauri/src/tests/relays.rs`, `e2e/relay.spec.ts`. Each condition: task16b-udp-relay.md |
| C15 | PASS | FIXTURE, LOOPBACK, MOCK UI | `crates/trace-core/tests/freed_d1.rs`, `metrics.rs`, `src/lib/live.test.ts`, `e2e/live.spec.ts`, `task16d/restart-run.txt`. Each condition: task16c-live-position.md |
| C16 | PASS after two fixes | FIXTURE, LOOPBACK, MOCK UI | `profiles_of_the_first_format_load_unchanged`, export tests in `relays.rs`, and the tests named below |

## Commands
| Command | Result |
|---|---|
| `bash scripts/check.sh` with a new, empty `CARGO_TARGET_DIR` and without `dist/` | exit 0: 339 Rust tests, 88 UI unit tests, 144 Playwright tests, none skipped |
| Relay tests of both crates, 8 more runs each | 0 failures |
| `python3 scripts/loopback-check.py` | exit 0 (LOOPBACK, real window) |
| The same twice with a `HOME` that holds a saved profile with relay addresses | exit 0 twice. The only socket of the app was the listener, the profile file stayed the same: `task16d/restart-run.txt` |
| Addendum vector through `trace-cli decode` and a separate Python calculation | same values. With `1C` as its checksum it is refused |

Regression of C01–C12, as far as it can be repeated here. Their verdicts wait for task 19.

| Command | Result |
|---|---|
| `python3 scripts/compare-nics.py target/debug/trace-cli` | exit 0, all agree (REAL, read only) |
| `trace-cli probe lo0 127.0.0.1 --approve` | answered (LOOPBACK) |
| `trace-cli capture lo0` | `PERMISSION_DENIED`, as expected (REAL) |
| `trace-cli read` next to `tcpdump -nr` | same number of frames in the six readable fixtures. `unsupported_link.pcap` is refused, as intended |
| `python/tests` | NOT_RUN (`psutil` missing) |

## Defects found and fixed
1. **The diagnosis did not know about the relay.** If the operator stated that the capture runs on the receiving host,
   "Receiver host" was confirmed while this Mac relayed to another device. Now the destination of the relay is the
   receiver, and the stage stays unknown with the number of sent datagrams and the note that UDP reports no receipt.
   Tests: `a_local_send_never_counts_as_arrived_at_the_receiver`, `with a relay, this Mac is not taken for the
   receiver`, `a relay is reported with its destination, also after its end`.
2. **A diagnosis could not be saved**, although M10 names a diagnostic log (open since task 16). "Save diagnosis" now
   writes the observations, with relay facts, and the result of the rules as JSON to the recordings folder. Tests:
   `a_diagnosis_is_saved_with_its_observations_and_never_replaces_a_file`, `a diagnosis is saved only on request, ...`.
3. **The restart test of 16B used an empty folder.** `after_a_restart_the_saved_relay_is_there_but_off` starts with the
   saved profile and recording. It passed without a change to the app.

9 deliberate changes to the new code were all caught. Screenshots (MOCK): `task16d/`. Those of the other screens are
in `task16a/` to `task16c/`.

## Limits
- The app process reads the profile file only when the profile list is opened, which the restart run in the window does
  not do. Loading a saved relay after a restart is proven by the command test, in one process with copied files.
- A saved diagnosis is one moment, not a running log, and only JSON. A session recording has the counters as CSV too.
- After a relay has ended, the receiver stays its destination until a new capture starts.
- The limits of tasks 16A to 16C still hold.
