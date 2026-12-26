# Task 30 — event log (addendum V8)

Date: 2026-12-26. Unit tests with the real UI stores, Rust tests with real files (FIXTURE), UI with a fake native side (MOCK), Chromium at 1440x900 and 1280x800. Nothing in this feature sends a packet or reads anything new: it compares what the capture, ping and TCP stores already hold.

| What | How it is checked | Result |
|---|---|---|
| Each event once, when its state begins | `src/lib/events.test.ts`: capture start → first UDP → valid D1 → UDP stopped → valid D1 again → end; no valid D1; adapter lost and back; hold and resume; permission denied; refused start and failed capture with their code. A state that lasts adds nothing | pass |
| D1 errors at most every 10 s, with the total | errors at 1, 2, 5, 10.5, 11.5 s give events at 1 s (total 1) and 11.5 s (total 8); a new capture logs its first error at once | pass |
| Ping logged on a change of answer | reply, three replies, two no-replies, interrupted, send failure, new ping → 4 events; a no-reply is "no ping reply", never a loss | pass |
| TCP ports | each settled port once, also port 2222; `NOT_CHECKED` left out | pass |
| Four kinds and a filter | every code maps to Link/Reception/Reply/Error; the UI filter hides and shows by kind with counts | pass |
| 500 limit and clearing | 520 events keep the newest 500 and count 20 dropped; clear empties the log | pass |
| Real stores | `startEventLog` with the capture store started through the mocked API and a TCP report: start, first UDP, valid D1, D1 errors, TCP port, at the clock times given | pass |
| Saved with the diagnosis | Format version 2 adds `events`. Rust saves and reads them back unchanged; refuses 501 events, an empty adapter name, times out of order and unknown codes, leaving no file; version 1 files still open and say they have no log | pass |
| UI | Bottom panel of the diagnostics screen gets a tab `이벤트 기록 n`; live log with filter, clear and the note that it stays in memory; a saved log with its dropped count and no clear button | `e2e/events.spec.ts`, 8 tests |

`bash scripts/check.sh` exit 0: 451 Rust tests, 148 UI unit tests, 290 Playwright tests.

Screenshots: `docs/evidence/task30/`.
