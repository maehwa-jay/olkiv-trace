# Task 32–34 — v0.4 automatic update (TRACE-V04), acceptance

Host: this Mac, arm64, macOS 26 (Darwin 25.5.0). Scope `OLKIV_TRACE_v0.4_Addendum.md` U1–U6. Date 2026-12-26.

## What was built
- `src-tauri/src/update.rs`: `update_settings`, `save_update_settings`, `check_update`, `install_update`, `restart_app` on `tauri-plugin-updater` 2.14.1 (rustls, `requireSignedVersion`). Settings in `update-settings.json` in the app data folder, written atomically. Installation and restart are refused while a capture, relay, test signal or settings change runs (`Sessions::activity`), and checked again after the download.
- UI: `src/lib/update.ts` (first check 5 s after start, then every 24 h while on), `src/components/Updates.tsx` (first-start note, notice with Install/Later, progress, Restart now, panel behind the version number). Demo refuses every update command except reading the settings.
- `scripts/package.sh` with `UPDATER_KEY`: `.app.tar.gz` of the notarized app without `._` files, signature, `installer/latest.json`. `docs/RELEASE_UPDATES.md`: order of upload, key backup, how to stop a bad version.
- The page cannot call the updater plugin: no plugin permission is granted (`tests::permissions`), and `plugin:updater|*` calls are refused.

## Checks
| Check | Result | Evidence |
|---|---|---|
| `scripts/check.sh` | PASS: Rust 455, UI unit 148, Playwright 308 (update screen 9 tests × 2 sizes) | task34/check.txt |
| `scripts/update-check.py` (REAL app bundles 0.0.1 → 0.0.2, test keys, server on 127.0.0.1) | PASS: first-start note; failed automatic check quiet, check by hand says OFFLINE; foreign key refused; version other than the signed one refused; refused while capturing; installed after Stop; restart runs 0.0.2 | task34/update-check.txt |
| Request of the check | only `accept: application/json`, `user-agent: tauri-plugin-updater/2.14.1`, `host` | task34/update-check.txt |
| `scripts/release-check.py launch`, release app 0.4.0 (ad hoc) | PASS: no socket before the first check is due, then only trace.olkivlabs.io:443; with automatic checks off no socket in 10 s; test overrides not in the binary | task34/launch.txt |
| Real key | signs a dummy file with its keychain password, password not printed; the key was not read | — |

The release launch reached the real site, where `updates/latest.json` does not exist yet: the app logged `update check failed: Server` and showed nothing, as specified.

## Release 2026-12-26 (on the user's go)
- `installer/OLKIV-TRACE-0.4.0-arm64.dmg` SHA-256 `a314bfeabdd907c3025a911e540883662b22a6e200826b4f5344dfbabe8d824d`, `installer/OLKIV-TRACE-0.4.0-arm64.app.tar.gz` SHA-256 `ff5a6c14dc17faca4a3a66f1f73ce0beebc60472cfff1c5f6e82b3ae559c25ef` (no `._` entries). App and DMG notarized (Accepted) and stapled, `spctl`: Notarized Developer ID.
- The update signature was checked against the public key of `tauri.conf.json` with an independent Ed25519 check (BLAKE2b prehash, trusted comment `version:0.4.0`): valid.
- Installed in /Applications over 0.3.0. `release-check.py launch` on it ran five times: three passed (only their summary lines were kept: "it saved no settings on its own [] None", "RELEASE CHECK OK"). Two failed, at "it saved no settings on its own" and at "it still runs" (task34/launch-installed.txt). The user confirmed that they closed and clicked the app windows that the check opened while they were using the Mac, so both failures came from the user, not from the app. No crash report was written. A sixth run was stopped on the user's request. Lesson: this check opens visible windows; say so before running it.

- GitHub pre-release v0.4.0 with the DMG, `.app.tar.gz` and `.sig`; the downloaded `.app.tar.gz` has the same SHA-256. Then `updates/latest.json` went live on trace.olkivlabs.io (200, `application/json`, `max-age=300`), identical to `installer/latest.json`. Privacy and support pages in three languages updated.

## Not done (at the time of the checks)
No signing with Developer ID, notarization, upload of `latest.json`, site deploy, push or release: they wait for the user. The update from 0.3.0 cannot be automatic (0.3.0 has no updater); users install 0.4.0 once from the DMG.
