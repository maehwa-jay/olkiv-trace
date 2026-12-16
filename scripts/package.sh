#!/bin/bash
# Puts the built release app into a DMG with a link to /Applications. Does not build or install it.
#   DEVELOPER_ID_APP  "Developer ID Application: ..." or its SHA-1. Without it the ad hoc signature stays.
#   NOTARY_PROFILE    name given to `xcrun notarytool store-credentials`. Needs DEVELOPER_ID_APP.
#                     Uploads the app and the DMG to Apple and staples both, so that they open offline.
set -euo pipefail
cd "$(dirname "$0")/.."
src="target/release/bundle/macos/OLKIV TRACE.app"
identity="${DEVELOPER_ID_APP:-}"
profile="${NOTARY_PROFILE:-}"
[ -d "$src" ] || { echo "No release app. Build it first: npm ci && npx --no-install tauri build --bundles app -- --locked" >&2; exit 1; }
[ -z "$profile" ] || [ -n "$identity" ] || { echo "NOTARY_PROFILE needs DEVELOPER_ID_APP" >&2; exit 1; }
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

mkdir -p installer
out="installer/OLKIV-TRACE-$version-arm64.dmg"
mv -f "$dmg" "$out"
echo "$out"
