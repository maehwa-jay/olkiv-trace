# Task 16 — Diagnostics

Date: 2026-12-16 03:10 KST. macOS 26.5.2 (25F84), arm64, Playwright 1.66.0.

| Part | Label |
|---|---|
| `crates/trace-core/tests/diagnosis.rs`: the rules, with invented observations | FIXTURE |
| `src/lib/diagnostics.test.ts`: what the UI reports to the rules | MOCK |
| `e2e/diagnostics.spec.ts` and the screenshots in `docs/evidence/task16/` | MOCK. Adapters, addresses and packets are test values |
| `docs/evidence/task16/window-run.txt`: real window, command and rules, real UDP on 127.0.0.1 | LOOPBACK |

Packets went to 127.0.0.1 only. No OS setting was changed and no probe was sent.

## Checks
`bash scripts/check.sh` exit 0: 253 Rust tests (20 new), 62 UI unit tests (10 new), 98 Playwright tests
(20 new, 10 at each of 1440x900 and 1280x800). `python3 scripts/loopback-check.py` exit 0, 480 of 480 packets.
Screenshots: `TRACE_SCREENSHOTS=docs/evidence/task16 npx playwright test e2e/diagnostics.spec.ts` after a build.

| Done when | Test |
|---|---|
| Each stage confirmed, failed and unknown | `link_…`, `reachability_…`, `udp_…`, `d1_…`, `receiver_host_…` and `application_confirmed_failed_and_unknown`, and those next to them |
| A receiver-host observation never becomes application confirmation | `nothing_but_the_operator_settles_the_application_stage` goes through 1080 combinations of capture, capture point, method, state and adapter. In the UI: `packets at the receiver host do not confirm the application` |
| UI tests with screenshots | `e2e/diagnostics.spec.ts` |

The UI tests use a fake native side, which does not have the rules. So Rust writes nine situations with the
answer of the real rules into `contracts.samples.ts`. The tests check that the UI reports exactly the
observations of a situation, and then show that answer.

40 deliberate code changes: 37 were caught at once, the other 3 after assertions were added.
The run in the window showed "All confirmed" while the link was still unknown. It now says
"Application confirmed".

## Rules
| Stage | Confirmed | Failed | Otherwise unknown, for example |
|---|---|---|---|
| Link | macOS reports a link | No link, or adapter not connected | State not reported |
| Reachability | Ping answer, or ARP answer (inferred) | The adapter has no address, or the target is outside its subnets | No ping answer, answer older than 5 minutes or from before a link loss |
| UDP | A packet in the last 5 s | 5 s or more of listening without one | No capture, no permission, capture held or just started |
| D1 | A current valid stream | UDP arrives, but no valid D1 | No UDP, or the valid stream just fell silent |
| Receiver host | Valid D1 addressed to this Mac, stated to be the receiver (inferred) | Nothing or no valid D1 there | Capture anywhere else |
| Application | Operator says so | Operator says no | Not answered |

- The capture point is a statement of the operator. It is dropped when the method or interface changes. The
  answer about the application is dropped when a new capture starts.
- "Continue with" names the first failed stage, or else the first open one after the last confirmed one.
- A silent passive capture at an ordinary port leads to a mirror port, a TAP or a capture at one of the hosts.
  The screen says that promiscuous mode does not help.

## Limits
- TRACE cannot check the stated capture point. This is why that stage is never more than "inferred".
- The rules were not tried with real devices, a mirror port or a TAP (H03 to H05).
- In the window run no adapter and no target were chosen, so both stages were unknown. Their other results are
  proven only by rule tests and the mock UI.
- The diagnosis is shown, but not saved or exported. M10 names a diagnostic log, so tasks 16C and 19 have to
  look at this.
- The Korean texts are complete, but the language cannot be switched yet (task 17).
