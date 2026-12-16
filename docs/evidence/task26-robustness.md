# Task 26 — The new functions together with the old ones

Date: 2026-12-17, 00:00 to 00:50 KST. macOS 26.5.2 (25F84), arm64. Branch `v0.2`.
No network setting was changed, and every packet and ping went to 127.0.0.1. H01–H08: NOT_RUN.

## Results
| Item | Label | Test or run | Result |
|---|---|---|---|
| Generator, capture and continuous ping at once, 5 minutes | LOOPBACK, real window | `python3 scripts/stability-check.py together`, `task26/together-run.txt` | pass |
| 100 generator starts and stops | LOOPBACK | `crates/trace-capture/tests/generator_cycles.rs`, `task26/cycles.txt` | pass |
| Page reload while all three run | LOOPBACK, real window | same run as the first row; also `a_capture_a_signal_and_a_ping_run_together_until_the_page_goes` | pass |
| Quit while sending | LOOPBACK, real window | same run; also `scripts/generator-check.py` | pass |
| Demo and Live apart | MOCK; real window for the stores | `e2e/together.spec.ts`, `stability-check.py restart` | pass |
| Keyboard focus | MOCK | `e2e/together.spec.ts`: Tab through 12 states of the new functions, and signal and ping with the keys alone | pass |
| Texts in Korean and English | MOCK, FIXTURE | `e2e/together.spec.ts` (the same 12 states), `src/lib/i18n.test.ts` (all 1178 texts) | pass |
| Checks of v0.1.0 | LOOPBACK, REAL adapter list | `loopback-check.py` 12 of 12, `stability-check.py restart` 30 of 30, 100 relay cycles, relay at 50, 59.94 and 60 Hz, `compare-nics.py` | pass |
| `bash scripts/check.sh` | FIXTURE, MOCK, LOOPBACK | 444 Rust, 137 UI unit, 270 Playwright tests, `task26/check-summary.txt` | exit 0 |

## Measured over 5 minutes
Ten external streams at 60 pps, the generator at its highest rate of 120 pps into the same capture, and a ping each second.
Debug build, app and its three WebKit processes.
- **Throughput**: 216,109 datagrams sent, 216,109 received, 720.3 per second. App drops 0, kernel drops 0 (whole system).
- **Generator**: 36,109 sent, no send error, 312 skipped (0.9%) because their turn had passed. They are counted, not sent late.
- **Ping**: 300 of 300 answered. 0.05 ms at least, 0.46 on average, 37.37 at most.
- **CPU**: 50.1% of one core on average, 58.2% at most. **Memory**: 302 MB at first, 355 MB in the middle and 356 MB in
  the last third.
- **Cycles**: 5 open files and 2 threads before and after 100 cycles. All 100 sending ports were free again.
- After the reload and after quitting, nothing arrived for 2 s at the port of the signal. After the reload, the app had no
  network socket left, also not the one of the ping.

## Found and fixed
1. **App: the word for the state came late.** For up to about 100 ms after the last packet, the position was hidden but the
   state still said `VALID_D1`. This is the unreliable check that task 25 left open. Both now change at the same moment
   (`src/lib/live.ts`, with a test). `loopback-check.py` passed 12 of 12 runs; before, 4 of 13 had failed.
2. **App: a running ping or port check could be lost to Demo.** The switch was blocked for a capture, a search and a
   signal, but not for these two. It is now.
3. **Script: `stability-check.py restart` read the old page.** It failed in 1 run here and then in 3 of 26. A printout of
   the differences showed a Demo capture that still ran: the page clears its address before it goes, and the script waited
   for the address only. It waits for the start of the new page now. What it compares is unchanged. No Demo value was found
   in a Live page.

## Changed older tests
- `e2e/robustness.spec.ts`: two helpers moved to `e2e/checks.ts`, to use them here too. The search for English texts now
  also finds texts with a value in them.
- 10 deliberate code changes: 9 caught at once. The tenth, an English text copied into the Korean file, led to
  `src/lib/i18n.test.ts`, which compares both files and catches it.

## Limits
- Everything stayed inside this Mac. A real adapter, switch or device was not used.
- The relay cannot run beside the generator, by design, so it was checked on its own. Its 5-minute runs are those of task 17.
- The focus tests ran in Chromium, not in the real window.
- `python/tests`: NOT_RUN, `psutil` missing. Reference code that the app does not use.
