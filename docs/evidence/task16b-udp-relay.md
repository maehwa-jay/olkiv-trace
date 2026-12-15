# Task 16B — One-way UDP relay

Date: 2026-12-16 04:23 KST. macOS 26.5.2, arm64, rustc 1.97.1, Playwright 1.66.0.

**No relay ever ran over a physical adapter or with the shipped rules: NOT_RUN, pending H07.** Every datagram of
these tests was sent to 127.0.0.1. The design is in `docs/adr/0003-udp-relay.md`.

| Part | Label |
|---|---|
| `crates/trace-capture/src/relay/tests.rs`: sender socket → real capture and relay → receiver socket | LOOPBACK, with the sending socket of the app and test rules that allow 127.0.0.1 |
| `src-tauri/src/tests/relays.rs`: the same through the commands of the app | LOOPBACK, with a sending socket of the test. Adapter changes are MOCK |
| `crates/trace-capture/tests/relay_path.rs`: the rules of the app | FIXTURE, invented adapters |
| `the_gate_of_the_app_refuses_loopback_in_every_role`, `the_app_itself_allows_no_relay_on_loopback` | REAL adapter list, read only |
| `trace_net::ports`: program that holds a port | REAL, own sockets |
| `e2e/relay.spec.ts`, `src/lib/relay.test.ts`, `docs/evidence/task16b/*.png` | MOCK. The values are test values |

## Checks
| Command | Result |
|---|---|
| `bash scripts/check.sh` | exit 0: 324 Rust tests, 78 UI unit tests, 126 Playwright tests |
| Relay tests of both crates, 8 more runs each | 0 failures |
| `python3 scripts/loopback-check.py` | exit 0 (LOOPBACK, real window, capture without a relay) |
| `python/tests` | NOT_RUN (`psutil` missing) |

Screenshots: `TRACE_SCREENSHOTS=docs/evidence/task16b npx playwright test e2e/relay.spec.ts` after a build.

## Done when
| Condition | Test |
|---|---|
| Identical bytes, datagram count, source address | `datagrams_reach_the_destination_once_and_unchanged`: 205 datagrams, among them damaged D1, an empty one and one of 20,000 bytes |
| Sender filter | `only_the_allowed_sender_is_handed_on` |
| Nothing sent while off | `nothing_is_sent_before_the_confirmed_start`, `no_relay_starts_on_its_own` |
| Port conflict, no sharing or killing | `a_port_in_use_is_neither_shared_nor_taken`, `the_holder_of_a_port_is_named` |
| Loop prevention | `a_datagram_of_the_relay_does_not_go_round`, `the_destination_is_never_this_mac_the_sender_or_a_group` |
| Nothing sent after stop, port reuse | `nothing_is_sent_after_the_stop_and_the_ports_are_free` |
| Loopback exception not reachable in production | `the_app_itself_allows_no_relay_on_loopback`, `the_app_has_one_gate_and_one_way_to_send` (reads the source) |
| A stalled UI or disk delays no send | `a_stalled_ui_and_a_stalled_disk_delay_no_send`, `a_ui_that_hangs_delays_no_send`: every send under 250 ms |
| Ends on adapter or address loss and stays off | `a_lost_path_ends_the_relay_for_good`, `an_adapter_change_ends_the_relays_of_the_adapter_for_good` (simulated loss) |
| Removal of a secondary address ends the relay first | `the_relay_ends_before_its_address_is_removed` |
| Example values only on request | `nothing is filled in, and the example is loaded only on request` |

54 deliberate code changes: 43 were caught at once and 9 after added assertions. One led to removed code. One
changes nothing for TCP and UDP sockets (the protocol check in `ports.rs`).

## Limits
- The filter test names a sender that never sends, because this Mac has only one loopback address. Two real senders
  at once are unproven.
- Unproven until H07: that the XR BOX and Disguise accept this path, how macOS treats a socket whose address has just
  gone, and real cable loss. The watch looks four times a second, so up to about 250 ms can pass before a loss is
  noticed.
- The relay was not started in the native window. That needs an adapter that the rules allow.
- Relay settings are not in profiles, recordings or exports yet. That is task 16C.
- The rates of task 17 and 100 start/stop cycles were not run here.
