# Task 18 — Release build and launch

Date: 2026-12-16, 05:35 to 05:46 KST. macOS 26.5.2 (25F84), arm64, Apple M4 Pro.

No network setting was changed and every datagram went to 127.0.0.1. H01–H07: NOT_RUN.

## Build and launch
```
npm ci && npx --no-install tauri build --bundles app -- --locked
open "target/release/bundle/macos/OLKIV TRACE.app"
```
Path: `target/release/bundle/macos/OLKIV TRACE.app` in this folder, 12 MB. SHA-256 of its program:
`f6cec2a5c6880668405024b935d39fb560898e8177d333c8b183f0dcd5350488`. (`npm ci` was not repeated here.)
To see its log, add `--stderr <new file>` to `open`.

## Results
| Check | Label | Result |
|---|---|---|
| arm64, valid signature over the whole bundle, only libraries of macOS, no control for tests | REAL | pass, `task18/launch.txt` |
| `open`, then `[trace] ui ready` in its log, twice | REAL | pass, 0.9 s and 0.3 s in the first run |
| No network socket in the app and its three WebKit processes, `lsof` about 6 times a second for 30 s and 5 s | REAL | pass. The same `lsof` call does show a connection of the script |
| Quit as from the Dock: log ends with `[trace] stopped`, no process left | REAL | pass |
| Start with outbound IP denied by `sandbox-exec` | REAL | pass, exit 0. Covers the app process, not the WebKit processes |
| D1 over loopback, live position, end during a recording, restart | LOOPBACK | pass, `task18/optimised-run.txt` |
| Tests of `trace-core`, `trace-net` and `trace-capture` with release optimisation, with the relay and the secondary address | LOOPBACK, MOCK, FIXTURE | 269 passed |
| `bash scripts/check.sh` | all | exit 0: 344 Rust, 92 UI unit, 158 Playwright tests |

The release bundle has no control for tests, so a script cannot press its buttons. The loopback row used a second
build of the same source with the same optimisation and that control:
`CARGO_TARGET_DIR=target/release-check cargo build --release --locked -p olkiv-trace --config 'profile.release.debug-assertions=true'`.
In the bundle itself only start, idle and quit were observed.

## Pictures and the approved design
macOS refused a picture of the native window, because the screen was locked and off ("could not create image from
window"). The pictures in `task18/` are what WebKit drew in the real window, without the title bar. They come from the
second build (`python3 scripts/release-check.py pictures`). Their packets are LOOPBACK, the adapter list is REAL.

Compared by eye with `design/OLKIV_TRACE_Preview.png` and `OLKIV_TRACE_Network.png`:
- The same: colours, title bar, toolbar, sidebar, four statistics, timing graph, packet table, Inspector, status bar.
  No primary control is clipped in either window size.
- Different on purpose: Live and Demo switch and language instead of breadcrumb and full screen; Stop, Pause display and
  address fields in the toolbar; observed streams instead of named devices; Diagnostics added; Overview, Tracking pose,
  Test generator and Settings disabled. Network shows adapters and tools, because the topology map is out of scope.

## Found and fixed
- The bundle had no valid signature (`code has no resources but signature indicates they must be present`). It is now
  signed ad hoc as a whole.
- The title bar takes 32 px of the window, so the page is 868 or 768 px high, not 900 or 800. The tests of the smallest
  window now use its real page height, 668 px. They passed without a change of the layout.
- Added: the reason that macOS shows when it asks for access to the local network, and the log line at the end.

## Limits
- The bundle is not notarized, and `spctl` rejects it. On this Mac it opens, because it was built here. On another Mac
  macOS will block a downloaded copy until a person allows it in System Settings > Privacy & Security. That was not tried.
- An ad hoc signature changes with each build, so macOS may ask for permissions again after a new build.
- The question for access to the local network and the administrator dialog were not seen (H02, H03, H06, H07).
- A click on the red close button was not tried.
