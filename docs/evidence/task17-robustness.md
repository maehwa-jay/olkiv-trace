# Task 17 — Robustness and isolation

Date: 2026-12-16, 05:19 to 05:40 KST. macOS 26.5.2 (25F84), arm64, Apple M4 Pro.

No network setting was changed and every datagram went to 127.0.0.1. H01–H07: NOT_RUN. The removal of an adapter is
simulated, no real one was unplugged (H01).

## Results
| Item | Label | Test or run | Result |
|---|---|---|---|
| Adapter removed during a capture | MOCK, FIXTURE | `an_adapter_unplugged_while_recording_leaves_a_complete_file`, `the_chosen_interface_is_recognised_by_its_name`, e2e `an adapter that is unplugged and returns needs no new start` | pass |
| Stale states | FIXTURE, MOCK | the e2e test above (disconnected, stale and recovered are different), and those of tasks 3, 9 and 16C | pass |
| Restart with profiles and layout | LOOPBACK, real window | `task17/restart-run.txt`: profiles, sidebar width and language are back, nothing runs. e2e `a restart keeps layout and language, ...` | pass |
| Clean shutdown | LOOPBACK, real window | same run: quit during a capture with a recording. Exit code 0, port free, all 120 packets in the file | pass |
| Demo and Live | MOCK, real window | `src/lib/demo.test.ts`, e2e `Demo is always marked, ...` and `a running Live capture cannot be lost ...`, `restart-run.txt` | pass |
| Korean | MOCK | e2e `every screen is Korean after the switch, ...` at both sizes | pass |
| Keyboard focus | MOCK | e2e `every control is reached with the Tab key ...`, `a capture is started, paused and stopped with the keyboard alone` | pass |
| 10 streams at 60 pps, 5 minutes | LOOPBACK, real window | `task17/load-run.txt` | pass |
| Relay at 50, 59.94 and 60 Hz | LOOPBACK | `steady_input_at_each_frame_rate_is_handed_on_completely`, 5 minutes each in `task17/relay-soak.txt` | pass |
| 100 relay starts and stops | LOOPBACK | `crates/trace-capture/tests/relay_cycles.rs` | pass |
| Relay faults under input | LOOPBACK, simulated fault | `under_steady_input_faults_end_the_relay_and_only_a_new_start_resumes_it` | pass |
| Queue and memory limits | LOOPBACK, MOCK | `a_slow_send_is_bounded_and_every_datagram_is_counted`, `a_stalled_ui_and_a_stalled_disk_delay_no_send` (task 16B), load run | pass |

## Measured
- **Load** (debug build, app and its three WebKit processes): 180,000 sent, 180,000 received, 600.0 packets/s. App
  drops 0, kernel drops 0 (counter of the whole system). CPU 43.6% of one core on average, 47.3% at most. Memory 278 MB
  at first, 373 MB in the second and the last third.
- **Relay**: 15,000 of 15,000 at 50 Hz, 17,982 of 17,982 at 59.94 Hz, 18,000 of 18,000 at 60 Hz. No drop, no send error.
- **Cycles**: 7 open files and 3 threads before and after 100 cycles. 6 and 2 before and after 20 whole captures.

## Built in this task
- **Demo.** A switch in the title bar, always with the badge `SIMULATED DATA`. The packets are made in the page
  (`src/lib/demo.ts`), the capture point is `demo` and the addresses are those reserved for documentation. Only
  `app_info` and `diagnose`, which have no state, are passed to Rust. Everything else is refused.
- **Isolation.** A switch loads the page again, so no store, timer or late answer survives. The check compares all nine
  stores with their state after a fresh start, and a test fails when a store is missing from that list. A running Live
  capture, scan or adapter change blocks the switch.
- **Language.** English or Korean in the title bar, kept over a restart. Until now the Korean texts could not be chosen.

## Defect found and fixed
A Direct UDP capture with a chosen adapter compared the index of the interface. If macOS gives a returning adapter a
new index, the capture would have ignored every packet without a message. It compares the name now.

## Checks
`bash scripts/check.sh` exit 0: 344 Rust tests, 92 UI unit tests, 158 Playwright tests. `scripts/loopback-check.py` and
`scripts/compare-nics.py` exit 0. 13 of 13 deliberate changes were caught. `python/tests` NOT_RUN (`psutil` missing).

`a_held_capture_goes_on_without_the_relay` failed once during development, while opening its port again. It did not
fail in 120 runs alone and 33 of the whole suite since. The likely cause is a first version of the cycle test, which
started a child process that can inherit sockets. That test has its own file now and starts none. The cause itself was
not proven.

## Limits
- The focus tests ran in Chromium. In the app, macOS moves the focus to buttons with Tab only if "Keyboard navigation"
  is on in System Settings. This was not tried in the real window.
- The load came from this Mac over loopback. A physical adapter, its driver and a real camera are untested.
- The relay runs used the test gate for 127.0.0.1, which the app refuses. The sending socket is the one of the app.
- A switch between Demo and Live drops what was typed but not saved. A recording or profile in Demo is not possible.
- Demo shows two healthy cameras only, no faults.
