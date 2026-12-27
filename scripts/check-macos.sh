#!/bin/bash
# Check that the app and every library in it still work on the oldest macOS we promise.
#
#   ./scripts/check-macos.sh [release folder]
set -euo pipefail
cd "$(dirname "$0")/.."

oldest=13
folder="${1:-target/release}"
checked=0
bad=0
while IFS= read -r file; do
  checked=$((checked + 1))
  newest=$(/usr/bin/otool -l "$file" 2>/dev/null | awk '$1 == "minos" {print $2}' | sort -V | tail -1)
  if [[ -n "$newest" && "$newest" != "$oldest.0" && "${newest%%.*}" -ge "$oldest" ]]; then
    echo "Needs macOS $newest: $file" >&2
    bad=1
  fi
done < <(find "$folder/build" -name '*.a'; find "$folder" -maxdepth 1 -type f -name boowrite)

if [[ "$checked" -lt 5 ]]; then
  echo "Found almost nothing to check in $folder. Build the app first." >&2
  exit 1
fi
if [[ "$bad" == 1 ]]; then
  echo "Run cargo clean, then build again." >&2
  exit 1
fi
echo "All $checked parts work on macOS $oldest."
