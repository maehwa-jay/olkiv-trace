# Task 4 — read-only NIC inventory

Date: 2026-12-16 00:18 KST. macOS 26.5.2 (25F84), arm64, Darwin 25.5.0.

| Part | Label |
|---|---|
| Comparison of `trace-cli nics --json` with `ifconfig`, `networksetup` and `netstat` | REAL |
| Service parsing in `crates/trace-net/tests/services.rs` | FIXTURE: an invented preferences file, read through the real SystemConfiguration calls |
| Joining, hotplug removal, VPN, shared MAC in `crates/trace-net/tests/inventory.rs` | FIXTURE, except `this_host_has_a_loopback_interface`, which is REAL |

## Sources
| Value | Source |
|---|---|
| Interfaces, current MAC, IPv4 and mask | `getifaddrs` |
| Speed | `sysctl NET_RT_IFLIST2`, shown only while the link is up |
| Service name, order, enabled, DHCP/static, saved address and router | SystemConfiguration preferences, current location |
| Kind, hardware name, hardware MAC | `SCNetworkInterface` |
| Link, router in use, primary interface | SystemConfiguration dynamic store, one read for all values |

No value comes from command output, and no setting is written.

## REAL comparison
`python3 scripts/compare-nics.py target/debug/trace-cli` compares every interface in `ifconfig -a` and
every service in `networksetup -listallnetworkservices`. Values were compared in full. The printed text
hides the device half of each MAC address, and the names of three VPN services were replaced afterwards
with VPN-A to VPN-C.

