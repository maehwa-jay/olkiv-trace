# Task 29 — saved diagnoses in the app (addendum V7)

Date: 2026-12-26. Rust tests with real files in a temporary folder (FIXTURE), UI with a fake native side (MOCK), Chromium at 1440x900 and 1280x800.

| What | How it is checked | Result |
|---|---|---|
| The list marks a saved diagnosis | `list_recordings` gives `diagnosis: true` when the file starts with `{"format":"olkiv-trace-diagnosis"` (at most 256 bytes read). Exports, other JSON and CSV stay `false` | pass |
| Read as saved, not judged again | `read_diagnosis` returns the saved `diagnosis` unchanged; a file whose stages were edited is returned with the edit, so nothing is recomputed | pass |
| Version 1 (v0.1 and v0.2 files) | The files saved by the current code are version 1 and open | pass |
| Refusals with a reason | foreign JSON and CSV `NOT_A_DIAGNOSIS`; version 99 and 0 `UNSUPPORTED_DIAGNOSIS`; cut off, empty evidence, stages out of order, unknown evidence code `DIAGNOSIS_DAMAGED`; 5 MiB file `FILE_TOO_LARGE` (limit 4 MiB); `../good.json` `INVALID_NAME`; missing `RECORDING_NOT_FOUND` | pass |
| Nothing changes | The files are byte-identical after listing and reading | pass |
| New command | `read_diagnosis` added to the allow list, the capability and the permission test. It reads only a name inside the recordings folder | pass |
| UI | Sessions list shows `진단`/`Diagnosis`; the inspector offers `진단 열기` only for a diagnosis; the diagnostics screen shows the saved stages with a banner (file, time, TRACE version), a read-only panel of what was stated, no save button, and `현재 상태로 돌아가기` returns to the live result. A damaged or newer file stays closed with its reason | `e2e/saved-diagnosis.spec.ts`, 6 tests |

`bash scripts/check.sh` exit 0: 447 Rust tests, 137 UI unit tests, 282 Playwright tests.

Screenshots: `docs/evidence/task29/`.
