# Task 31 — acceptance of v0.3

Date: 2026-12-26. macOS 26.5.2, arm64.

| Check | Kind | Result |
|---|---|---|
| `bash scripts/check.sh` after the version change | MOCK, FIXTURE | exit 0: 451 Rust tests, 148 UI unit tests, 290 Playwright tests |
| `python3 scripts/loopback-check.py` (debug app, 127.0.0.1 only) | REAL loopback | pass: 481 of 481 packets identical, 60 pps, no drop; the event log of the UI is `CAPTURE_STARTED, UDP_FIRST, VALID_D1, CAPTURE_STOPPED`, in time order. The stop came about 2 s after the last packet, before the streams counted as stopped, so no `UDP_STOPPED` here; the check accepts both orders. `task31/loopback-run.txt` |
| `python3 scripts/generator-check.py` (127.0.0.1 only) | REAL loopback | pass, no skipped packets at 50, 59.94 and 60 Hz, nothing after the end. `task31/generator-run.txt` |
| Release build 0.3.0 in `target/v0.3-acceptance` | REAL | built, `CFBundleShortVersionString` 0.3.0, ad hoc signature, not notarized |
| `scripts/release-check.py launch` | REAL | pass, two launches, UI ready, no network socket, clean quit. `task31/launch.txt` |

Not done, because they wait for the user: Developer ID signing, notarization, DMG, installation in /Applications, push, GitHub release. H01–H08 keep their verdicts (H01 PASS for one USB adapter, the rest NOT_RUN).
