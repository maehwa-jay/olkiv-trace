#!/usr/bin/env bash
# Full local gate: formatting, lints, every test and the UI build.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n== %s\n' "$*"; "$@"; }

[ -d node_modules ] || step npm ci

step npm run typecheck
step npm test
# The Tauri crate embeds dist/, so the UI is built before any Rust step.
step npm run build
step npx --no-install playwright test

step cargo fmt --all --check
step cargo clippy --locked --workspace --all-targets -- -D warnings
step cargo test --locked --workspace

printf '\nCHECK OK\n'
