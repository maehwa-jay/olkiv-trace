# ADR 0002: a secondary IPv4 address is a macOS service of its own

Date: 2026-12-16. Status: accepted, not yet proven on hardware (H06 NOT_RUN).

## Decision
TRACE adds the address as a second network service on the same interface: IPv4 "Manually", one address, the
prefix typed by the user, no router, last in the service order. It uses the authorization, the lock and the
commit of ADR 0001. The service that the adapter already has is never written, so DHCP, router and DNS settings
stay as they are.

The code is `trace_net::secondary`, behind the trait `SecondarySystem`. The macOS part is in `system.rs`.

## Not chosen
- **A second address in the existing service**: rewrites the settings that must stay, and is impossible with DHCP.
- **An alias through `ifconfig` or `SIOCAIFADDR`**: needs root, and macOS does not know about the address.

## Ownership
- macOS gives the service an ID before anything is saved. TRACE stores that ID, the adapter and the previous
  state in `secondary-address.json` first. Without that record nothing is saved.
- TRACE removes a service only if ID, interface, hardware address, address, prefix and the missing router all
  match. A new name or a disabled service does not matter. Everything else is "unclear" and left to the user.
- Nothing is removed at a start of the app. The service stays after a restart of the Mac as well. This differs
  from a temporary alias, and the plan says so.
- One address at a time. While it exists, a Static/DHCP change of the adapter is refused, because the adapter then
  has two enabled services.

## What has to stay
After a step TRACE reads macOS again and compares the addresses of the adapter, its service, the router, the DHCP
lease, the interface of the default route and the DNS servers with the state before. If one is gone or different
for 15 s, the new service is taken back.

## Lock
The way through the administrator dialog is unproven. So an address can be planned, but is added only if the last
Static/DHCP change of this app on this Mac ended as `APPLIED`, which means that macOS showed the new settings in
use. That is what H02 does. Rust decides, the UI only shows it. A removal is never locked.

The proof is the last change record. If a later change fails, the addition is locked again until one succeeds.

## Consequences
- If this Mac has no default route at all, macOS may choose the new service for one. TRACE then takes it back.
- Another event in the same 15 s, such as a new Wi-Fi network with other DNS servers, also ends in a removal.
- TRACE cannot know whether another device has the address. If macOS finds a conflict and does not use the address,
  the result is "not in use", and the service is taken back.
- The services of other network locations are not seen. After a switch of the location the address is "not found".
