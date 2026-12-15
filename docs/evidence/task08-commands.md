# Task 8 — Tauri commands, batched events and TypeScript contracts

Date: 2026-12-16 00:49 KST. macOS 26.5.2 (25F84), arm64, rustc 1.97.1, Tauri 2.13.1.

| Part | Label |
|---|---|
| Command tests in `src-tauri/src/tests/`: real IPC handler, real capability file, mock window | LOOPBACK for UDP, REAL for the adapter list and the pcap permission path, FIXTURE for profiles |
| Failing capture source in `src-tauri/src/capture.rs` | MOCK |
| `src/lib/api.test.ts`: fake native side | MOCK |
| Run in the real window below | LOOPBACK |

No packet went anywhere but 127.0.0.1, and no OS setting was changed. The React screen does not use
the commands yet (task 9).

## Checks
`bash scripts/check.sh` exit 0: 127 Rust tests, 6 UI tests. The 19 app tests that existed at that point
also passed 10 times in a row; two more were added afterwards.

| Done when | Test |
|---|---|
| Command-level tests | `packets_reach_the_ui_in_batches_until_the_session_is_stopped`, `batches_arrive_about_ten_times_a_second`, `profiles_are_created_changed_exported_imported_and_deleted`, `the_adapters_of_this_mac_are_listed` |
| Invalid input | `invalid_requests_have_typed_errors`, `invalid_profiles_and_stale_ids_have_typed_errors_and_change_nothing` |
| Stale session IDs | `a_session_id_is_stale_once_it_was_stopped` |
| No shell or unrestricted file permission | `capability_files_grant_no_shell_or_file_system_permission`; `granted_commands_exist_and_everything_else_is_refused` also calls shell, fs, event and window commands through IPC and sees them refused |
| Matching TypeScript contracts | `the_typescript_samples_are_what_rust_serializes` writes real Rust values to `src/lib/contracts.samples.ts`; `npm run typecheck` compares them with `contracts.ts` |

20 deliberate changes to the Rust code, the capability file and the CSP, one at a time, are all caught.
Two of them (the byte count of a batch, packets still queued at the stop) were caught only after two
tests were added. 4 of 4 deliberate changes to `contracts.ts` fail the type check.

## Behaviour
- Batches go through a Tauri `Channel`, so the window needs no event permission.
- A batch holds at most 500 packets and 256 KiB of payload. Packets beyond that are still measured, and
  counted in `omittedPackets`, apart from `queueDrops` and `kernelDrops`.
- The UI acknowledges each batch. With three unacknowledged, sending pauses and measuring goes on, so a
  stalled UI cannot fill the memory. The last batch is always sent.
- At most 16 sessions run at once. A failed session stays listed until it is stopped.
- A page load and the end of the app stop every session.
- No command takes a path. Profile export and import pass the document as text, and reading capture files
  is not offered to the UI.

## Run in the real window
The mock window cannot show that WebKit, the CSP and a page reload behave as expected. For one run, a
temporary patch (removed afterwards) started a capture on 127.0.0.1:45139 from the page, logged every
acknowledgement and reloaded the page after 5 s. Python sent 600 D1 packets at up to 600 pps.

```
--- before reload   (lsof -nP -a -p <pid> -iUDP)
olkiv-tra 35207  jay    6u  IPv4 ...  UDP 127.0.0.1:45139
--- after reload    (lsof -nP -a -p <pid> -i)
(no socket)
48 acks, packets 600, largest batch 48
```

All 600 packets reached the page. Batches of 48 packets are above the 8 KiB limit where Tauri changes
from script evaluation to a fetch, so that path works with the CSP. The reload released the port.

## Limits
- The type check finds missing, unknown and wrongly typed fields. It does not find a TypeScript variant
  that Rust no longer has, or a new Rust error that nobody added to the samples.
- An argument of the wrong JSON type is refused by Tauri with text. `api.ts` turns it into `IPC_FAILED`.
- Stopping sessions at the end of the app was not tested (task 17). macOS releases the sockets anyway.
- Live pcap through the app was not seen, because this Mac refuses it with `PERMISSION_DENIED`.
