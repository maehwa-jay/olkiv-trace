# Task 7 — field profiles

Label: FIXTURE (constructed profiles, real files under `target/tmp`). Date: 2026-12-16 00:39 KST.
macOS 26.5.2 (25F84), arm64, rustc 1.97.1.

Scope: `trace_core::profile` and `trace_core::ipv4`. The app and the CLI do not use them yet. No OS
setting was read or changed, and nothing was sent.

## Checks
`bash scripts/check.sh` exit 0: 106 Rust tests, 3 UI tests. 18 of them are in
`crates/trace-core/tests/profiles.rs`, 1 is a unit test in `src/profile/store.rs`.

| Done when | Test |
|---|---|
| Three profiles, different CIDRs and ports, new store instance | `three_profiles_are_the_same_in_a_new_store`: `2.0.0.10/24` with ports 40000 and 1, `10.20.30.40/8` with 65535, `192.168.77.129/25` with none |
| Invalid addresses and prefixes rejected | `invalid_addresses_and_prefixes_are_rejected`: 25 CIDRs, 6 targets |
| Invalid ports rejected | `invalid_ports_rates_and_camera_ids_are_rejected` |
| Corrupt file recovered without losing it | `a_damaged_file_is_kept_and_the_store_still_works`: 11 kinds of damage, every file kept byte for byte |
| No profile code can reach the adapter writer | `profile_code_cannot_reach_the_adapter_writer` |

The last test checks the dependency tree of `trace-core` with `cargo tree`: no other crate of this
project, no SystemConfiguration binding and no libc. The crate also has `#![forbid(unsafe_code)]`, which
rules out FFI, and the profile sources do not mention processes. The adapter writer itself does not
exist yet (tasks 13 and 14), so this shows separation by structure, not a blocked call.

28 deliberate code changes, one at a time, were all caught. One of them, file mode `0644`, was caught
only under `umask 022`: this session runs with `umask 077`, which hides it.

## Behaviour
- Only the name is required. Every other value stays empty until the user enters it.
- A damaged file is renamed to `profiles.damaged-<n>.json`, and the store starts empty. The readable
  profiles inside it are not restored automatically.
- A file written by a newer version is left alone and reported as `UNSUPPORTED_VERSION`.
- Import is all or nothing. It adds profiles under new IDs and never replaces one, so two profiles can
  have the same name.
- One instance at a time can open the store; a second gets `STORE_IN_USE`.
- An export contains addresses, names and the adapter fingerprint, which includes its MAC address.

## Limits
- A really full disk and a power loss during a write were not tested. A failed write was simulated by
  blocking the temporary file, and the disk-full code was tested with a constructed error.
- A profile does not check that its target is inside its subnet. The scan engine has to do that (task 11).
- Profiles have no gateway field, because the task does not list one. The change UI asks for it (task 14).
