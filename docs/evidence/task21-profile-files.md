# Task 21 — Profile import and export (addendum V1, C17)

Date: 2026-12-16, 21:38 KST. macOS 26.5.2 (25F84), arm64. Branch `v0.2`.
No network setting was changed. The only datagrams went to 127.0.0.1.

## What was built
- `Network › Profiles` has the buttons `Import…` and `Export…`. Both are blocked while a profile has unsaved changes.
- Import: the page reads the one file that the user picked. A new command, `preview_profile_import`, returns what would
  be added. The screen shows the file name, the number of profiles, each name with address, target and ports, and whether
  a name is already saved or occurs twice in the file. Only `Add profiles` calls `import_profiles`, with the same text.
- Rust checks the document again when it is imported. Either every profile is added under a new ID, or none. Saved
  profiles are never replaced, also when the name is the same.
- Export: the user chooses the profiles after a notice about the site addresses. `export_profiles` now writes the file
  itself, into the folder of the recordings, and returns folder and name. Before, it returned the text to the page.
  The file can be read by the user alone, never replaces another one, and is listed under Sessions.
- In Demo mode, both commands are refused and nothing reaches Rust or a file.

## Results
| Check | Label | Result |
|---|---|---|
| `bash scripts/check.sh` | FIXTURE, MOCK, LOOPBACK | exit 0: 350 Rust, 98 UI unit, 174 Playwright tests (`task21/check-summary.txt`) |
| `python3 scripts/loopback-check.py` | LOOPBACK | exit 0: 481 of 481 packets in the built debug app (`task21/loopback-run.txt`) |

| C17 | Test |
|---|---|
| Round trip of three profiles | `three_profiles_go_to_a_file_and_into_another_app`: through the commands, a real file and a second store |
| v0.1.0 file | `an_export_of_version_0_1_0_is_imported_and_exported_unchanged`. The fixture was written by the code of v0.1.0 (commit 99348f8) and comes back byte for byte |
| Duplicate names | `a_preview_names_what_an_import_adds_and_saves_nothing`, and the preview on the screen |
| Damaged, oversized, unknown fields | `a_bad_import_adds_nothing`, `unknown_fields_are_refused_at_every_level` (five levels, and a document cut off at each byte), `a file that is too large is not read, and damaged text does not reach Rust` |
| Cancel after the preview | `a file is shown before it is added`: no command that writes was called |
| No new file permission | `capability_files_grant_no_shell_or_file_system_permission`. The only new grant is the command `preview_profile_import`, which takes text and no path |
| An export stays in its folder | `an_export_stays_in_its_folder_and_replaces_no_file` |
| Screens | `e2e/profile-files.spec.ts`, English and Korean, 1440x900 and 1280x800. Pictures (MOCK) in `task21/` |

15 mutations: 14 caught at once. The last one, not clearing the file field after a choice, was caught after an added
assertion.

One existing command test, `profiles_are_created_changed_exported_imported_and_deleted`, now reads the exported document
from the file, because the command no longer returns it. Its assertions are the same.

## Limits
- **The file panel of macOS was not tried in the native window.** `wry` 0.58.2 implements it (`run_file_upload_panel`),
  and Chromium opened its own panel in the tests. The panel of `wry` does not filter by file type, so any file can be
  picked; a wrong one is refused with a reason. A person should try the two buttons once in the app.
- "Show in Finder" was called only on the fake native side.
- When several profiles of a file are invalid, the screen names the first one.
- `python/tests`: NOT_RUN, `psutil` missing. Reference code that the app does not use.
