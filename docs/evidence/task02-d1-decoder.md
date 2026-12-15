# Task 2 — Free-D D1 decoder

Label: FIXTURE. Date: 2026-12-16 KST. macOS 26.5.2 (25F84), arm64, rustc 1.97.1.

Scope: decoding of byte vectors written by hand. No packet came from a network or a device.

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
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s
test tests::app_info_serializes_to_the_typescript_contract ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test one_degree_in_both_directions_on_each_angle ... ok
test camera_ids_0_and_255 ... ok
test one_millimetre_in_both_directions_on_each_axis ... ok
test signed_24_bit_maximum ... ok
test signed_24_bit_minimum ... ok
test frames_and_errors_serialize_with_stable_names ... ok
test wrong_checksum_is_rejected ... ok
test wrong_header_is_rejected_even_when_the_sum_is_consistent ... ok
test wrong_length_is_rejected_before_anything_else ... ok
test zero_vector ... ok
test zoom_and_focus_are_unsigned ... ok
test zoom_focus_and_spare_keep_their_order ... ok
test one_hundred_thousand_random_payloads_never_panic ... ok
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
CHECK OK
```

## Independent arithmetic check
A separate Python script read the literal vectors from `crates/trace-core/tests/freed_d1.rs`
and checked that each has 29 bytes and that all 29 bytes sum to 0x40 modulo 256.
Columns: name, length, checksum in the vector, checksum computed by Python, result.
```
ZERO 29 6E 6E OK
pan_up 29 70 70 OK
pan_down 29 EF EF OK
x_up 29 F0 F0 OK
x_down 29 B2 B2 OK
packet 29 6E 6E OK
packet 29 80 80 OK
packet 29 74 74 OK
packet 29 DA DA OK
```

## `target/debug/trace-cli decode`
The third command ends in the XOR of the bytes, which must be rejected.
```
$ trace-cli decode D10100000000000000000000000000000000000000000000000000006E
{"cameraId":1,"panDeg":0.0,"tiltDeg":0.0,"rollDeg":0.0,"xMm":0.0,"yMm":0.0,"zMm":0.0,"zoomRaw":0,"focusRaw":0,"spare":[0,0],"checksum":110}
exit 0
$ trace-cli decode D101008000FF8000FF0000000000000000000000000000000000000070
{"cameraId":1,"panDeg":1.0,"tiltDeg":-1.0,"rollDeg":-2.0,"xMm":0.0,"yMm":0.0,"zMm":0.0,"zoomRaw":0,"focusRaw":0,"spare":[0,0],"checksum":112}
exit 0
$ trace-cli decode D1010000000000000000000000000000000000000000000000000000D0
{"code":"CHECKSUM_MISMATCH","expected":110,"actual":208}
exit 1
$ trace-cli decode D00100000000000000000000000000000000000000000000000000006F
{"code":"INVALID_HEADER","actual":208}
exit 1
$ trace-cli decode D101
{"code":"INVALID_LENGTH","actual":2}
exit 1
$ trace-cli decode xyz
the payload must be pairs of hex digits
usage: trace-cli --version
       trace-cli decode <hex>    decode one Free-D D1 UDP payload; spaces are allowed
exit 2
```
