#!/bin/bash
# Make the one certificate that signs every BooWrite release. Run this once, yourself.
#
#   ./scripts/make-certificate.sh          make it, back it up, and add it to this Mac
#   ./scripts/make-certificate.sh --github  store the backup on GitHub, for release builds
#
# macOS remembers permissions by this certificate. If it is lost, everybody has to allow the
# microphone and Accessibility again after the next update. Keep the backup and its password safe.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin"
umask 077

backup="$HOME/BooWrite-certificate.p12"
repo="PopBot/boowrite"

if [[ "${1:-}" == "--github" ]]; then
  [[ -f "$backup" ]] || { echo "There is no $backup. Put the backup there first." >&2; exit 1; }
  read -rsp "Password of the backup: " password; echo
  P="$password" openssl pkcs12 -in "$backup" -passin env:P -nokeys -out /dev/null 2>/dev/null ||
    { echo "That password does not open the backup." >&2; exit 1; }
  base64 -i "$backup" | gh secret set SIGNING_CERTIFICATE --env release --repo "$repo"
  printf %s "$password" | gh secret set SIGNING_PASSWORD --env release --repo "$repo"
  echo "Stored. Only release builds that you approve can use it."
  exit
fi
[[ $# == 0 ]] || { echo "Usage: $0 [--github]" >&2; exit 2; }

if [[ -e "$backup" ]] || security find-certificate -c BooWrite >/dev/null 2>&1; then
  echo "A BooWrite certificate already exists. Making another would reset everybody's permissions." >&2
  exit 1
fi

echo "Choose a password for the backup file (12 characters or more). Save it in your password manager."
read -rsp "Password: " password; echo
read -rsp "Again: " again; echo
[[ "$password" == "$again" ]] || { echo "Those are not the same." >&2; exit 1; }
[[ ${#password} -ge 12 ]] || { echo "That is too short." >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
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
  -keyout "$work/key" -out "$work/certificate" 2>/dev/null
P="$password" openssl pkcs12 -export -name BooWrite -inkey "$work/key" -in "$work/certificate" \
  -out "$work/backup" -passout env:P
security import "$work/backup" -k "$HOME/Library/Keychains/login.keychain-db" -P "$password" \
  -T /usr/bin/codesign >/dev/null
mv "$work/backup" "$backup"

# The install script only accepts apps signed with this certificate.
fingerprint=$(openssl x509 -in "$work/certificate" -noout -fingerprint -sha1 | cut -d = -f 2 | tr -d : | tr 'A-F' 'a-f')
sed -i '' "s/^signer=.*/signer=\"$fingerprint\"/" scripts/install.sh

echo
echo "Done."
echo "1. Copy $backup to a safe place outside this Mac, such as your password manager."
echo "2. Commit the change in scripts/install.sh. The fingerprint in it is not a secret."
echo "3. The first build asks to use the key. Choose Always Allow."
