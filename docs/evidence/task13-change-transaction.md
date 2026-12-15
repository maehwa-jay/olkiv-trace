# Task 13 — adapter change transaction

Date: 2026-12-16 02:05 KST. macOS 26.5.2 (25F84), arm64, rustc 1.97.1.

Label: MOCK. Every test runs against a simulated Mac with its own clock (`crates/trace-net/tests/change.rs`).
Only the record file is real, in a temporary folder. No setting of this Mac was read or changed by these
tests, and the code base still has no function that writes OS network settings: the trait `AdapterSystem` is
implemented only in the test file. Nothing here proves that a change works on macOS (task 14, H02).

## Checks
`bash scripts/check.sh` exit 0: 187 Rust tests (27 of them new), 35 UI unit tests, 52 Playwright tests. The
new tests also passed 5 more times in a row. `python3 scripts/loopback-check.py` (task 10) still passes.

| Done when | Test |
|---|---|
| Each step failing: validation | `invalid_settings_are_refused`, `settings_that_could_not_be_restored_are_refused` |
| Subnet and VPN overlap | `a_subnet_that_another_adapter_or_a_vpn_uses_is_refused`, `saved_settings_of_an_unplugged_adapter_are_a_warning` |
| Default-route approval | `an_effect_on_the_default_route_needs_its_own_approval` |
| Authorization | `a_refused_authorization_writes_nothing` |
| Snapshot | `without_a_stored_snapshot_nothing_is_written`, `the_original_settings_are_on_disk_before_the_write` |
| Apply, readback | `a_write_that_changed_nothing_needs_no_rollback`, `a_change_that_cannot_be_confirmed_is_taken_back` |
| Storing the result | `a_result_that_cannot_be_stored_is_still_reported` |
| Expired and reused plans | `a_plan_works_once_and_only_for_60_seconds` |
| Adapter swapped or unplugged | before the write: `whatever_changed_since_the_plan_stops_it`; during it: `an_adapter_lost_during_the_change_ends_it_at_once`, `a_rollback_that_cannot_be_judged_is_unknown` |
| Rollback success, failure, unknown | `a_change_that_cannot_be_confirmed_is_taken_back`, `a_rollback_that_fails_is_reported_and_stays_open`, `a_rollback_that_cannot_be_judged_is_unknown` |
| DHCP set without a lease | `dhcp_without_a_lease_is_set_but_not_called_connected`, `a_rollback_to_dhcp_needs_a_lease_only_if_there_was_one` |
| Wi-Fi, VPN, virtual and multi-address refused | `only_one_unambiguous_physical_ethernet_adapter_can_be_changed`, `settings_that_could_not_be_restored_are_refused` |
| Crash journal only offers recovery | `after_a_crash_recovery_is_only_offered`, `a_recovery_is_bound_to_the_adapter_and_the_plan`, `a_recovery_can_be_dismissed`, `a_record_is_checked_before_it_is_trusted` |

Deliberate code changes, one at a time: of the first 65, 55 were caught and 3 did not compile. Of the 7 that
survived, 5 showed missing assertions, which were added, and 2 showed redundant code, which was removed. A
second round of 9 (those 5, the 3 rewritten ones and one for the removed code) was caught completely.

## Behaviour
- `plan` returns the state before, the desired settings, the effect on the default route and warnings. Its
  token works once, within 60 seconds of the plan. A missing default-route approval does not use it up.
- `apply`: authorization, new reading of the OS, comparison with the plan, record on disk, write, readback
  for up to 15 seconds. `Err` always means that nothing was written.
- The outcome follows the readback, not the result of the write. A static address counts only when the
  adapter uses exactly that address, prefix and router. DHCP counts as leased only when macOS reports a
  lease, because the old static address can stay for a moment.
- A rollback writes only while the adapter is certainly the same one and still has the settings of this
  change. It is `VERIFIED` only when the original settings are saved and in use again.
- A change that was cut short, or whose rollback failed or is unknown, blocks further changes until the
  user restores the original settings with a new confirmation, or dismisses the record.
- Another adapter in the same subnet, or a VPN route into it, refuses the change. The same subnet saved for
  an adapter that is not in use is a warning only. Default routes do not count, also not the two halves
  (`0.0.0.0/1`, `128.0.0.0/1`) that some VPNs use.
- Refused as well: no link, no hardware address, no or several enabled services, an active remote session,
  and settings that the app could not write back exactly.

The file handling of the profile store moved unchanged to `trace_core::storage`, so that the record uses the
same atomic replacement, lock and treatment of damaged files. All profile tests still pass.

## What task 14 has to provide
`AdapterSystem` for macOS. Beyond the write itself, it needs all IPv4 routes, the lease state, the DHCP
client ID, IPv4 keys the app does not know, remote sessions, and a clock that also runs during sleep. The
writer must check the hardware once more after the authorization.

## Limits
- The subnet of a DHCP lease is not known before the change, so an overlap after it is not detected.
- A change from DHCP with a client ID to static and later back to DHCP sets DHCP without the client ID. The
  last record still shows it.
- Whether macOS names the adapter's own address as gateway of a static service without a router is an
  assumption. Both variants are accepted. To be checked in H02.
- The record keeps only the last change.
