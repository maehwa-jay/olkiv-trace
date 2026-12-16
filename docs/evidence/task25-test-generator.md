# Task 25 — Free-D test generator (addendum V6, C22)

Date: 2026-12-16 to 2026-12-17 KST. macOS 26.5.2 (25F84), arm64. Branch `v0.2`.
Nothing was changed in macOS. Every real packet went to 127.0.0.1. Design: `docs/adr/0004-test-generator.md`.

## What was built
- D1 encoder, test signal (fixed, one axis, zoom and focus), sending session, and the commands `plan_generator`,
  `start_generator`, `stop_generator`, `generator_status`.
- Screen `Test generator`, a banner with a stop button in the title bar of every screen, a warning when the running capture
  already has the camera ID, and a mark on the packets that this Mac has sent.

## Results
| Check | Label | Result |
|---|---|---|
| `bash scripts/check.sh` | FIXTURE, MOCK, LOOPBACK | exit 0: 442 Rust, 134 UI unit, 258 Playwright tests (`task25/check-summary.txt`) |
| `python3 scripts/generator-check.py`, built app, receiver without shared code | LOOPBACK | exit 0 (`task25/generator-run.txt`) |
| `python3 scripts/loopback-check.py` | LOOPBACK | last 6 of 6 runs exit 0 (`task25/loopback-run.txt`), but see the failure below |

The recorded run of the built app, 10 s for each rate:

| Rate | Planned | Sent | Send errors | Skipped | Received |
|---|---|---|---|---|---|
| 50 Hz | 500 | 500 | 0 | 0 | 500 |
| 59.94 Hz | 600 | 600 | 0 | 0 | 600 |
| 60 Hz | 600 | 599 | 0 | 1 | 599 |

Every sent datagram arrived with the computed bytes. One packet at 60 Hz was not sent, because its turn had passed, and the
screen counted it. Of 6 complete runs (18 signals), 3 signals had one skipped packet, all at 60 Hz. The same script proves
that nothing arrives before the confirmation, after the end, after Stop, after a reload and after quitting.

| Done when | Test |
|---|---|
| Vectors | `trace-core/tests/freed_encode.rs`: zero, addendum vector, one unit below zero, extremes of every field |
| Refused destinations | `trace-capture/tests/generator_path.rs`, `the_app_refuses_every_destination_that_is_not_one_direct_device` |
| Single use | `nothing_is_sent_without_a_confirmation_that_is_valid_once` |
| Rate and time, fake clock | `the_limits_of_rate_and_time`, `every_packet_goes_out_at_its_turn_and_the_time_limit_ends_it`, `a_slow_mac_skips_packets_instead_of_sending_a_burst` |
| Stop reasons | `generator/tests.rs` (time, stop, path, unreadable state, send error, sleep, fault) and `src-tauri/src/tests/generators.rs` (page, adapter change) |
| Relay in both directions | `a_relay_and_the_generator_never_run_together`, `of_two_starts_at_once_only_one_succeeds` |
| Nothing before start or after stop | `nothing_is_sent_after_a_stop_and_the_first_reason_stays`, and the run above |
| No start by restart or profile | `nothing_starts_a_signal_by_itself`, two tests in `e2e/generator.spec.ts` |
| Screens | `e2e/generator.spec.ts`, English and Korean, 1440x900 and 1280x800. Pictures (MOCK) in `task25/` |

20 deliberate code changes: all caught, one of them by a test that then never ended.

## A failure of an older check
`scripts/loopback-check.py` failed at times with `state after the last packet: VALID_D1`: 4 of 13 runs of this task. The
build of the commit before this task failed in the same way in 3 of 8 runs, so this task did not cause it
(`task25/loopback-flake.txt`). Read from the code, not measured: the screen hides an old position with its own timer, but
the word for the state waits for the next batch, up to about 100 ms later. The script sometimes reads the screen in
between. No old position is shown in that time. Neither the app nor the check was changed for it. Task 26 or 27 should
decide.

## Changed older tests
- `e2e/capture.spec.ts`: `Test generator` moved from the disabled to the enabled menus, as PRD.md demands for this task.
- `e2e/checks.ts` looks at more controls than before. `e2e/robustness.spec.ts` also covers the new screen.
- `e2e/native.ts` finds the button `Stop` by its exact name, because the banner has `Stop test signal`.

## Limits
- No signal left this Mac, and no real adapter or device was used: H08 is NOT_RUN.
- The mark is on the screen only, not in recordings or exports, and goes with a reload.
- A signal that ends by itself while another screen is open only takes the banner away. The reason is on the generator screen.
- Ten minutes of sending and 100 cycles were not run. Load is task 26.
- `python/tests`: NOT_RUN, `psutil` missing. Reference code that the app does not use.
