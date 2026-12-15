# Task 3 — stream identity and metrics

Label: FIXTURE (constructed packets, fake clock). Date: 2026-12-16 KST. macOS 26.5.2 (25F84), arm64, rustc 1.97.1.

Scope: the calculations in `trace_core::metrics`. No socket, capture, real clock or device was used.
The app and the CLI do not use this module yet.

## Definitions
| Value | Meaning |
|---|---|
| Stream key | capture point + source endpoint + destination endpoint + camera ID. An unreported destination address stays `null` |
| `pps` | valid packets in the window / window length; unknown until a full window was observed |
| `interarrivalJitterMs` | population standard deviation of intervals between valid packets in the window; needs two intervals |
| `lastSeenAgeMs` | time since the last valid packet |
| `activity` | `STALE` after max(0.5 s, 5 expected intervals), or 2 s without an expected rate (configurable); `QUIET` after half of that; `RECOVERED` for 3 s after a stale stream returns |
| `movement` | `MOVING` if any angle spreads over 0.01 degrees or any axis over 0.1 mm in the window; `STATIC` needs a full unbroken window; otherwise `UNKNOWN` |
| `gapEstimate` | only with an expected rate; intervals of 1.5 expected intervals or more, and the unfilled arrival slots in them |

The half-of-stale `QUIET` limit, the 3 s `RECOVERED` hold, the movement thresholds and the 1.5 factor
are choices made in this task. The specification does not define them, and no real camera has tested them.

## `bash scripts/check.sh` — exit 0
```
== npm run typecheck
== npm test
      Tests  3 passed (3)
== npm run build
== cargo fmt --all --check
== cargo clippy --locked --workspace --all-targets -- -D warnings
== cargo test --locked --workspace
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test invalid_packet_prints_only_a_typed_error ... ok
test valid_packet_prints_the_frame ... ok
test text_that_is_not_hex_is_a_usage_error ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.39s
test tests::app_info_serializes_to_the_typescript_contract ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test camera_ids_0_and_255 ... ok
test one_degree_in_both_directions_on_each_angle ... ok
test frames_and_errors_serialize_with_stable_names ... ok
test one_millimetre_in_both_directions_on_each_axis ... ok
test signed_24_bit_maximum ... ok
test signed_24_bit_minimum ... ok
test wrong_checksum_is_rejected ... ok
test wrong_header_is_rejected_even_when_the_sum_is_consistent ... ok
test wrong_length_is_rejected_before_anything_else ... ok
test zero_vector ... ok
test zoom_and_focus_are_unsigned ... ok
test zoom_focus_and_spare_keep_their_order ... ok
test one_hundred_thousand_random_payloads_never_panic ... ok
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test checksum_errors_never_count_as_valid_arrivals ... ok
test gaps_are_estimated_only_with_an_expected_rate ... ok
test settings_out_of_range_are_rejected ... ok
test same_camera_id_from_two_sources_stays_separate ... ok
test noise_across_the_half_turn_is_static ... ok
test stale_limit_follows_the_expected_rate_or_the_setting ... ok
test irregular_stream_has_the_known_jitter ... ok
test a_clock_that_steps_back_is_held ... ok
test steady_stream ... ok
test movement_is_unknown_when_stale_and_until_a_full_window_after_recovery ... ok
test recovered_is_shown_for_three_seconds_and_silence_overrides_it ... ok
test silent_stream_turns_quiet_then_stale_then_recovers ... ok
test the_contract_claims_neither_packet_loss_nor_latency ... ok
test values_are_unknown_until_there_is_enough_evidence ... ok
test moving_and_static ... ok
test window_values_forget_older_packets ... ok
test the_number_of_streams_is_bounded_and_the_excess_is_counted ... ok
test a_flood_shortens_the_window_but_keeps_the_rate_exact ... ok
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
CHECK OK
```

## Known jitter values, worked by hand
- Intervals 10, 30, 10, 30 ms: mean 20, every deviation 10, so the result is 10 ms.
- Intervals 20, 40, 40, 40, 50, 50, 70, 90 ms: mean 50, squared deviations sum to 3200, 3200 / 8 = 400, so the result is 20 ms.

## Mutation probe
Fourteen single edits to `metrics.rs` (window bounds, stale limit, gap factor, variance divisor, unknown
rules, truncation, half-turn handling, clock hold, eviction, recovered hold) were applied one at a time.
Each made at least one test in `tests/metrics.rs` fail. The original file was restored before the run above.

## No claim of packet loss or latency
A test compares the full serialized snapshot and rejects the words loss, lost, latency, delay and missing.
This search over the module and the current UI labels printed nothing (exit 1):
```
$ grep -niE 'loss|lost|latency|delay|손실|지연' crates/trace-core/src/metrics.rs src/locales/*.json src/*.tsx src/lib/*.ts
```
