#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
rustup target add x86_64-apple-darwin >/dev/null 2>&1; arch -x86_64 /usr/bin/true 2>/dev/null || sudo softwareupdate --install-rosetta --agree-to-license >/dev/null 2>&1
arch -x86_64 /usr/bin/true && echo "rosetta is there"
mkdir -p pics; export VIARETO_TEST_SCREEN=1
# A certificate of our own tries the way of the secrets and of codesign.
T=$(mktemp -d); cat > $T/c.cnf <<'C'
[req]
distinguished_name=d
x509_extensions=e
prompt=no
[d]
CN=Viareto Trial
[e]
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
basicConstraints=critical,CA:false
C
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 2 -keyout $T/k.pem -out $T/c.pem -config $T/c.cnf 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey $T/k.pem -in $T/c.pem -out $T/c.p12 -passout pass:trial
CERTIFICATE=$(base64 -i $T/c.p12) CERTIFICATE_PASSWORD=trial KEY=none bash release/macos/credentials.sh "$RUNNER_TEMP"; echo "credentials: $?"
[ "$(sw_vers -productVersion | cut -d. -f1)" = 15 ] && sudo security add-trusted-cert -d -r trustRoot -p codeSign -k /Library/Keychains/System.keychain $T/c.pem; security find-identity -v -p codesigning
VIARETO_SIGN_IDENTITY="Viareto Trial" cargo xtask package > pics/package.log 2>&1 || { tail -20 pics/package.log; }
ls target/package/universal-apple-darwin; cargo xtask verify-package 2>/dev/null
security delete-keychain "$RUNNER_TEMP/release.keychain-db"
cargo xtask package >> pics/package.log 2>&1 || { tail -20 pics/package.log; exit 1; }
cargo xtask verify-package 2>/dev/null | grep -v '^ok'
echo "== left"; find ~/Library /Library -iname '*viareto*' -prune 2>/dev/null
cp target/package/universal-apple-darwin/* pics/
IMAGE=$(ls target/package/universal-apple-darwin/*.dmg); xattr -w com.apple.quarantine "0081;$(printf %x $(date +%s));Safari;" "$IMAGE"
open "$IMAGE"; sleep 8
osascript -e 'tell application "Finder"' -e 'activate' -e 'set bounds of front window to {200, 120, 860, 480}' -e 'end tell'; sleep 2; screencapture -x pics/image.png
cp -R "/Volumes/Viareto/Viareto.app" /Applications/; ls -ld /Applications/Viareto.app; xattr -l /Applications/Viareto.app | head -3; spctl --assess -vv /Applications/Viareto.app
open "/Applications/Viareto.app" & sleep 10; screencapture -x pics/first.png
xattr -dr com.apple.quarantine /Applications/Viareto.app; sleep 1; pkill -x CoreServicesUIAgentNone; open "x-apple.systempreferences:com.apple.Desktop-Settings.extension"; sleep 8; screencapture -x pics/settings.png
true
