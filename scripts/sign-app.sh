#!/bin/bash
# Sign the built app with BooWrite's own certificate.
#
# Set BOOWRITE_KEYCHAIN to use the certificate in that keychain, and nothing else.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="/usr/bin:/bin:/usr/sbin:/sbin"

app="target/release/bundle/macos/BooWrite.app"
options=(--force --options runtime --entitlements src-tauri/Entitlements.plist)
if [[ -n "${BOOWRITE_KEYCHAIN:-}" ]]; then
  found=$(security find-identity -p codesigning "$BOOWRITE_KEYCHAIN")
  options+=(--keychain "$BOOWRITE_KEYCHAIN")
else
  found=$(security find-identity -p codesigning)
fi

# Only the certificate with exactly this name, never another one on this Mac. It is home-made, so
# macOS lists it as "not trusted". It signs fine anyway.
identity=$(awk '$3 == "\"BooWrite\"" {print $2; exit}' <<< "$found")
if [[ -z "$identity" && -n "${BOOWRITE_KEYCHAIN:-}" ]]; then
  echo "There is no BooWrite certificate in $BOOWRITE_KEYCHAIN." >&2
  exit 1
elif [[ -z "$identity" ]]; then
  echo "No BooWrite certificate found. macOS will ask for permissions again after each build." >&2
  identity="-"
fi

# The same signature on every build keeps macOS from forgetting the app's permissions.
codesign "${options[@]}" --sign "$identity" "$app"
codesign --verify --strict "$app"
