# Task 1 — host, toolchain, build and launch

Label: REAL. Date: 2026-12-16 00:04 KST. Commands run on the development Mac.

## Host and toolchain
```
uname -m: arm64
ProductName:		macOS
ProductVersion:		26.5.2
BuildVersion:		25F84
Apple M4 Pro
Xcode 26.2
Build version 17C52
Apple clang version 17.0.0 (clang-1700.6.3.2)
SDK: /Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX26.2.sdk
rustc 1.97.1 (8bab26f4f 2026-07-14) (Homebrew)
cargo 1.97.1 (c980f4866 2026-06-30) (Homebrew)
clippy 0.1.97
rustfmt 1.9.0
node v26.5.0
npm 11.17.0
tauri-cli 2.13.1
tauri crate version = "2.13.1"
crw-------  1 root  wheel  0x17000000 12월 15 21:09 /dev/bpf0
```

## `bash scripts/check.sh` — exit 0
```
== npm run typecheck
== npm test
 Test Files  2 passed (2)
      Tests  3 passed (3)
== npm run build
== cargo fmt --all --check
== cargo clippy --locked --workspace --all-targets -- -D warnings
== cargo test --locked --workspace
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test tests::app_info_serializes_to_the_typescript_contract ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
CHECK OK
```

## `cargo build --locked -p olkiv-trace` and `file`
```
target/debug/olkiv-trace: Mach-O 64-bit executable arm64
```

## Launch of `target/debug/olkiv-trace`

The UI invoked `app_info` after mounting, so the log line proves the window, script and IPC work:
```
[trace] ui ready
```
Window captured by its own window ID at 1440x900: `task01-window.png`. The process was stopped by PID.

## Limits

- Debug binary only. Release `.app`, offline check and the approved layout are later tasks.
- `xcrun --show-sdk-version` without `--sdk macosx` reports an SDK lookup error on this Mac. Linking is not affected.
- `python/tests` (historical reference) was attempted and did not run: `ModuleNotFoundError: psutil`. Not installed, because only npm and cargo dependencies are approved.
