#!/bin/bash
# The one certificate that signs every BooWrite release. It lives in 1Password, which also makes
# its password. Nobody ever has to see or type it.
#
#   ./scripts/make-certificate.sh            make it, once, and add it to this Mac
#   ./scripts/make-certificate.sh --restore  add it to another Mac, from 1Password
#   ./scripts/make-certificate.sh --github   store it on GitHub, for release builds
#
# macOS remembers permissions by this certificate. If it is lost, everybody has to allow the
# microphone and Accessibility again after the next update. So never delete it from 1Password.
#
# Needs 1Password's command line tool, op. Set BOOWRITE_VAULT to use another vault than Personal.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin"
umask 077

item="BooWrite signing certificate"
vault="${BOOWRITE_VAULT:-Personal}"
file="BooWrite-certificate.p12"
keychain="$HOME/Library/Keychains/login.keychain-db"
repo="PopBot/boowrite"

fail() {
  echo "$1" >&2
  exit 1
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

make_it() {
  # A failed search must never look like "there is none yet".
  local titles
  titles=$(op item list --vault "$vault" --format json) || fail "1Password did not answer. Unlock it and try again."
  if grep -qF "\"$item\"" <<< "$titles"; then
    fail "1Password already has a \"$item\". Use --restore. A new one would reset everybody's permissions."
  fi
  grep -q '^signer=""$' scripts/install.sh || fail "scripts/install.sh already names a certificate. Use --restore."

  # The answer contains the password, so it is thrown away.
  op item create --category password --title "$item" --vault "$vault" \
    --generate-password='letters,digits,40' --format json > /dev/null

  cat > "$work/settings" <<'SETTINGS'
[req]
distinguished_name = name
x509_extensions = use
prompt = no
[name]
CN = BooWrite
[use]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
SETTINGS
  openssl req -x509 -newkey rsa:3072 -sha256 -nodes -days 7300 -config "$work/settings" \
    -keyout "$work/key" -out "$work/made" 2>/dev/null
  P=$(op read "op://$vault/$item/password") openssl pkcs12 -export -name BooWrite \
    -inkey "$work/key" -in "$work/made" -out "$work/$file" -passout env:P
  op item edit "$item" --vault "$vault" "${file/./\\.}[file]=$work/$file" --format json > /dev/null
  rm "$work/key" "$work/$file"
}

# Always work with the copy that came back from 1Password. That proves the backup is good.
fetch() {
  password=$(op read "op://$vault/$item/password") || fail "1Password has no \"$item\" in $vault."
  op read --out-file "$work/backup" "op://$vault/$item/$file" > /dev/null
  P="$password" openssl pkcs12 -in "$work/backup" -passin env:P -nokeys -out "$work/certificate" 2>/dev/null ||
    fail "The certificate in 1Password does not open with its password."
  fingerprint=$(openssl x509 -in "$work/certificate" -noout -fingerprint -sha1 | cut -d = -f 2 | tr -d : | tr 'A-F' 'a-f')
  [[ ${#fingerprint} == 40 ]] || fail "The certificate in 1Password could not be read."
}

add_to_mac() {
  if security find-identity -p codesigning "$keychain" | grep -qi "$fingerprint"; then
    echo "This Mac already has it."
  else
    security import "$work/backup" -f pkcs12 -k "$keychain" -P "$password" -T /usr/bin/codesign > /dev/null
  fi
  # The install script only accepts apps signed with this certificate.
  local known
  known=$(sed -n 's/^signer="\(.*\)"$/\1/p' scripts/install.sh)
  [[ -z "$known" || "$known" == "$fingerprint" ]] || fail "scripts/install.sh names another certificate: $known"
  sed -i '' "s/^signer=.*/signer=\"$fingerprint\"/" scripts/install.sh
  echo "Fingerprint: $fingerprint (not a secret)"
  echo "The first build asks to use the key. Choose Always Allow."
}

command -v op > /dev/null || fail "Install 1Password's command line tool first: brew install 1password-cli"
case "${1:-}" in
  "")
    if security find-certificate -c BooWrite "$keychain" > /dev/null 2>&1; then
      fail "This Mac already has a BooWrite certificate."
    fi
    make_it
    fetch
    add_to_mac
    echo "Done. It is in 1Password, in $vault. Commit the change in scripts/install.sh."
    ;;
  --restore)
    fetch
    add_to_mac
    ;;
  --github)
    fetch
    [[ "$(sed -n 's/^signer="\(.*\)"$/\1/p' scripts/install.sh)" == "$fingerprint" ]] ||
      fail "scripts/install.sh names another certificate."
    base64 -i "$work/backup" | gh secret set SIGNING_CERTIFICATE --env release --repo "$repo"
    printf %s "$password" | gh secret set SIGNING_PASSWORD --env release --repo "$repo"
    echo "Stored. Only release builds that you approve can use it."
    ;;
  *)
    echo "Usage: $0 [--restore | --github]" >&2
    exit 2
    ;;
esac
