#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Assemble RiverCrossing.app from the release binary. Usage: build-app.sh <version>
set -euo pipefail

version="${1:?usage: build-app.sh <version>}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
binary="$root/target/release/RiverCrossing"

if [ ! -f "$binary" ]; then
  printf 'no release binary at %s; run: cargo build --release --locked -p rivercrossing\n' "$binary" >&2
  exit 1
fi

app="$root/target/packaging/RiverCrossing.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/RiverCrossing"
cp "$root/packaging/branding/RiverCrossing.icns" "$app/Contents/Resources/RiverCrossing.icns"
sed "s/__VERSION__/$version/g" "$root/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
chmod +x "$app/Contents/MacOS/RiverCrossing"
printf 'built %s\n' "$app"
