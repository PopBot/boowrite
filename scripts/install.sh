#!/bin/bash
# Install or update BooWrite:
#
#   curl -fsSL https://raw.githubusercontent.com/PopBot/boowrite/main/scripts/install.sh | bash
#
# It downloads the newest release, checks that it arrived whole and was signed by BooWrite's own
# certificate, and copies it to Applications. It never asks for your password.
set -euo pipefail

# The fingerprint of BooWrite's certificate. An app signed by anybody else is refused.
signer="f4fda48e646fb340389cca2348cfb05a72d27483"

fail() {
  echo "$1" >&2
  exit 1
}

# All in one function, so nothing runs if this script itself arrives incomplete.
main() {
  export PATH="/usr/bin:/bin:/usr/sbin:/sbin"
  local from="${BOOWRITE_FROM:-https://github.com/PopBot/boowrite/releases/latest/download}"
  local to="${BOOWRITE_TO:-/Applications}"

  [[ "$(uname -s)" == Darwin ]] || fail "BooWrite only works on a Mac for now."
  # Also true in a terminal that pretends to be on an Intel Mac.
  [[ "$(sysctl -n hw.optional.arm64 2>/dev/null)" == 1 ]] || fail "BooWrite needs a Mac with Apple Silicon (M1 or newer)."
  [[ "$(sw_vers -productVersion | cut -d . -f 1)" -ge 13 ]] || fail "BooWrite needs macOS 13 or newer."
  [[ -n "$signer" ]] || fail "This copy of the script has no certificate to check against, so it stops here."
  [[ -w "$to" ]] || fail "You may not add apps to $to. Ask the person who manages this Mac."

  work=$(mktemp -d)
  trap 'hdiutil detach -quiet "$work/disk" 2>/dev/null || true; rm -rf "$work"' EXIT

  echo "Downloading BooWrite..."
  curl -fL --progress-bar -o "$work/BooWrite.dmg" "$from/BooWrite.dmg" || fail "The download failed. Please try again."
  curl -fsSL -o "$work/SHA256SUMS" "$from/SHA256SUMS" || fail "The download failed. Please try again."
  (cd "$work" && shasum -a 256 --status -c SHA256SUMS) || fail "The download is damaged. Please try again."

  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/disk" "$work/BooWrite.dmg" || fail "The download could not be opened."
  ditto "$work/disk/BooWrite.app" "$work/BooWrite.app"
  codesign --verify --strict -R="identifier \"io.github.popbot.boowrite\" and certificate leaf = H\"$signer\"" \
    "$work/BooWrite.app" 2>/dev/null || fail "This app was not signed by BooWrite, so it was not installed."

  if [[ "$to" == /Applications ]] && pgrep -xq boowrite; then
    fail "Quit BooWrite first (ghost in the menu bar, then Quit). Then run this again."
  fi
  # Copy first, then swap, so a problem halfway leaves the old version in place.
  rm -rf "$to/.BooWrite.new"
  ditto "$work/BooWrite.app" "$to/.BooWrite.new"
  rm -rf "$to/BooWrite.app"
  mv "$to/.BooWrite.new" "$to/BooWrite.app"

  echo "Installed. Open BooWrite from Applications."
}

main
