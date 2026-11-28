#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Build the drag-to-Applications DMG from the assembled app. Usage: dmg.sh <version>
#
# The Finder window layout (icon positions, background) is intentionally not scripted: it needs
# automation permission on the build host. The mounted volume still drag-installs to /Applications.
set -euo pipefail

version="${1:?usage: dmg.sh <version>}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
app="$root/target/packaging/RiverCrossing.app"
stage="$root/target/packaging/dmg"
dmg="$root/target/packaging/RiverCrossing-$version-macos-arm64.dmg"

if [ ! -d "$app" ]; then
  printf 'no app bundle at %s; run packaging/macos/build-app.sh %s first\n' "$app" "$version" >&2
  exit 1
fi

rm -rf "$stage" "$dmg"
mkdir -p "$stage"
cp -R "$app" "$stage/RiverCrossing.app"
ln -s /Applications "$stage/Applications"

hdiutil create -volname "RiverCrossing" -srcfolder "$stage" -ov -format UDZO "$dmg" >/dev/null
printf 'built %s\n' "$dmg"
