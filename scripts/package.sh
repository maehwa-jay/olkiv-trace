#!/bin/bash
# Puts the built release app into a DMG with a link to /Applications. Does not build or install it.
#   DEVELOPER_ID_APP  "Developer ID Application: ..." or its SHA-1. Without it the ad hoc signature stays.
#   NOTARY_PROFILE    name given to `xcrun notarytool store-credentials`. Needs DEVELOPER_ID_APP.
#                     Uploads the app and the DMG to Apple and staples both, so that they open offline.
#   UPDATER_KEY       path of the private key of the updates, ~/.tauri/olkiv-trace-updater.key.
#                     Needs NOTARY_PROFILE. Its password is read from the keychain item
#                     "olkiv-trace-updater" and never printed. Adds the package of the update,
#                     its signature and installer/latest.json for trace.olkivlabs.io/updates/.
#   UPDATE_NOTES      optional file with the lines shown in the app's update notice.
set -euo pipefail
cd "$(dirname "$0")/.."
src="target/release/bundle/macos/OLKIV TRACE.app"
identity="${DEVELOPER_ID_APP:-}"
profile="${NOTARY_PROFILE:-}"
[ -d "$src" ] || { echo "No release app. Build it first: npm ci && npx --no-install tauri build --bundles app -- --locked" >&2; exit 1; }
[ -z "$profile" ] || [ -n "$identity" ] || { echo "NOTARY_PROFILE needs DEVELOPER_ID_APP" >&2; exit 1; }
updater_key="${UPDATER_KEY:-}"
[ -z "$updater_key" ] || [ -n "$profile" ] || { echo "UPDATER_KEY needs NOTARY_PROFILE" >&2; exit 1; }
[ -z "$updater_key" ] || [ -f "$updater_key" ] || { echo "No updater key at $updater_key" >&2; exit 1; }
version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$src/Contents/Info.plist")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/stage"
app="$work/stage/OLKIV TRACE.app"
ditto "$src" "$app"

notarize() { # notarytool can exit 0 for a refused file, so the status is read
  local result
  result=$(xcrun notarytool submit "$1" --keychain-profile "$profile" --wait --output-format json)
  echo "$result" >&2
  [ "$(plutil -extract status raw -o - - <<<"$result")" = Accepted ]
}

if [ -n "$identity" ]; then
  codesign --force --options runtime --timestamp --sign "$identity" "$app"
fi
codesign --verify --deep --strict "$app"
if [ -n "$profile" ]; then
  ditto -c -k --keepParent "$app" "$work/app.zip"
  notarize "$work/app.zip"
  xcrun stapler staple "$app" >&2
fi

mkdir -p installer
if [ -n "$updater_key" ]; then
  # The notarized and stapled app. Without the ._ files of macOS, which the updater cannot unpack.
  package="OLKIV-TRACE-$version-arm64.app.tar.gz"
  COPYFILE_DISABLE=1 tar --no-mac-metadata --no-xattrs -czf "$work/$package" -C "$work/stage" "OLKIV TRACE.app"
  if tar -tzf "$work/$package" | grep -q '/\._\|^\._'; then echo "The package has ._ files" >&2; exit 1; fi
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(security find-generic-password -s olkiv-trace-updater -w)" \
    npx --no-install tauri signer sign -f "$updater_key" --app-version "$version" "$work/$package" >/dev/null
  mv -f "$work/$package" "$work/$package.sig" installer/
  VERSION="$version" PACKAGE="$package" NOTES="${UPDATE_NOTES:-}" python3 - <<'PY' >installer/latest.json
import datetime, json, os, pathlib
version, package = os.environ["VERSION"], os.environ["PACKAGE"]
notes = pathlib.Path(os.environ["NOTES"]).read_text().strip() if os.environ["NOTES"] else ""
print(json.dumps({
    "version": version,
    "notes": notes,
    "pub_date": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"darwin-aarch64": {
        "signature": pathlib.Path(f"installer/{package}.sig").read_text().strip(),
        "url": f"https://github.com/maehwa-jay/olkiv-trace/releases/download/v{version}/{package}",
    }},
}, indent=2, ensure_ascii=False))
PY
  echo "installer/$package"
  echo "installer/latest.json"
fi

ln -s /Applications "$work/stage/Applications"
dmg="$work/out.dmg"
hdiutil create -quiet -volname "OLKIV TRACE" -srcfolder "$work/stage" -format UDZO "$dmg"
hdiutil verify -quiet "$dmg"
if [ -n "$identity" ]; then codesign --timestamp --sign "$identity" "$dmg"; fi
if [ -n "$profile" ]; then
  notarize "$dmg"
  xcrun stapler staple "$dmg" >&2
  spctl --assess --type execute --verbose=2 "$app"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
fi

out="installer/OLKIV-TRACE-$version-arm64.dmg"
mv -f "$dmg" "$out"
echo "$out"
