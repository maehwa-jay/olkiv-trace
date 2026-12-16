# Task 23 — Continuous ping and TCP port check (addendum V3, C19)

Date: 2026-12-16, 22:39 KST. macOS 26.5.2 (25F84), arm64. Branch `v0.2`.
Nothing was changed in macOS. Every real packet went to 127.0.0.1.

## What was built
- The scan engine (`trace_net::scan`) now runs three kinds of job: scan, continuous ping (`scan/ping.rs`) and TCP port
  check (`scan/tcp.rs`). They share the single-use token of 60 s, the on-link check at the offer and before each packet,
  the cancel, and the rule that one job runs at a time. A new offer of any kind replaces the one before.
- Ping: one address, one request per second, no request later than 10 minutes after the first one. Sent, replied, no reply
  within 1 s and not sent by macOS are counted apart, with the shortest, average and longest round trip and a graph.
- TCP: one address, 1 to 8 ports, 50 ms apart, 2 s for an answer. Open, refused, timed out, unreachable and error are told
  apart; a port without a result after a cancel has its own state. TTL 1 and the binding to the adapter keep it on the link.
- Commands `offer_ping`, `offer_tcp_check`, `ping_report`, `tcp_report`. `start_scan` and `cancel_scan` serve all three.
  A page reload and the end of the app cancel them, as before.
- Tab `Network › Ping & TCP`. The approval names the adapter, the device and the ports, and warns that a port can belong to
  the control of a device. An edit, another adapter or another check takes the approval away.

## Results
| Check | Label | Result |
|---|---|---|
| `bash scripts/check.sh` | FIXTURE, MOCK, LOOPBACK | exit 0: 383 Rust, 111 UI unit, 206 Playwright tests (`task23/check-summary.txt`) |
| Ping and TCP check of 127.0.0.1 through the IPC handler | LOOPBACK | 3 of 3 replies, 0.09 to 0.19 ms; one port open, one refused (`task23/real-loopback.txt`) |
| `python3 scripts/loopback-check.py` | LOOPBACK | exit 0 (`task23/loopback-run.txt`) |

| Done when | Test |
|---|---|
| Approval | `nothing_is_sent_without_a_valid_approval` (ping), `nothing_is_asked_without_a_valid_approval` (TCP): no, wrong, replaced, expired, withdrawn and used token |
| On-link refusal | `only_one_address_on_the_link_is_accepted`, `only_valid_ports_of_one_address_on_the_link_are_accepted`, and a route that changes while the job runs |
| Every limit | `a_ping_asks_once_per_second_and_ends_after_ten_minutes`, `a_slow_or_sleeping_mac_never_sends_faster_to_catch_up`, `eight_silent_ports_are_asked_once_each_at_the_limited_rate` |
| Cancel | `cancel_ends_the_ping_and_nothing_is_sent_afterwards`, `cancel_ends_the_check_and_every_port_has_a_result` |
| Five TCP results | `the_five_results_are_told_apart`, `each_error_of_macos_has_its_own_meaning` |
| Open and refused port, no byte received | `a_real_listener_is_open_and_gets_no_byte_and_a_closed_port_refuses` reads until the connection is closed |
| Statistics of a real ping | `a_continuous_ping_of_this_mac_reports_its_statistics_until_it_is_cancelled` |
| Screens | `e2e/reach.spec.ts`, English and Korean, 1440x900 and 1280x800. Pictures (MOCK) in `task23/` |

38 deliberate code changes: 30 caught at once, 6 after added or sharper tests, and 2 led to changed code. One of these two
was a fault: after a stop that failed, the screen could have asked for the report twice as often. The other removed a
check that had no effect.

## One failure of an older test
The first full run failed once in `sessions_are_limited_and_all_end_when_the_page_goes_away` (task 17): one of eight UDP
ports was in use right after the captures had ended (`AddrInUse`). The code of captures was not touched by this task. The
test then passed 150 times alone, 60 times together with the tests that open ports, 6 times in the full set of the app,
and in the next `check.sh`. Likely another socket on this Mac got the port in between; this is not proven. The test is unchanged.

## Limits
- No probe left this Mac. Timed out and unreachable are proven with a simulated device only; a real device (H03) and the
  macOS question for local network access are untested.
- macOS repeats the request for a connection after about 1 s by itself, so a silent port gets more than one packet.
- The tab was not operated in the native window; its commands were tested through the real IPC handler.
- A ping does not go on while the Mac sleeps, and the 10 minutes do not count that time.
- `python/tests`: NOT_RUN, `psutil` missing. Reference code that the app does not use.
