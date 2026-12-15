# Task 16C — Live six-axis view and relay diagnostics

Date: 2026-12-16 04:44 KST. macOS 26.5.2 (25F84), arm64, rustc 1.97.1, Playwright 1.66.0.

**No real camera, XR BOX or Disguise was involved (H04, H07 NOT_RUN).** Every packet was sent to 127.0.0.1.

| Part | Label |
|---|---|
| `crates/trace-core/tests/freed_d1.rs`, `metrics.rs`: decoding, 1.5 s limit, signal, counters, fake clock | FIXTURE |
| `crates/trace-core/tests/profiles.rs`: files written by the code of task 7 | FIXTURE |
| `src-tauri/src/tests/relays.rs`: counters, position and export through the commands of the app | LOOPBACK, sending socket of the test |
| `scripts/loopback-check.py`: real app window, `docs/evidence/task16c/loopback-run.txt` | LOOPBACK, capture without a relay |
| `src/lib/live.test.ts` (fake clock), `e2e/live.spec.ts`, `docs/evidence/task16c/*.png` | MOCK. The values are test values |

## Checks
| Command | Result |
|---|---|
| `bash scripts/check.sh` | exit 0: 336 Rust tests, 86 UI unit tests, 140 Playwright tests |
| `python3 scripts/loopback-check.py` | exit 0, 4 runs in a row |
| `python/tests` | NOT_RUN (`psutil` missing) |

Screenshots: `TRACE_SCREENSHOTS=docs/evidence/task16c npx playwright test e2e/live.spec.ts` after a build.

## Done when
| Condition | Test |
|---|---|
| 29-byte vector of the addendum | `six_axes_of_the_addendum_vector` with its arithmetic, and as the last packet in the real window |
| Corrupted input | `a_damaged_packet_neither_changes_nor_prolongs_the_position` |
| Negative and boundary values | Hand-computed vectors in `freed_d1.rs`; `the extreme values are shown whole` |
| Several cameras | `each_camera_has_its_own_position`, `each camera shows its own position, and a silent one shows none` |
| Signal loss, hidden after 1.5 s | `the_position_is_withheld_one_and_a_half_seconds_after_the_last_valid_packet`: shown at 1499 ms, hidden at 1500 ms. In the real window hidden 1.56 to 1.59 s after the last packet |
| Four separate states | `every_datagram_is_counted_once_and_the_signal_tells_silence_from_other_data`, `receive only: waiting, live, ...` |
| Separate counters, local TX is no receipt | `received_and_sent_datagrams_are_counted_apart_and_exported_with_the_path`, `with a relay, received and sent are counted apart ...` |
| Profile of the task 7 format loads unchanged | `profiles_of_the_first_format_load_unchanged`. Commit d13fd49 wrote both fixtures. Saved again, the file is identical byte for byte |
| CSV and JSON with relay settings and counters | The same loopback test, `csv_repeats_the_session_data_...`, `a_recording_without_a_relay_...` |
| UI at 1440x900 and 1280x800 | `e2e/live.spec.ts`, 7 tests at each size |

34 deliberate code changes: 33 were caught at once, 1 after an added assertion (loading a profile withdraws a checked
relay path).

## How it works
- Rust withholds the frame of a stream 1.5 s after its last valid packet. The window adds the time since the last
  batch, so that a position also goes when the native side stops reporting (`NO UPDATES`).
- The position stays live while the display is paused, and shows nothing without a running capture.
- `Live position` and `Selected packet` are two tabs of the Inspector.
- JSON: `session.relay` and `session.metrics.reception`. CSV: 15 more columns at the end, the same in every row.
  `relay_local_tx` is what macOS accepted for sending.
- A profile has an optional `relay` with five addresses and ports, whole or not at all. It has no field that could
  start a relay.

Existing expected values that changed, because the contract has new fields: the exact JSON in
`the_contract_claims_neither_packet_loss_nor_latency`, and one test value in `diagnostics.test.ts`.

## Limits
- The session data of an export are totals since the start of the capture, at most 0.1 s old when a recording is
  stopped by hand. Only the last relay of a capture is included.
- A CSV export without packets has no row, so only the JSON export then names the relay.
- A build from before this task sets a profile file with relay settings aside as damaged. It keeps the file.
- The relay and its counters were not seen in the native window. That needs an adapter that the rules allow (H07).
