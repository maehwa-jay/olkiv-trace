# Task 11 — scan and ping engine

Date: 2026-12-16 01:30 KST. macOS 26.5.2 (25F84), arm64, Darwin 25.5.0, rustc 1.97.1.

The only address that received a probe is 127.0.0.1. Nothing here shows a scan of a real network, and no
OS setting was changed.

| Part | Label |
|---|---|
| `crates/trace-core/tests/scan.rs`, unit tests in `trace-net/src/icmp.rs` and `macos.rs` | FIXTURE |
| `crates/trace-net/tests/scan.rs` | MOCK network with a simulated clock |
| `crates/trace-cli/tests/probe.rs` and the runs below | LOOPBACK, real ICMP socket |
| Route and neighbour table comparison below | REAL, read only |

## Checks
`bash scripts/check.sh` exit 0: 157 Rust tests, 19 UI unit tests, 30 Playwright tests. The scan and probe
tests also passed 8 times in a row.

| Done when | Test |
|---|---|
| 256 addresses | `at_most_256_addresses`, `targets_off_the_link_or_behind_a_gateway_are_refused` |
| 20 probes per second | `answering_devices_are_probed_once_each_at_the_full_rate`: 256 sends, 20 in the busiest second |
| 8 in flight | `at_most_eight_probes_wait_for_an_answer` |
| Timeout | `an_answer_counts_up_to_the_timeout_and_not_after_it`, `an_answer_that_waited_while_the_app_stood_still_is_not_missed` |
| Cancellation | `cancel_ends_the_scan_and_nothing_is_sent_afterwards` |
| Off-link and gateway-routed targets refused | `targets_off_the_link_or_behind_a_gateway_are_refused`, `a_route_that_changes_during_the_scan_stops_it` |
| No approval, no probe | `nothing_is_sent_without_a_valid_approval`: missing, wrong, replaced, withdrawn, expired and reused |
| ARP and ICMP evidence, no reply is unknown | `arp_counts_only_when_it_is_newer_than_the_probe`, `a_reply_must_match_the_address_and_the_number_of_a_probe` |
| Real ping of 127.0.0.1 without root | `an_approved_ping_of_this_mac_is_answered_without_root` |

38 deliberate code changes, one at a time: 37 were caught, one of them only after an added assertion. The
remaining one (`>` for `>=` at the 256 limit) changes nothing, because CIDR blocks have power-of-two sizes.

## LOOPBACK run, user ID 501
```
$ target/debug/trace-cli probe lo0 127.0.0.1
{"interface":"lo0","addresses":["127.0.0.1"],"excluded":[]}
{"code":"APPROVAL_REQUIRED"}
exit 1
$ target/debug/trace-cli probe lo0 127.0.0.1 --approve
{"interface":"lo0","addresses":["127.0.0.1"],"excluded":[]}
{"scanId":1,"interface":"lo0","state":"COMPLETED","targetCount":1,"results":[{"address":"127.0.0.1","status":"REPLIED","rttMs":0.09579199999999999,"arp":{"state":"ABSENT"},"unixMicros":1797352144718614}]}
exit 0
$ target/debug/trace-cli probe lo0 8.8.8.8 --approve          (refused, nothing sent)
{"code":"INVALID_TARGETS","reason":{"code":"OFF_LINK"}}
$ target/debug/trace-cli probe utun4 192.0.2.1 --approve      (refused, nothing sent)
{"code":"VPN_UNSUPPORTED"}
$ target/debug/trace-cli probe en8 192.0.2.1 --approve        (refused, nothing sent)
{"code":"LINK_DOWN"}
```

## REAL comparison of what the engine reads from the OS
A temporary test, not committed, compared the two OS readers with the macOS tools. Addresses are left out.

- Neighbour table against `arp -an`: 8 entries with the same hardware address, 1 incomplete in both,
  0 different.
- Routes against `route -n get -ifscope <interface> <address>` for 13 addresses on en0, lo0, utun4 and en8:
  21 direct in both, 31 not direct in both, 0 different.

## Behaviour
- `Scanner::offer` lists the exact addresses and sends nothing. Its token starts that list once, within
  60 seconds. The token proves which list was approved, not that a person approved it; the UI has to ask.
- A request covers one address or one CIDR block inside a subnet of the chosen adapter. The network,
  broadcast and own addresses are left out. VPN adapters and adapters without link are refused.
- The route of every address is checked for the offer and again before its probe. One address behind a
  gateway refuses or stops the whole scan. Probes have TTL 1, so a router would not forward them.
- `UNKNOWN` covers no reply, a failed send, an interrupted probe and one that was never sent.
- An ARP entry that existed before the probe does not count as an answer, because it can outlive its
  device. A device that blocks ICMP can therefore be `ARP_ONLY` in one scan and `UNKNOWN` with a cached
  hardware address in the next.

## Limits
- Discovery over a physical adapter, real ARP answers to a probe and a real timeout are untested (H03).
- 254 silent addresses take about 32 seconds, because each of the 8 places waits 1 second.
- The limits hold inside one app. A second copy or `trace-cli` running at the same time has its own.
- macOS can ask for, or refuse, local network access per app. Its effect on the app bundle is untested. A
  refusal would appear as a failed send or as no reply.