```
== ifconfig
ok   interfaces: ['anpi0', 'anpi1', 'anpi2', 'ap1', 'awdl0', 'bridge0', 'en0', 'en1', 'en2', 'en3', 'en4', 'en5', 'en6', 'en8', 'gif0', 'llw0', 'lo0', 'stf0', 'utun0', 'utun1', 'utun2', 'utun3', 'utun4']
ok   anpi0 mac: 'e6:e3:ab:xx:xx:xx'
ok   anpi0 ipv4: []
ok   anpi0 link: 'DOWN'
ok   anpi1 mac: 'e6:e3:ab:xx:xx:xx'
ok   anpi1 ipv4: []
ok   anpi1 link: 'DOWN'
ok   anpi2 mac: 'e6:e3:ab:xx:xx:xx'
ok   anpi2 ipv4: []
ok   anpi2 link: 'DOWN'
ok   ap1 mac: 'de:5c:b0:xx:xx:xx'
ok   ap1 ipv4: []
ok   ap1 link: 'DOWN'
ok   awdl0 mac: '26:32:0d:xx:xx:xx'
ok   awdl0 ipv4: []
ok   awdl0 link: 'UP'
ok   bridge0 mac: '36:cf:79:xx:xx:xx'
ok   bridge0 ipv4: []
ok   bridge0 link: 'DOWN'
ok   en0 mac: '86:6f:e3:xx:xx:xx'
ok   en0 ipv4: [('172.30.1.56', '255.255.255.0')]
ok   en0 link: 'UP'
ok   en1 mac: '36:cf:79:xx:xx:xx'
ok   en1 ipv4: []
ok   en1 link: 'DOWN'
ok   en2 mac: '36:cf:79:xx:xx:xx'
ok   en2 ipv4: []
ok   en2 link: 'DOWN'
ok   en3 mac: '36:cf:79:xx:xx:xx'
ok   en3 ipv4: []
ok   en3 link: 'DOWN'
ok   en4 mac: 'e6:e3:ab:xx:xx:xx'
ok   en4 ipv4: []
ok   en4 link: 'DOWN'
ok   en5 mac: 'e6:e3:ab:xx:xx:xx'
ok   en5 ipv4: []
ok   en5 link: 'DOWN'
ok   en6 mac: 'e6:e3:ab:xx:xx:xx'
ok   en6 ipv4: []
ok   en6 link: 'DOWN'
ok   en8 mac: 'b4:e9:b8:xx:xx:xx'
ok   en8 ipv4: []
ok   en8 link: 'DOWN'
ok   gif0 mac: None
ok   gif0 ipv4: []
ok   gif0 link: 'UNKNOWN'
ok   llw0 mac: '26:32:0d:xx:xx:xx'
ok   llw0 ipv4: []
ok   llw0 link: 'UNKNOWN'
ok   lo0 mac: None
ok   lo0 ipv4: [('127.0.0.1', '255.0.0.0')]
ok   lo0 link: 'UNKNOWN'
ok   stf0 mac: None
ok   stf0 ipv4: []
ok   stf0 link: 'UNKNOWN'
ok   utun0 mac: None
ok   utun0 ipv4: []
ok   utun0 link: 'UNKNOWN'
ok   utun1 mac: None
ok   utun1 ipv4: []
ok   utun1 link: 'UNKNOWN'
ok   utun2 mac: None
ok   utun2 ipv4: []
ok   utun2 link: 'UNKNOWN'
ok   utun3 mac: None
ok   utun3 ipv4: []
ok   utun3 link: 'UNKNOWN'
ok   utun4 mac: None
ok   utun4 ipv4: [('100.x.x.x (Tailscale, hidden)', '255.255.255.255')]
ok   utun4 link: 'UNKNOWN'
== networksetup
ok   [USB 10/100/1G/2.5G LAN] services found: 1
ok   [USB 10/100/1G/2.5G LAN] enabled: True
ok   [USB 10/100/1G/2.5G LAN] interface: 'en8'
ok   [USB 10/100/1G/2.5G LAN] method: 'STATIC'
ok   [USB 10/100/1G/2.5G LAN] address: '192.168.0.188'
ok   [USB 10/100/1G/2.5G LAN] mask: '255.255.255.0'
ok   [USB 10/100/1G/2.5G LAN] router: '192.168.0.1'
ok   [USB 10/100/1G/2.5G LAN] hardware mac: 'b4:e9:b8:xx:xx:xx'
ok   [Wi-Fi] services found: 1
ok   [Wi-Fi] enabled: True
ok   [Wi-Fi] interface: 'en0'
ok   [Wi-Fi] method: 'DHCP'
ok   [Wi-Fi] address: '172.30.1.56'
ok   [Wi-Fi] mask: '255.255.255.0'
ok   [Wi-Fi] router: '172.30.1.254'
ok   [Wi-Fi] hardware mac: '84:2f:57:xx:xx:xx'
ok   [USB 10/100/1000 LAN] services found: 1
ok   [USB 10/100/1000 LAN] enabled: True
ok   [USB 10/100/1000 LAN] interface: 'en7'
ok   [USB 10/100/1000 LAN] method: 'STATIC'
ok   [USB 10/100/1000 LAN] address: '192.168.0.254'
ok   [USB 10/100/1000 LAN] mask: '255.255.255.0'
ok   [USB 10/100/1000 LAN] router: None
ok   [USB 10/100/1000 LAN] hardware mac: None
ok   [Belkin USB-C LAN] services found: 1
ok   [Belkin USB-C LAN] enabled: True
ok   [Belkin USB-C LAN] interface: 'en12'
ok   [Belkin USB-C LAN] method: 'STATIC'
ok   [Belkin USB-C LAN] address: '192.168.0.100'
ok   [Belkin USB-C LAN] mask: '255.255.255.0'
ok   [Belkin USB-C LAN] router: None
ok   [Belkin USB-C LAN] hardware mac: None
ok   [Belkin USB-C LAN 2] services found: 1
ok   [Belkin USB-C LAN 2] enabled: True
ok   [Belkin USB-C LAN 2] interface: 'en12'
ok   [Belkin USB-C LAN 2] method: 'DHCP'
ok   [Belkin USB-C LAN 2] address: None
ok   [Belkin USB-C LAN 2] mask: None
ok   [Belkin USB-C LAN 2] router: None
ok   [Belkin USB-C LAN 2] hardware mac: None
ok   [Thunderbolt Bridge] services found: 1
ok   [Thunderbolt Bridge] enabled: True
ok   [Thunderbolt Bridge] interface: 'bridge0'
ok   [Thunderbolt Bridge] method: 'DHCP'
ok   [Thunderbolt Bridge] address: None
ok   [Thunderbolt Bridge] mask: None
ok   [Thunderbolt Bridge] router: None
ok   [iPad USB] services found: 1
ok   [iPad USB] enabled: True
ok   [iPad USB] interface: 'en13'
ok   [iPad USB] method: 'DHCP'
ok   [iPad USB] address: None
ok   [iPad USB] mask: None
ok   [iPad USB] router: None
ok   [iPad USB] hardware mac: None
ok   [iPhone USB] services found: 1
ok   [iPhone USB] enabled: True
ok   [iPhone USB] interface: 'en10'
ok   [iPhone USB] method: 'DHCP'
ok   [iPhone USB] address: None
ok   [iPhone USB] mask: None
ok   [iPhone USB] router: None
ok   [iPhone USB] hardware mac: None
ok   [VPN-A] services found: 1
ok   [VPN-A] enabled: True
ok   [VPN-A] kind without a device: 'VPN'
ok   [VPN-A] method: 'OTHER'
ok   [VPN-B] services found: 1
ok   [VPN-B] enabled: True
ok   [VPN-B] kind without a device: 'VPN'
ok   [VPN-B] method: 'OTHER'
ok   [VPN-C] services found: 1
ok   [VPN-C] enabled: True
ok   [VPN-C] kind without a device: 'VPN'
ok   [VPN-C] method: 'OTHER'
not listed by networksetup: ['Ethernet Adapter (en4)', 'Ethernet Adapter (en5)', 'Ethernet Adapter (en6)']
== netstat
ok   default route: ['en0']

ALL AGREE
exit 0
```

## Limits
- The wired adapter en8 had no cable. Its link, live address, gateway and speed while connected were not
  seen. Only Wi-Fi was up. Physical disconnect and reconnect is H01, NOT_RUN.
