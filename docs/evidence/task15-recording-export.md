# Task 15 — Recording and export

Date: 2026-12-16 02:55 KST. Host: macOS 26.5.2 (25F84), arm64.

## Checks
| Command | Result | Label |
|---|---|---|
| `bash scripts/check.sh` | exit 0: 233 Rust tests, 52 UI unit tests, 78 Playwright tests | LOOPBACK, FIXTURE, MOCK |
| `python3 scripts/loopback-check.py` | exit 0, capture in the built app is unchanged. It does not record | LOOPBACK |
| Recording onto a full 2 MB disk image | below | LOOPBACK packets, REAL full disk |
| `python/tests` | NOT_RUN (`psutil` missing) | |

## Done when
| Condition | Proof | Label |
|---|---|---|
| pcap round trip, checked with `tcpdump -r` | `tcpdump_reads_the_same_from_a_recording_as_from_the_original`: six fixtures, output of `tcpdump -nn -tt -v -xx` identical, and little-endian files identical byte for byte. `a_recording_holds_every_captured_frame_unchanged` does it through the live pcap source | FIXTURE |
| UDP sessions never hold invented frames | `a_udp_session_is_recorded_as_payloads_and_never_as_frames` | LOOPBACK |
| Size cap | `the_size_limit_ends_a_recording_with_whole_records`, `a_full_recording_ends_on_its_own_while_the_capture_goes_on` | MOCK source, LOOPBACK |
| Write error without a crash | `a_write_error_ends_the_recording_but_not_the_capture`, and the run below | MOCK disk, REAL full disk |
| Spreadsheet formulas | `text_cells_cannot_become_formulas_or_extra_cells`, `csv_has_the_decoded_values_and_no_formula` | FIXTURE |

Also tested: a stuck disk stalls neither the capture nor the memory, names with a path or a link are refused,
a recording cut off at any point is exported up to there, and a paused session goes on in the same file.

27 deliberate code changes, one at a time: 21 were caught at once. Four were caught after added assertions,
one only under `umask 022`. The last one, a missing line end, changes nothing that a user can see.

## Full disk
A temporary program (not kept) sent 2000 packets of 2000 bytes over 127.0.0.1 and recorded onto a disk image
of 2 MB, which was removed afterwards.

```
ended by itself: true
session    RUNNING, receivedPackets 2000, queueDrops 0
recording  FAILED STORAGE_FULL, records 441, bytes 1845866, missed 109
file length: 1845866
export to CSV: STORAGE_FULL, and no partial file was left
```
`missed` counts up to the end of the recording, not the packets after it.

## Behaviour
- Recording is off until Record is pressed. The default limit is 1 GB; 100 MB and 10 GB can be chosen.
- Files are in `~/Library/Application Support/com.olkivlabs.trace/recordings`, readable by the user alone.
  The UI passes names, never paths.
- A passive capture becomes a pcap file with every frame. Direct UDP becomes JSONL with the payloads and the
  endpoints that macOS reported.
- `<file>.info` next to a recording holds settings, counters and gaps of the session. A JSON export includes it.
- CSV and JSON are made from a finished recording. Frames without usable UDP are left out and counted.

## Screenshots (MOCK, browser with a fake native side)
`docs/evidence/task15/`: `recording`, `disk-full`, `sessions`, each at 1440x900 and 1280x800. Made with
`TRACE_SCREENSHOTS=docs/evidence/task15 npx playwright test e2e/recordings.spec.ts`.

## Limits
- No live passive capture was recorded, because `/dev/bpf*` is root-only here.
- "Show in Finder" compiles and refuses bad names, but it was not run.
- Recording was not operated in the real window. The commands were tested through Tauri's IPC handler.
- A CSV has no session counters. Only the JSON export has them.
- Spreadsheets cut cells above 32,767 characters, so payloads above about 16 kB need the JSON export.
- TRACE deletes no recordings. The user does it in Finder.
- The task 9 test for disabled menus named Sessions. Sessions has a function now, so it is expected to be enabled.
