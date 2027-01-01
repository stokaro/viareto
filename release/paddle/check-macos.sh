#!/bin/bash
# From the repository root, using public test vectors and a reserved test host.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fixtures=release/paddle/fixtures.txt
# A key for the updates: the private half in a file, as Sparkle exports it.
node --input-type=module - "$work/update-key" > "$work/update-public" <<'JS'
import { generateKeyPairSync } from 'node:crypto';
import { writeFileSync } from 'node:fs';
const { d, x } = generateKeyPairSync('ed25519').privateKey.export({ format: 'jwk' });
const base64 = (text) => Buffer.from(text, 'base64url').toString('base64');
writeFileSync(process.argv[2], base64(d), { mode: 0o600 });
console.log(base64(x));
JS
export PADDLE_ENV=sandbox VIARETO_CHECKOUT_URL=https://checkout.example/viareto/
IFS= read -r VIARETO_LICENSE_PUBLIC_KEY < "$fixtures"
export VIARETO_LICENSE_PUBLIC_KEY
VIARETO_UPDATE_PUBLIC_KEY=$(cat "$work/update-public")
export VIARETO_UPDATE_PUBLIC_KEY
cargo xtask paddle-package
VIARETO_UPDATE_KEY_FILE="$work/update-key" cargo xtask update-feed
target=${CARGO_TARGET_DIR:-target}
xcrun --sdk macosx swiftc -parse-as-library -warnings-as-errors \
    crates/platform-macos/store/Paddle.swift release/paddle/CheckLicense.swift \
    "$target/paddle-adapter/sandbox/arm64/Distribution.swift" -o "$work/check"
"$work/check" < "$fixtures"
# It installs the application and becomes the default browser.
if [[ ${RUNNER_ENVIRONMENT:-} == github-hosted && ${VIARETO_TEST_SCREEN:-} == 1 ]]; then
    folder=$target/package/paddle-macos-sandbox
    bash release/paddle/check-updates.sh "$folder"/Viareto-*.dmg "$folder/website" "$target/update-pictures"
fi
