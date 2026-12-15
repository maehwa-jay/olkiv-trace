# Task 9 — Capture workspace UI

Date: 2026-12-16 01:09 KST. macOS 26.5.2 (25F84), arm64, Node 26.5.0, Playwright 1.66.0 (Chromium 1259).

| Part | Label |
|---|---|
| `e2e/capture.spec.ts`: built UI in Chromium, fake native side (`e2e/native.ts`) | MOCK |
| Screenshots in `docs/evidence/task09/` | MOCK. Their packets are test values, not measurements |
| `src/lib/capture.test.ts` | MOCK |
| Run in the real window below | LOOPBACK |

## Checks
`bash scripts/check.sh` exit 0: 127 Rust tests, 17 UI unit tests, 30 Playwright tests (15 at each of
1440x900 and 1280x800). `check.sh` now runs Playwright too. Before the last layout fixes, all tests also
passed 5 times in a row.
Screenshots: `TRACE_SCREENSHOTS=docs/evidence/task09 npm run e2e`.

| Done when | Test |
|---|---|
| Both sizes, no clipped primary control | `a live capture shows what was delivered, with no clipped control`, and the same check in the empty, permission and resize tests, the last also at the smallest window (1120x700) |
| Inspector keeps the selected packet | `the inspector keeps the selected packet while new ones arrive`, also after the packet left the history |
| Non-D1 packets show no transform or checksum pass | `packets that are not valid D1 show no transform and no checksum pass` |
| Live without a capture shows no numbers | `without a capture no number is shown` |

Further tests cover display pause, filters, the virtualized table, keyboard selection, panel resizing,
drop counters, refused settings, and the disconnected, stale and recovered states.

16 deliberate code changes, one at a time: 15 were caught at once. The other one (the count of removed
history was not added up) is caught since an assertion was added.

The first screenshots showed faults that the tests had missed: a collapsed `Source` heading, cut off
selections, and an unreadable Start button under the pointer. The clipping check now finds the first two,
and a test checks the hover colour. That stricter check also found that the toolbar did not fit 1120 px.

## Run in the real window
The app uses WebKit and the tests use Chromium. For one run, a temporary patch (removed afterwards)
started a capture on lo0, 127.0.0.1:45141, from the page and wrote what the page showed to the app log.
Python sent two D1 streams at 60 and 30 pps, with some corrupt and some other packets.

```
live     CAPTURING  Active 02/02   CAM 01 29.50 pps   checksum errors 07   rows in the DOM 16 of 1,089
         inspector  # 1  CAM 07  1234.500 -567.750 1500.125  90.000 -45.500 2.250  PASS
silent   STALE      Active 00/02   CAM 01 0.00 pps, last valid 6.1 s ago
stopped  STOPPED    RX 1,267  APP DROP 0  KERNEL DROP —
```

The decoded values are those of the sent vector. No control was clipped, no content security policy
violation or script error was reported, and no socket was left after the stop. 1,278 packets were sent
and 1,267 received; the sender started before the capture was open, which probably explains the
difference. An exact comparison is task 10.

## Choices
- "Pause display" and "Stop" are separate buttons. Status bar counters go on during a pause.
- App drops, kernel drops and packets removed from the list are separate. Unknown is a dash.
- A packet that starts with D1 but fails its length or checksum is "D1 invalid". Its values are withheld.
- The list keeps 10,000 packets or 16 MiB of payload. Rates are kept for five minutes.
- The adapter list is read every 2 s. A missing adapter or a link that is down shows DISCONNECTED.
- Overview, Network, Sessions, Settings, Tracking pose, Test generator, Record and Export are disabled.
- Zoom and focus bars use the full 24-bit range, so usual values look short. No lens scale is assumed.

## Limits
- No image of the native window: macOS refused `screencapture` ("could not create image from window").
- The disconnected state was tested with simulated adapters only (real removal is H01).
- Passive capture on this Mac ends in the permission state, so its live display is unproven.
- There is no Demo mode and no way to switch to Korean yet, though the Korean texts exist (task 17).
- Below a middle width of about 720 px, the packet table scrolls sideways.
