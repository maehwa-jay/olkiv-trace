# FIELD_MVP — single progress ledger
ACTIVE_SCOPE: FIELD_MVP
MILESTONE: F0
STATUS: IN_PROGRESS
ITERATION: 1

The native app opens an empty window with the approved design tokens. No network, capture or Free-D function exists yet. All active candidate and hardware checks NOT_RUN.

| Iteration | Milestone | Work | Test command/result | Evidence | Blocker | Next action |
|---|---|---|---|---|---|---|
| 0 | F0 | Unified handoff | NOT_RUN | design/, docs/reference/ | not assessed | inspect host/toolchain, create native app |
| 1 | F0 | Task 1: Cargo workspace, Tauri 2 app, React/TypeScript/Vite UI, lockfiles, `scripts/check.sh` | `bash scripts/check.sh` exit 0 (1 Rust test, 3 UI tests). `cargo build --locked -p olkiv-trace` gives an arm64 Mach-O. Debug app launched and logged `ui ready`. `python/tests` NOT_RUN (`psutil` missing) | docs/evidence/task01-host-toolchain.md, docs/evidence/task01-window.png (REAL) | none | Task 2: Free-D D1 decoder |

C01–C12: NOT_RUN. H01–H05: NOT_RUN. Update each separately and record actual build path and launch commands here.

Current debug build: `cargo build --locked -p olkiv-trace` after `npm ci && npm run build`. Binary: `target/debug/olkiv-trace`. Launch: `./target/debug/olkiv-trace`. No release `.app` yet.
