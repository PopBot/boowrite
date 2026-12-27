#!/bin/bash
# Put the built app in target/release/dist, as a disk image with its checksum.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="/usr/bin:/bin:/usr/sbin:/sbin"

app="target/release/bundle/macos/BooWrite.app"
codesign --verify --strict "$app"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
ditto "$app" "$work/BooWrite.app"
ln -s /Applications "$work/Applications"

out="target/release/dist"
mkdir -p "$out"
hdiutil create -quiet -ov -volname BooWrite -fs HFS+ -format UDZO -srcfolder "$work" "$out/BooWrite.dmg"
(cd "$out" && shasum -a 256 BooWrite.dmg > SHA256SUMS)
echo "Made $out/BooWrite.dmg"
