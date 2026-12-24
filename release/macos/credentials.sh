#!/bin/bash
# Puts the certificate for the signature into a keychain of its own, and the
# key for Apple's check into a file. Only for a machine that is thrown away.
#
# usage: credentials.sh FOLDER
#
# CERTIFICATE           the certificate with its private key, .p12 in Base64
# CERTIFICATE_PASSWORD  the password of that file
# KEY                   the key for the App Store Connect API, the text of the .p8
set -euo pipefail
[ -n "${GITHUB_ACTIONS:-}" ] || { echo "This is only for GitHub Actions." >&2; exit 1; }
folder=$1
for name in CERTIFICATE CERTIFICATE_PASSWORD KEY; do
    [ -n "${!name:-}" ] || { echo "::error::The environment \"release\" has no value for $name"; exit 1; }
done
umask 077
keychain=$folder/release.keychain-db
password=$(openssl rand -hex 24)
trap 'rm -f "$folder/certificate.p12"' EXIT
printf %s "$CERTIFICATE" | base64 --decode >"$folder/certificate.p12"
printf '%s\n' "$KEY" >"$folder/notary.p8"

security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 7200 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$folder/certificate.p12" -k "$keychain" -P "$CERTIFICATE_PASSWORD" \
    -T /usr/bin/codesign >/dev/null
# Without this codesign asks on the screen.
security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
security list-keychains -d user -s "$keychain" login.keychain-db
security find-identity -p codesigning "$keychain" | tail -n 1
