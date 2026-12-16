# ADR 0004 — Free-D test generator

Date: 2026-12-17. Status: accepted for task 25. Unproven on real adapters until H08.

## Decision

The generator is its own sending session (`crates/trace-capture/src/generator.rs`). It computes every packet from typed
values (`trace_core::signal`, `trace_core::freed::encode_d1`). It has no access to received packets or recordings, so it
cannot send them again.

**Off by default.** As for a relay (ADR 0003), it takes a plan and a token that works once within 60 seconds. The screen
sends the token only after the user has ticked that the destination is in no robot control network and in no network that
is on air, and has pressed the button that names the destination. An edit takes the plan away. Nothing is stored, neither
in a profile nor elsewhere.

**Where it may send.** The rules and the socket are those of the relay (`relay/gate.rs`): one unicast device in the subnet
of the sending address, direct route, bound to address and interface, TTL 1. There is one exception, which the addendum
asks for: from 127.0.0.1 to 127.0.0.1, when the user has chosen both. No other loopback address is accepted.

**What ends it:** its time, the user, quitting, a reload of the page, an adapter change on its path, a lost path (checked
every 250 ms; four failed reads in a row also end it), the first send error, and sleep. Nothing starts it again.

**Time.** Packet `n` is due `n / rate` after the start, so a late packet does not shift the ones after it. A packet whose
successor is due as well is skipped and counted. A burst to catch up would be no signal of that rate. More than two seconds
late means that the Mac slept, and ends the signal. The clock goes on during sleep. The sending thread has the highest
quality of service of macOS, because wake-ups were otherwise up to 24 ms late.
While it sends, the app also asks macOS not to slow it down when its window is covered (App Nap), which had held packets
back by up to 0.4 s (task 27). The Mac may still go to sleep.

**Never together with a relay.** Both live in one table under one lock (`src-tauri/src/capture.rs`), so of two starts at
the same time only one succeeds.

**Marking.** D1 has no field for "test". TRACE marks a received packet when its sender is the address and port of a signal
of this Mac and its time lies in that run. Packets of another Mac cannot be told from those of a camera, and the Inspector
says so.

## Consequences

- The mark exists only on the screen and only until the page is loaded again. Recordings and exports do not contain it.
- The first send error ends the signal, also one that would pass by itself.
- macOS is no real-time system. Under load a packet can be skipped. The count is on the screen.
- `sent` means accepted by macOS, never received. The screen says so next to the number.
