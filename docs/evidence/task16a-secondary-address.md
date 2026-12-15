# Task 16A — Secondary IPv4 address

Date: 2026-12-16 03:40 KST. macOS 26.5.2 (25F84), arm64, rustc 1.97.1, Playwright 1.66.0.

**Real additions and removals: NOT_RUN, pending H02 and then H06.** No network setting of this Mac was changed and
no administrator dialog was opened. The design is in `docs/adr/0002-secondary-address.md`.

| Part | Label |
|---|---|
| `crates/trace-net/tests/secondary.rs`: the whole procedure on a simulated Mac | MOCK |
| `system::tests` in `crates/trace-net/src/system.rs`: SystemConfiguration makes and deletes the service in memory, on an invented preferences file | FIXTURE |
| `src-tauri/src/tests/changes.rs`: commands, lock, held captures | MOCK writer, LOOPBACK capture |
| `e2e/secondary.spec.ts`, `src/lib/secondary.test.ts`, `docs/evidence/task16a/*.png` | MOCK. The values are test values |
| DNS servers read by TRACE compared once by hand with `scutil` (`State:/Network/Global/DNS`): same | REAL, read only |

## Checks
| Command | Result |
|---|---|
| `bash scripts/check.sh` | exit 0: 288 Rust tests, 69 UI unit tests, 114 Playwright tests |
| `python3 scripts/loopback-check.py` | exit 0 (LOOPBACK) |
| `python3 scripts/compare-nics.py target/debug/trace-cli` | exit 0, all agree (REAL, read only) |
| `nm -u target/debug/olkiv-trace` | lists `SCNetworkServiceCreate`, `SCNetworkServiceRemove`, `SCNetworkSetAddService`, `SCNetworkSetSetServiceOrder` (REAL binary, not executed) |
| `python/tests` | NOT_RUN (`psutil` missing) |

Screenshots: `TRACE_SCREENSHOTS=docs/evidence/task16a npx playwright test e2e/secondary.spec.ts` after a build.

## Done when
| Condition | Test |
|---|---|
| Original address and DHCP kept | `the_original_address_and_dhcp_stay_through_addition_and_removal`, `an_addition_that_cannot_be_confirmed_is_taken_back`, `a_lost_dhcp_lease_counts_as_damage_and_a_new_one_does_not` |
| Duplicate and overlapping addresses refused | `duplicate_and_overlapping_addresses_are_refused` |
| Permission denied | `a_denied_permission_changes_nothing` |
| Partial failure | `a_partial_failure_that_stays_is_reported_and_kept_on_record`, `a_removal_is_judged_by_what_the_os_reports` |
| Adapter swapped or unplugged | `an_adapter_unplugged_or_swapped_during_the_addition_is_left_alone`, `a_swap_during_the_dialog_of_a_removal_stops_it` |
| Stale plan | `whatever_changed_since_the_plan_stops_it`, `a_plan_works_once_and_only_for_60_seconds` |
| Restart, matching ownership | `after_a_restart_an_owned_address_is_found_and_only_removed_on_request` |
| Restart, unclear ownership | `with_unclear_ownership_nothing_is_ever_removed`, `a_crash_during_the_removal_leaves_a_record_that_can_be_forgotten` |
| Removal stops a running relay first | `a_removal_stops_the_relay_first`, with a simulated relay |
| UI at both sizes | `e2e/secondary.spec.ts`: 8 tests at each size |
| Real write locked while the privilege boundary is unverified | `a_secondary_address_waits_for_a_confirmed_change_and_survives_a_restart` in Rust, `without a verified way to write, the addition is locked` in the UI |

49 deliberate code changes: 39 were caught at once, 8 after added assertions and 1 after it was written so that it
compiles. The last one changes nothing that a usable address can reach (routes to multicast).

Found and fixed on the way:
- At 1280x800 the buttons of a locked plan were outside the window. They now stay in view.
- The router of an adapter was read as unknown as soon as a second service without a router named its own address.

## Limits
- There is no relay yet. Until task 16B the command that removes an address has nothing to stop
  (`apply_secondary` in `src-tauri/src/change.rs`). 16B has to connect the relay there.
- Unproven until H06: that macOS accepts the new service from this app, how long it takes, which router and default
  route it then reports, and how it treats an address that another device has.
- The steps for System Settings were written from knowledge of macOS and not tried.
- The lock opens through the record of a successful change on this Mac. It is no protection against somebody who
  edits that file.
