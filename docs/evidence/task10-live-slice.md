# Task 10 — End-to-end live slice

Date: 2026-12-16 01:17 KST. macOS 26.5.2 (25F84), arm64, Python 3.15.2. Debug build.

| Part | Label |
|---|---|
| `scripts/loopback-check.py`: real app and window, real UDP, all on 127.0.0.1 | LOOPBACK |
| `src/lib/uiLog.test.ts` | MOCK |

The D1 packets come from a test sender in the script, not from a camera. No packet went anywhere but
127.0.0.1, and no OS setting was changed.

## Run
```
npm run build && cargo build --locked -p olkiv-trace
python3 scripts/loopback-check.py [--port N]
```
Full output: `docs/evidence/task10/loopback-run.txt` (exit 0).

| Done when | Result |
|---|---|
| Launches the built app | `target/debug/olkiv-trace`, operated through its own address, port, Start and Stop controls |
| About 60 pps to an arbitrary port | 480 packets in 8 s, 60.00 pps, port 58221 chosen by macOS. Another run used 6301 |
| Decoded values match | All 480 payloads, camera IDs and eight decoded values are identical to those sent, in order, without tolerance |
| pps matches | The UI had 59.50 to 60.50 pps in 58 batches. The 2 s window counts whole packets, so one packet is 0.5 pps. Allowed: 1.0 pps |
| Endpoint matches | Source address and port, destination address and port of all 480 packets |
| Stops everything | Port closed after Stop, app exit code 0, port free again |

The script also compares the texts on the screen: the Inspector's values, endpoint and bytes with the
packet sent, and the shown rate with the log. Before the start no number is shown.

## How it works
- `src/lib/uiLog.ts` logs what the UI store holds after each batch. It stops at 8 MiB of JSON per page
  and then says so.
- `src-tauri/src/loopback_check.rs` takes the commands `start <port>`, `stop`, `select`, `screen`, `log`
  and `quit` from standard input. The address is fixed to 127.0.0.1.
- It is compiled into debug builds only, and is off unless `OLKIV_TRACE_LOOPBACK_CHECK` is set. The name
  is found in the debug binary and not in the release binary. No IPC command or permission was added.
- The app quits when the input closes. After `kill -9` of the script, no app process was left.

## Checks
`bash scripts/check.sh` exit 0: 128 Rust tests, 19 UI unit tests, 30 Playwright tests. It does not run the
loopback check, which opens a window.

7 of 7 deliberate faults, one at a time, made the script exit 1 and left no process: tilt scale, pps,
one packet per batch lost in the UI, X shown as Y, wrong port shown, wrong rate shown, Stop that leaves
the session open.

One of the first five unmodified runs failed: -588.5625 was shown as -588.563, while the script expected
-588.562. Python rounds halves to even and JavaScript rounds them away from zero. The app was right. The
script now rounds like JavaScript, still without tolerance, and 9 runs in a row passed.

## Limits
- Debug build only. The release `.app` is task 18.
- Reception over a physical adapter and from a real camera is not shown (H03, H04).
- After Stop, the rate card shows the rate of the last moment, which already contains silence (for example
  51.00 pps). It is labelled as the last value.
