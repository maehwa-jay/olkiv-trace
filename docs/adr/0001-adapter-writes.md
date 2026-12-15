# ADR 0001: how TRACE changes the IPv4 settings of an adapter

Date: 2026-12-16. Status: accepted, not yet proven on hardware (H02 NOT_RUN).

## Decision
The app itself writes the settings, as the ordinary user, through SystemConfiguration:

1. `AuthorizationCreate` asks for `system.services.systemconfiguration.network`. macOS shows its own
   administrator dialog. The app never sees a password.
2. `SCPreferencesCreateWithAuthorization` opens the network settings with that authorization, and
   `SCPreferencesLock` locks them against other programs.
3. The adapter is read again. It must still be the same physical Ethernet hardware with one enabled service.
4. `SCNetworkProtocolSetConfiguration`, `SCPreferencesCommitChanges`, `SCPreferencesApplyChanges`.
5. The authorization is destroyed after every change, whatever the result.

This is in `crates/trace-net/src/system.rs`, behind the trait `AdapterSystem`. Plan, confirmation, readback,
rollback and recovery are in `trace_net::change` and do not know about macOS. Every test uses a simulated Mac.

## Not chosen
- **Running the app as root**: forbidden by the project rules.
- **`networksetup` or a script with administrator rights**: needs a command line made from user input, and
  reports errors only as text.
- **An own privileged helper** (`SMAppService`, XPC): a permanently installed root program with its own
  interface to protect, and it needs a signed release. It is worth another look only if H02 shows that the way
  above does not work.

## What can reach the write
This is about changes of the existing service. ADR 0002 adds a separate service for a secondary address.

Only `Ipv4Settings`: static with an address, a prefix and an optional router, or DHCP. Addresses are numbers and
are formatted again for macOS. The UI sends a plan token and the default-route approval, no settings.

One free text exists: the DHCP client ID that a service already has. It is needed to restore such a service
exactly. It comes from macOS or from the local change record, never from the UI, must have 1 to 254 bytes
without control characters, and is stored as a value, not interpreted.

The ID of the service is only compared with the IDs that macOS lists.

## Consequences
- The dialog can appear a second time if macOS does not keep the right for the whole change. Unverified.
- Closing the app during a change is covered only by the record on disk: the next start offers a recovery.
- Captures on the adapter are held from the first write until the result is settled, and show the gap.
- A service whose IPv4 is switched off cannot be changed, and a recovery does not switch it on.
- Whether macOS accepts the write from an unsigned or ad-hoc signed app is unverified until H02.
