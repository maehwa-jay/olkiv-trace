# Task 22 — Route table, route lookup and ARP table (addendum V2, C18)

Date: 2026-12-16, 21:54 KST. macOS 26.5.2 (25F84), arm64. Branch `v0.2`.
Nothing was changed in macOS. The only packets went to 127.0.0.1, from tests and from `loopback-check.py`.

## What was built
- `trace_net::route` reads the IPv4 routes (`sysctl NET_RT_DUMP`) and the ARP cache (`NET_RT_FLAGS`), and asks the
  kernel for the route to one address (`RTM_GET` on a routing socket). No other program is started.
- Commands `read_routes`, `read_neighbors` and `lookup_route`; `trace-cli routes --json`, `neighbors --json` and
  `route <ipv4>`.
- Tab `Network › Routes & ARP`. It reads both tables when it is opened and on `Read again`, and shows the time.
- A default route that counts only for traffic bound to its interface, as a VPN adds one, is marked as such. Copies that
  macOS makes for single addresses are hidden until asked for, because there can be hundreds.
- States of an ARP entry: learned, expired, without expiry, incomplete, unknown. No text calls a device offline. A table
  that cannot be read shows an error, never an empty table.
- The reader that adapter changes use (`macos::routes`, `is_direct`, `neighbor`) now shares the new parser. Its tests are
  unchanged and pass.

## Results
| Check | Label | Result |
|---|---|---|
| `bash scripts/check.sh` | FIXTURE, MOCK, LOOPBACK | exit 0: 359 Rust, 102 UI unit, 188 Playwright tests (`task22/check-summary.txt`) |
| `python3 scripts/compare-routes.py target/debug/trace-cli` | REAL | exit 0, all agree (`task22/compare-routes.txt`) |
| `python3 scripts/compare-nics.py target/debug/trace-cli` | REAL | exit 0: 143 comparisons, all agree |
| `python3 scripts/loopback-check.py` | LOOPBACK | exit 0: 481 of 481 packets (`task22/loopback-run.txt`) |

| Done when | Test |
|---|---|
| Default, connected, host and VPN routes | `the_route_table_tells_default_connected_host_and_vpn_routes_apart`: messages laid out by hand, also blocked routes, a gateway that is not IPv4, a mask with a hole, and the table cut off at each byte |
| Incomplete ARP entries | `neighbors_have_a_state_and_an_incomplete_entry_has_no_hardware_address` |
| `netstat -rn -f inet`, `route -n get`, `arp -an` | `scripts/compare-routes.py`: destination, prefix, next hop, interface, scope; hardware address and expiry; destination, next hop, interface and source address |
| Nothing is sent | `reading_works_while_nothing_can_be_sent`: all three reads work in a sandbox in which macOS refuses outgoing traffic. In the same sandbox an approved ping of 127.0.0.1 fails with EPERM, so the refusal is real. `a_question_about_a_route_is_never_a_change` checks the bytes of the question |
| Screens | `e2e/routes.spec.ts`, English and Korean, 1440x900 and 1280x800. Pictures (MOCK) in `task22/` |

28 runs with a deliberate code change: all caught. Three of them were at first caught only by the type check, so
they were repeated in a form that compiles, and the tests caught those too.

## Two differences between the tools, not faults
- `netstat -rn` leaves out copies of routes that lead to a gateway; `netstat -arn` shows them. Both were compared.
- `route get 224.0.0.0` takes an address that ends in zeros for a network. TRACE always asks for one host, so the script
  uses `route get -host`.

## Limits
- This Mac had no incomplete ARP entry and no wired link during the comparison. Incomplete entries are proven only by
  fixtures. `arp -an` shows no expired state, so learned and expired were not compared with a tool.
- The printed comparison hides site addresses. Copies for single addresses are only counted, since they name visited hosts.
- The tab was not looked at in the native window; its commands were tested through the real IPC handler.
- `sandbox-exec` is marked as deprecated by Apple. If macOS removes it, the test fails instead of passing silently.
- `python/tests`: NOT_RUN, `psutil` missing. Reference code that the app does not use.
