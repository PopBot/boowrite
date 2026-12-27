#!/bin/bash
# Download the AI models into models/. Safe to run again: finished files are skipped, and a
# download that stopped halfway continues.
#
#   ./scripts/get-models.sh          everything (about 6.2 GB)
#   ./scripts/get-models.sh --light  only what None and Light need (about 3.4 GB)
set -euo pipefail
cd "$(dirname "$0")/.."

case "${1:-}" in
  "") general=yes ;;
  --light) general=no ;;
  *) echo "Usage: $0 [--light]" >&2; exit 2 ;;
esac

checksum() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1
}

# get <address> <file> <sha256>: the file only gets its real name once its contents are right.
get() {
  if [[ -e "$2" ]]; then
    echo "Already here: $2"
    return
  fi
  echo "Downloading $2"
  mkdir -p "$(dirname "$2")"
  # Not needed if an earlier run fetched it all but stopped before the check.
  if [[ ! -e "$2.part" || "$(checksum "$2.part")" != "$3" ]]; then
    curl --fail --location --retry 3 --continue-at - --progress-bar --output "$2.part" "$1"
  fi
  if [[ "$(checksum "$2.part")" != "$3" ]]; then
    rm "$2.part"
    echo "The download of $2 is damaged, so it was removed. Please run this again." >&2
    exit 1
  fi
  mv "$2.part" "$2"
}

# Speech to text: NVIDIA Parakeet Unified EN 0.6B, converted by the sherpa-onnx project.
speech="https://huggingface.co/csukuangfj2/sherpa-onnx-nemo-parakeet-unified-en-0.6b-int8-non-streaming/resolve/8c3a10fb13408c7a7054f6898958bf1c64a8d6c7"
folder="models/speech/parakeet-unified-en-0.6b-int8"
get "$speech/tokens.txt" "$folder/tokens.txt" dc0b4584ab2e4ddbf888425c076c61b736e7356a015250db7d307e6f1a8188ff
get "$speech/joiner.int8.onnx" "$folder/joiner.int8.onnx" 869f43f7d24595c55581ad3bf249a935fb8a71389fbdaa7504b9f46f93140f8a
get "$speech/decoder.int8.onnx" "$folder/decoder.int8.onnx" a5e223392c90e75f8144cdb5eb95af7625db389e39edef2bd1a9c872b3298fe6
get "$speech/encoder.int8.onnx" "$folder/encoder.int8.onnx" 6716910b7a0833997fec7a410494c995d70124001a0e9b66d6370d6aced577e0

# Cleanup for Light: Dictation Cleanup 4B.
get "https://huggingface.co/hasanchadaram/dictation-cleanup-qwen3.5-4b-gguf/resolve/d2fd182289b51652bad5c0b9f1e1118343f152bf/Qwen3.5-4B.Q4_K_M.gguf" \
  models/cleanup/dictation-cleanup-4b.gguf d909820f5e6e42b5f3623763f70babdc93ee33aa8f6677ad3ea182f05f3f40dd

# Cleanup for Medium and High: Qwen3.5 4B.
if [[ "$general" == yes ]]; then
  get "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf" \
    models/cleanup/qwen3.5-4b.gguf 00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4
fi

echo "Done."
