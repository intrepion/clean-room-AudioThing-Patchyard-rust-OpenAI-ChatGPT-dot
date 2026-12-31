#!/usr/bin/env bash
# Existing Xcode SDK required. Private simulator bundle only; no distribution signing.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Darwin ]] || { echo "An existing macOS Xcode SDK is required" >&2; exit 1; }
sdk="$(xcrun --sdk iphonesimulator --show-sdk-path)"
scripts/build-ios-archives.sh
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
app="$target/ios-simulator/Signalweft.app"
mkdir -p "$app"
cp mobile/ios/Info.plist "$app/Info.plist"
version="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="signalweft-mobile"))')"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $version" "$app/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $(echo "$version" | cut -d. -f2)" "$app/Info.plist"
xcrun --sdk iphonesimulator swiftc -O -parse-as-library -target arm64-apple-ios17.0-simulator \
  -sdk "$sdk" -I mobile/ios/CSignalweft mobile/ios/Sources/*.swift \
  "$target/aarch64-apple-ios-sim/release/libsignalweft_mobile.a" \
  -framework SwiftUI -framework MetalKit -framework AVFoundation -framework AudioToolbox \
  -o "$app/Signalweft"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
file "$app/Signalweft"
