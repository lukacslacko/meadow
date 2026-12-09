#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
app=${1:-"$PWD/target/Meadow Simulator.app"}
macos="$app/Contents/MacOS"
resources="$app/Contents/Resources"
mkdir -p "$macos" "$resources/Assets" target/swift-cache
cargo build --locked --release --lib
xcrun swiftc -O -swift-version 5 -target "$(uname -m)-apple-macos14.0" \
  -module-cache-path "$PWD/target/swift-cache" -import-objc-header desktop/Bridge.h \
  desktop/App.swift target/release/libmeadow_sim.a -framework AppKit -framework WebKit \
  -o "$macos/Meadow Simulator"
xcrun swiftc -O -module-cache-path "$PWD/target/swift-cache" desktop/MakeIcon.swift -o target/make-meadow-icon
target/make-meadow-icon "$resources/Meadow.icns"
cp desktop/Info.plist "$app/Contents/Info.plist"
cp LICENSE "$resources/LICENSE"
ditto dist "$resources/Assets"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf '%s\n' "$app"
