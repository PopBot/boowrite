#!/bin/bash
# For release builds on GitHub: put the certificate in a new keychain of its own.
# Reads CERTIFICATE (base64) and PASSWORD from the environment.
set -euo pipefail
export PATH="/usr/bin:/bin:/usr/sbin:/sbin"
umask 077

keychain="$1"
[[ -n "${CERTIFICATE:-}" && -n "${PASSWORD:-}" ]] || { echo "The signing secrets are missing." >&2; exit 1; }

file=$(mktemp)
trap 'rm -f "$file"' EXIT
base64 --decode <<< "$CERTIFICATE" > "$file"

# This keychain only lives as long as the build, so nobody needs to know its password.
lock=$(openssl rand -hex 24)
security create-keychain -p "$lock" "$keychain"
security set-keychain-settings "$keychain"
security unlock-keychain -p "$lock" "$keychain"
security import "$file" -f pkcs12 -k "$keychain" -P "$PASSWORD" -T /usr/bin/codesign
# codesign only looks in keychains on this list. Deleting the keychain takes it off again.
others=()
while IFS= read -r other; do others+=("$other"); done < <(security list-keychains -d user | sed 's/^ *"//; s/"$//')
security list-keychains -d user -s "$keychain" ${others[@]+"${others[@]}"}
# Lets codesign use the key without a question on screen.
security set-key-partition-list -S apple-tool:,apple: -s -k "$lock" "$keychain" > /dev/null
