# Task 24 — Capture health and configuration snapshots (addendum V4 and V5, C20 and C21)

Date: 2026-12-16, 23:14 KST. macOS 26.5.2 (25F84), arm64. Branch `v0.2`.
Nothing was changed in macOS, and no DNS server was asked. TRACE only read the settings of this Mac.

## What was built
- Capture health: a third tab of the inspector in `Free-D capture`. It shows the capture method, interface, listen address
  or filter, promiscuous mode, link type, bytes per frame, source of the packet times, permission and the observation point
  that the user states (the same statement as under `Diagnostics`).
- Counters, each on its own line: received, dropped by macOS, dropped by the app queue, removed from the packet list, never
  listed, and skipped frames for each of the five reasons. A count that macOS does not report reads "unknown", never 0.
- Ordered steps for a refused permission, no packets (different for Direct UDP and passive capture) and a missing adapter.
- DNS read (`trace_net::dns`): general servers and servers of each interface, from the dynamic store of macOS.
- Snapshots (`trace_core::snapshot`, `trace_net::snapshot`): taken on request under a name, kept in `snapshots.json`, at
  most 50, none deleted by TRACE. Compared with this Mac or with each other: added, removed, changed, same, unknown.
  Adapters are matched by hardware, then by macOS service, then by name, and the screen says which. A comparison can be
  saved as JSON. The tab `Network › Snapshots` states that it is a record, and has no button that applies one.

## Results
| Check | Label | Result |
|---|---|---|
| `bash scripts/check.sh` | FIXTURE, MOCK, LOOPBACK | exit 0: 404 Rust, 121 UI unit, 238 Playwright tests (`task24/check-summary.txt`) |
| `python3 scripts/compare-dns.py target/debug/trace-cli` | REAL | agrees with `scutil --dns`: general servers, en0 and utun4 (`task24/compare-dns.txt`, addresses shortened) |
| `scripts/compare-nics.py`, `scripts/compare-routes.py` | REAL | all agree, because code they cover was changed |
| `python3 scripts/loopback-check.py` | LOOPBACK | exit 0 (`task24/loopback-run.txt`) |

| Done when | Test |
|---|---|
| Unknown drops are never zero | `what is unknown is neither zero nor missing`, `Direct UDP says unknown and never zero`, `a_count_that_one_source_does_not_know_is_unknown` |
| Each skip reason | `unusable_frames_are_reported_by_reason` (Rust, captured frames), `a passive capture shows its setup and every loss` (screen) |
| Permission denied, adapter gone | `a refused permission is explained in order`, `an adapter that goes away is named, and the counts stay` |
| Restart, damaged file | `snapshots_survive_a_restart_and_ids_are_not_reused`, `a_damaged_file_is_kept_and_a_newer_one_is_left_alone`, and both through the commands |
| Renamed adapters match | `a_renamed_adapter_still_matches_and_a_taken_over_name_does_not`, `routes_are_compared_by_destination_and_follow_a_renamed_adapter` |
| Each kind of difference | `each_kind_of_difference_is_found`, `an_unknown_value_is_neither_the_same_nor_changed` |
| No way to the adapter writer | `snapshot_code_does_not_reach_the_adapter_writer`; `the_app_starts_no_program_and_has_one_place_that_writes_settings` is unchanged |
| Screens | `e2e/health.spec.ts`, `e2e/snapshots.spec.ts`, English and Korean, 1440x900 and 1280x800. Pictures (MOCK) in `task24/` |

15 deliberate code changes were all caught. One of them was caught only after the test for the adapter writer was made
stricter: it had missed an import of `crate::change` under another name.

## Found on the way
- A fault from task 22: every question to the routing socket had the same number, so two questions at the same time could
  take each other's answer. The on-link check of ping, TCP check and scan uses these questions. Now each has its own number.
  `questions_at_the_same_time_get_their_own_answers` fails 3 of 3 times with the old numbering; the tests of that module
  then passed 100 times in a row.
- The full gate found that the app itself did not build, because `serde_json` is only there for its tests. The comparison is
  now written by `trace-capture`, as the diagnosis is. No dependency was added.
- An older test of the Network screen failed in about 7 of 10 runs with the eighth tab. It checked the smallest window
  before the side panels had given way. It now waits for them, as the capture test does, and also checks that the last tab
  stays inside the panel (`task24/tabs-smallest-window.png`).

## Limits
- A passive capture could not be opened here (no access to `/dev/bpf*`). The drop count of macOS and the skip reasons are
  proven with captured files and simulated sources, not with live frames.
- The link rate of Wi-Fi is not compared, because it changes all the time.
- That typed DNS servers replace those of the network is proven with a fixture only; this Mac did not have that case.
- No adapter was unplugged or renamed. Those cases are fixtures.
- The tabs were not operated in the native window; the commands were tested through the real IPC handler.
- `python/tests`: NOT_RUN, `psutil` missing. Reference code that the app does not use.
