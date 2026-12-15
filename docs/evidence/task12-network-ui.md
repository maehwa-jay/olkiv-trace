# Task 12 — Network workspace UI

Date: 2026-12-16 01:50 KST. macOS 26.5.2 (25F84), arm64, Playwright 1.66.0 (Chromium 1259).

| Part | Label |
|---|---|
| `e2e/network.spec.ts`: built UI in Chromium, fake native side | MOCK |
| Screenshots in `docs/evidence/task12/` | MOCK. Adapters, addresses and results are test values |
| `src/lib/network.test.ts`, `src/lib/profiles.test.ts` | MOCK |
| `src-tauri/src/tests/scans.rs`: real IPC handler and ICMP socket, 127.0.0.1 only | LOOPBACK |
| Run in the real window below | LOOPBACK ping, REAL adapter list |

The only address that received a probe is 127.0.0.1. No OS setting was changed, and the app still has no
function that could change one.

## Checks
`bash scripts/check.sh` exit 0: 160 Rust tests, 35 UI unit tests, 52 Playwright tests (26 at each of
1440x900 and 1280x800). The network tests also passed 5 times in a row. `python3 scripts/loopback-check.py`
(task 10) still passes: 480 of 480 packets.
Screenshots: `TRACE_SCREENSHOTS=docs/evidence/task12 npx playwright test e2e/network.spec.ts` after a build.

| Done when | Test |
|---|---|
| Both sizes, with screenshots | `e2e/network.spec.ts`, including the clipped-control check, also at 1120x700 |
| Editing a profile triggers no adapter command | `editing a profile triggers no adapter command`: create, change, revert, save and delete call only `app_info`, `list_nics` (the 2 s reading) and the profile commands |
| A scan cannot start without approval | `a scan cannot start without approval` and `a ping takes one address and needs an approval too` in the UI; `nothing_starts_without_an_approval` through the real command |
| Wi-Fi, VPN and virtual adapters visible but locked | `adapters are listed with the state in use, and only Ethernet is not locked` |

23 deliberate code changes, one at a time: 20 were caught at once, the other 3 after assertions were added.
The first screenshots showed a cut-off link state, cut-off evidence and a Save button out of view. These are
fixed, and tests now look for cut-off cells and hidden buttons.

The task 9 test for disabled menus named Network as one of them. Network has a function now, so that test
expects it to be enabled. Settings was added to the disabled ones.

## Run in the real window
For one run, a temporary patch (removed afterwards) operated the page in WebKit. `HOME` was a temporary
folder, so no profile of the user was touched.

```
adapters   14 rows: 8 Ethernet "Read only"; 1 Wi-Fi, 3 VPN, 2 virtual "Locked"
approval   lo0, Addresses (1), 127.0.0.1, expires in 60 s; no result before the approval
results    COMPLETED, 127.0.0.1 Replied, ICMP echo reply, ≤ 0.19 ms, 01:41:05.066
profiles   "Native check" saved, file present in the temporary folder
clipped controls: none. Script errors and policy violations: none. Exit code 0.
```

## Behaviour
- "Check" asks Rust for the exact addresses and sends nothing. The approval box shows the adapter, every
  address, what is left out, the limits and the time left. Changing the address or the adapter withdraws it.
- An adapter is followed by its hardware identity, not by its name.
- State in use and settings saved in macOS are shown apart. Unknown values are called unknown.
- Loading a profile fills in the capture and ping fields and starts nothing. A capture has one port field,
  so it gets the first port, and the screen says so.
- A page load and the end of the app cancel a running scan.

## Limits
- A scan of a physical link was not run (H03). macOS may ask for local network access then.
- The cancel on a page load and at the end of the app has no test: a scan of 127.0.0.1 ends too quickly.
- Physical Ethernet is "Read only" until tasks 13 and 14 add the change transaction.
- Profile import and export exist as commands, but the screen does not offer them.
