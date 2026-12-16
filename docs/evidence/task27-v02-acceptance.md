# Task 27 — Release build and acceptance of v0.2

Date: 2026-12-17, 00:30 to 02:00 KST, in two iterations (the first one ran out of time). macOS 26.5.2 (25F84), arm64.
Branch `v0.2`. No network setting was changed, and every packet, ping and TCP check went to 127.0.0.1.
H01–H08: NOT_RUN. These are verdicts with a scope, not a release: whether v0.2 is complete is for a person to decide.

## Release app
- Path: `target/v0.2-acceptance/release/bundle/macos/OLKIV TRACE.app`, version 0.2.0, arm64, 14 MB, ad hoc signature.
- Built with `CARGO_TARGET_DIR="$PWD/target/v0.2-acceptance" npx --no-install tauri build --bundles app -- --locked`.
- SHA-256 of its program: `f1ac16ebee152aeed18e24cb354c2d7e32840d2f2660b4b69142df709aaea147`.
- The app in `target/release` is still v0.1.0, as are the DMG in `installer/` and the installed app. None was touched.

## Checks
All ran after the last source change, one after another, from new build directories (01:35 to 01:55). Outputs in `task27/`.
"Optimised" is a second build with release optimisation and the control for tests, which the release app does not have.

| Check | Label | Result |
|---|---|---|
| `npm ci`, `bash scripts/check.sh` | FIXTURE, MOCK, LOOPBACK | exit 0: 446 Rust, 137 UI unit, 270 Playwright tests |
| Tests of the three library crates with release optimisation | LOOPBACK, MOCK, FIXTURE | 349 passed |
| `release-check.py launch` on the release app | REAL | pass: two launches, no network socket in 30 s and 5 s, clean quit |
| `compare-nics.py`, `compare-routes.py`, `compare-dns.py` | REAL | all agree with the tools of macOS. The first output is not saved, it lists the addresses of this Mac |
| `loopback-check.py`, debug and optimised | LOOPBACK | pass, 481 of 481 packets in both |
| `generator-check.py`, debug and optimised | LOOPBACK | pass, at 50, 59.94 and 60 Hz 1,700 sent and received in each build, none skipped |
| `stability-check.py restart`, debug and optimised | LOOPBACK | pass |
| `stability-check.py together`, 5 minutes, optimised | LOOPBACK | pass: 216,196 of 216,196 packets, none skipped, 300 of 300 pings, CPU 29.8% of one core, memory 329 MB |
| `stability-check.py load`, 5 minutes, optimised | LOOPBACK | pass: 180,000 of 180,000 packets, CPU 49.1% of one core, memory 397 MB |
| D1 against a separate calculation (`task19/d1-cross-check.py`) | FIXTURE | 400 packets equal, 400 corrupted ones refused |
| Pictures of the real window, drawn by WebKit | LOOPBACK packets, REAL adapters | taken; one of five saved, the others show the same screens or the addresses of this Mac |
| `python/tests` | — | NOT_RUN, `psutil` missing. Reference code that the app does not use |

## Verdicts
PASS holds only for the scope in the row. Evidence is relative to `docs/evidence/`.

| ID | Verdict | Scope and limit | Evidence |
|---|---|---|---|
| C17 | PASS | FIXTURE, including a file written by v0.1.0, and MOCK UI. The file panel of macOS was never opened in the native window | task21-profile-files.md, task27/check-summary.txt |
| C18 | PASS | REAL comparison with `netstat`, `route` and `arp`. Incomplete ARP entries only as FIXTURE | task22-routes-arp.md, task27/compare-routes.txt |
| C19 | PASS | LOOPBACK ping, open and refused port; MOCK for timeout, unreachable and the limits. No real device (H03) | task23-ping-tcp.md, task27/together-optimised.txt |
| C20 | PASS | FIXTURE and MOCK. **No live passive capture**: macOS refuses `/dev/bpf*` here, so its drop count was never seen live | task24-capture-health-snapshots.md |
| C21 | PASS | REAL read of adapters, routes and DNS; differences as FIXTURE, no real adapter was changed | task24-capture-health-snapshots.md, task27/compare-dns.txt |
| C22 | PASS | FIXTURE vectors and rules, LOOPBACK delivery from the built app. No packet has left this Mac (H08) | task25-test-generator.md, task27/generator-optimised.txt, task27/app-nap.txt |
| C23 | PASS | The checks of C01–C16 repeated with their old scopes, and a REAL build and launch. C03 stays MOCK and FIXTURE, and C06 has no live passive frame | task27/check-summary.txt, task27/launch.txt, task27/load-optimised.txt, task26-robustness.md |

## Found and fixed
**macOS held back packets of the test signal.** In the first acceptance run, 36 of 600 packets at 60 Hz were skipped
(counted, not sent late), with a gap of 442 ms. macOS can slow an app whose window is covered (App Nap). While a signal is
sent, the app now asks macOS not to (`src-tauri/src/awake.rs`). Measured with `task27/app-nap.py`, 10 s at 60 Hz each:

| Build | Signals | Skipped packets | Longest gap |
|---|---|---|---|
| before | 28 | 35 | 269 ms |
| first form of the fix, run in turn with "before" | 28 | 0 | 25 ms |
| final code, run alone | 7 | 0 | 40 ms |

The first form of the fix was in `trace-capture` and failed there in two ways: the crate did not build without the app, and
`a_hundred_starts_and_stops_leave_no_socket_and_no_thread` found one thread more. A sample showed an idle worker of the
thread pool of macOS; it was still there after 90 s. The request now comes from the app, and that test passes unchanged.
In the app itself macOS may therefore keep such a worker after a signal; this was not counted. Two tests were added.

## Documents
`docs/QUICKSTART.md` describes v0.2.0 and the test with two Macs (H08); `docs/FIELD_CHECKLIST.md` has its steps. They were
written without being tried on two Macs.

## Limits
- This build is not notarized. The release made from the same source on the same day is, see `progress.md`.
- The buttons of the release app itself were not pressed, because it has no control for tests. That was done in the
  optimised build of the same source.
- The relay and captures do not ask macOS to leave the app at full speed. Nothing was lost in the runs, but whether a
  covered window delays a relay was not measured. Keep the window visible while relaying until H07 has shown it.
