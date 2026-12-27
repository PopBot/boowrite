#!/bin/bash
# Build and sign BooWrite.app. Add --install to copy it to /Applications.
set -euo pipefail
cd "$(dirname "$0")/.."

case "${1:-}" in
  "" | --install) ;;
  *) echo "Usage: $0 [--install]" >&2; exit 2 ;;
esac

# Use Apple's own tools, even if Homebrew or Python installed others with the same name.
export PATH="/usr/bin:$PATH"

npx --yes @tauri-apps/cli@2.13.1 build --bundles app --no-sign
app="target/release/bundle/macos/BooWrite.app"
./scripts/check-macos.sh
./scripts/sign-app.sh

if [[ "${1:-}" == "--install" ]]; then
  if pgrep -xq boowrite; then
    echo "Quit BooWrite first, then run this again." >&2
    exit 1
  fi
  rm -rf "/Applications/BooWrite.app"
  ditto "$app" "/Applications/BooWrite.app"
  app="/Applications/BooWrite.app"
fi
echo "Built $app"
