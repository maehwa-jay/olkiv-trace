# Task 14 — macOS writer and change UI

Date: 2026-12-16. Host: macOS 26.5.2 (25F84), arm64, rustc 1.97.1.

**Real writes: NOT_RUN, pending H02.** No network setting of this Mac was changed, no administrator dialog was
opened, and `MacSystem::authorize` and `MacSystem::write` were never called. Nothing here proves that a change
works on macOS.

## Checks
| Command | Result | Label |
|---|---|---|
| `bash scripts/check.sh` | exit 0: 213 Rust tests, 45 UI unit tests, 68 Playwright tests | MOCK, FIXTURE, LOOPBACK |
| `python3 scripts/loopback-check.py` | exit 0: 480 packets through the built app | LOOPBACK |
| `nm -u target/debug/olkiv-trace` | lists `SCPreferencesCreateWithAuthorization`, `SCNetworkProtocolSetConfiguration`, `SCPreferencesCommitChanges`, `SCPreferencesApplyChanges`, `AuthorizationCreate` | REAL binary, not executed |
| `python/tests` | NOT_RUN (`psutil` missing) | |

## Done when
| Condition | Proof | Label |
|---|---|---|
| Writer compiles into the app | `nm` above; `src-tauri/src/main.rs` gives `MacSystem` to the commands | REAL binary |
| Request to dictionary | `each_request_has_exactly_one_dictionary` | FIXTURE |
| The same, accepted and read back by SystemConfiguration without a commit | `macos_accepts_the_settings_for_one_service_and_nothing_is_saved`. It opens an invented preferences file without authorization and compares its bytes afterwards | FIXTURE |
| One verified physical Ethernet service | `only_a_listed_service_and_valid_settings_are_accepted`; `plan::identified`, shared with the plan | FIXTURE, MOCK |
| No string or argv reaches the privileged call | `no_text_from_the_ui_reaches_the_write`, `the_app_starts_no_program_and_has_one_place_that_writes_settings` (source scan), `granted_commands_exist_and_everything_else_is_refused`, `capability_files_grant_no_shell_or_file_system_permission` | MOCK |
| UI with a mock writer | `e2e/change.spec.ts`: 8 tests at 1440x900 and 1280x800; `src/lib/change.test.ts`. One extra run at the smallest window, 1120x700, passed and is not part of the suite | MOCK |
| Capture held, gap recorded | `a_capture_on_the_adapter_is_held_during_the_write_and_goes_on_with_a_gap`, `a_rollback_is_part_of_the_same_gap`, `a_capture_that_cannot_open_its_port_again_says_why`, `other_captures_and_refused_changes_make_no_gap` | LOOPBACK capture, MOCK writer |

The exception to "no string": an existing DHCP client ID, which the UI cannot supply. See
`docs/adr/0001-adapter-writes.md`.

Deliberate code changes, one at a time: 26 of 30 were caught. The other 4 led to three added assertions (the
command passes on the default-route approval, the permission is given back, an absent adapter is refused) and
to one removed redundant condition. The three were then caught.

Playwright also found a cut-off cell ("On approval") in the adapter table. The column was widened.

## Screenshots (MOCK, browser with a fake native side)
`docs/evidence/task14/`: `form`, `plan`, `result`, `rollback-unknown`, `recovery`, `gap`, `adapters`, each at
both sizes. The values are test values. They do not belong together: for example, the result shows a fixed
sample adapter. Made with `TRACE_SCREENSHOTS=docs/evidence/task14 npx playwright test`.

## Limits, to be checked in H02
- The administrator dialog, the right `system.services.systemconfiguration.network` for this app, and whether
  macOS asks twice.
- Commit, apply, readback times, rollback and recovery on a real USB Ethernet adapter.
- The gateway that macOS reports for a static service without a router.
- Unplugging the adapter during a change.

Other limits:
- Screen Sharing cannot be detected, so every plan says so. Only SSH and remote logins are recognised.
- A capture bound to the old static address ends with `ADDRESS_NOT_AVAILABLE` after the change.
- The new route reader (`macos::routes`) has unit tests but was not compared with `netstat` by a script.
