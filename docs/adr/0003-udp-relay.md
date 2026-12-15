# ADR 0003 — UDP relay

Date: 2026-12-16. Status: accepted for task 16B. Unproven on real adapters until H07.

## Decision

A relay is a part of one running Direct UDP session (`crates/trace-capture/src/relay.rs`). The capture thread reads
the one receiving socket and puts a copy of the payload into the bounded queue of the relay before it does anything
else with the packet. A thread of the relay sends from that queue. Monitoring and recording have queues of their own,
so neither of them can delay a send, and a slow send cannot delay the capture.

**Off by default.** A relay needs a plan, then a token that works once within 60 seconds. The UI sends the token only
when the user presses the button that names the destination. Nothing about a relay is stored, so a restart cannot
start one. A relay that has ended stays ended: the same addresses coming back do not start it again.

**What ends a relay:** the user, the end or failure of its capture, quitting, a reload of the page, an adapter change
or a removed address on its path, and the watch. The watch repeats all checks of the plan four times a second and
compares the result with the confirmed path. If macOS does not answer, the relay ends after four attempts (one
second), because then nobody knows where the data goes.

**Rules** (`relay/gate.rs`). The listen address is one address of this Mac, not "any". The listen and the sending
address each belong to exactly one present physical Ethernet or Wi-Fi adapter with a link. The destination is a
unicast address in the subnet of the sending address, is not this Mac, not the allowed sender, and no broadcast
address of any adapter. The kernel routes to it directly from that adapter.

**The socket** is bound to the sending address with a port chosen by macOS, and to the interface (`IP_BOUND_IF`). Its
TTL is 1, so no router can forward the data even in the moment before the watch notices a changed route. It is not
connected, because a connected UDP socket reports a refusal of the destination instead of sending the next datagram.

**No test exception.** The rules refuse 127.0.0.1 in every role, and they have no switch. Tests that need loopback
bring their own implementation of `RelayGate`, which is compiled only into tests. `main.rs` names `MacGate`, the only
one in the app. `the_app_has_one_gate_and_one_way_to_send` keeps it that way.

## Consequences

- A destination behind a router cannot be used. That is intended.
- The relay stops for a short loss of the link, and somebody has to start it again. The addendum forbids an automatic
  start after a reconnect.
- TRACE cannot see a loop through another relay device. The confirmation says so.
- `sent` counts what macOS accepted. UDP gives no receipt, and the UI says so next to the number.
- The holder of a port in use is found through `libproc`, which shows only programs of the same user. TRACE names it
  and does nothing else with it.