- Speed was not part of the comparison, because the Wi-Fi rate changes all the time.
- No service on this Mac is disabled, renamed to Korean or identically named. Only the fixture covers these.
- `networksetup` does not list the three internal `Ethernet Adapter (enN)` services. They are in the
  current location, so the inventory shows them.
- `defaultRoute` is the primary IPv4 interface of macOS. A route added by a program without telling macOS
  does not change it.
- macOS reports iPhone and iPad USB as type Ethernet, and so does the inventory. Task 13 must not take
  `ETHERNET` alone as proof of a wired adapter that may be changed.
- An unplugged adapter has no hardware address and therefore no fingerprint until it returns.

## Mutation probe
Fifteen single edits to `inventory.rs` and `macos.rs` (enabled flag, IPv4 off, service order, address and
mask count, MAC offset, contiguous mask, service joining, speed without link, router conflict, unknown link,
shared fingerprint, default route without an interface, physical type) were applied one at a time. Each made
at least one `trace-net` test fail. The original files were restored before the run below.

## `bash scripts/check.sh` — exit 0
```
== npm run typecheck
== npm test
      Tests  3 passed (3)
== npm run build
== cargo fmt --all --check
== cargo clippy --locked --workspace --all-targets -- -D warnings
== cargo test --locked --workspace
test invalid_packet_prints_only_a_typed_error ... ok
test valid_packet_prints_the_frame ... ok
test text_that_is_not_hex_is_a_usage_error ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s
test nics_accepts_no_other_arguments ... ok
test nics_prints_the_inventory_as_json ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
test tests::app_info_serializes_to_the_typescript_contract ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test one_millimetre_in_both_directions_on_each_axis ... ok
test camera_ids_0_and_255 ... ok
test one_degree_in_both_directions_on_each_angle ... ok
test signed_24_bit_maximum ... ok
test frames_and_errors_serialize_with_stable_names ... ok
test signed_24_bit_minimum ... ok
test wrong_checksum_is_rejected ... ok
test wrong_header_is_rejected_even_when_the_sum_is_consistent ... ok
test wrong_length_is_rejected_before_anything_else ... ok
test zero_vector ... ok
test zoom_and_focus_are_unsigned ... ok
test zoom_focus_and_spare_keep_their_order ... ok
test one_hundred_thousand_random_payloads_never_panic ... ok
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
test settings_out_of_range_are_rejected ... ok
test a_clock_that_steps_back_is_held ... ok
test gaps_are_estimated_only_with_an_expected_rate ... ok
test recovered_is_shown_for_three_seconds_and_silence_overrides_it ... ok
test irregular_stream_has_the_known_jitter ... ok
test checksum_errors_never_count_as_valid_arrivals ... ok
test stale_limit_follows_the_expected_rate_or_the_setting ... ok
test the_contract_claims_neither_packet_loss_nor_latency ... ok
test same_camera_id_from_two_sources_stays_separate ... ok
test noise_across_the_half_turn_is_static ... ok
test values_are_unknown_until_there_is_enough_evidence ... ok
test window_values_forget_older_packets ... ok
test steady_stream ... ok
test movement_is_unknown_when_stale_and_until_a_full_window_after_recovery ... ok
test the_number_of_streams_is_bounded_and_the_excess_is_counted ... ok
test silent_stream_turns_quiet_then_stale_then_recovers ... ok
test moving_and_static ... ok
test a_flood_shortens_the_window_but_keeps_the_rate_exact ... ok
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test macos::tests::a_netmask_cut_short_by_the_kernel_is_padded_with_zeros ... ok
test macos::tests::only_contiguous_masks_have_a_prefix ... ok
test macos::tests::link_address_follows_the_interface_name ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test two_services_on_one_interface_are_one_adapter ... ok
test adapters_that_share_a_hardware_address_have_no_fingerprint ... ok
test the_fingerprint_follows_the_hardware_not_the_name_or_address ... ok
test conflicting_routers_are_unknown ... ok
test an_unplugged_adapter_keeps_its_services_but_no_live_values ... ok
test only_certain_types_are_physical ... ok
test link_is_unknown_when_not_reported_and_speed_needs_a_link ... ok
test vpn_services_join_their_tunnel_only_while_connected ... ok
test a_connected_adapter_serializes_with_stable_names ... ok
test this_host_has_a_loopback_interface ... ok
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test a_missing_or_corrupt_file_is_a_typed_error_not_an_empty_list ... ok
test services_of_the_current_location_keep_the_service_order ... ok
test a_vpn_service_has_no_interface_name ... ok
test a_renamed_service_keeps_its_interface_and_hardware_name ... ok
test ipv4_turned_off_is_not_reported_as_dhcp ... ok
test a_korean_name_is_read_unchanged ... ok
test services_with_the_same_name_stay_separate ... ok
test a_disabled_service_is_listed_as_disabled ... ok
test absent_or_malformed_ipv4_settings_are_unknown ... ok
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
CHECK OK
```
