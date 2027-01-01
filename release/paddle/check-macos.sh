#!/bin/bash
# From the repository root, using an ephemeral key and a reserved test host.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
node --test release/paddle/service/service.test.mjs
node --input-type=module > "$work/keys" <<'JS'
import { generateKeyPairSync } from 'node:crypto';
import { publicHex } from './release/paddle/service/config.mjs';
import { licenseFor } from './release/paddle/service/service.mjs';
const { privateKey } = generateKeyPairSync('ed25519');
console.log(publicHex(privateKey));
for (const env of ['sandbox', 'live']) {
    console.log(licenseFor(env, 'txn_01h123456789abcdefghjkmnpq', privateKey));
}
JS
export PADDLE_ENV=sandbox VIARETO_CHECKOUT_URL=https://checkout.example/viareto/
VIARETO_LICENSE_PUBLIC_KEY=$(sed -n '1p' "$work/keys")
export VIARETO_LICENSE_PUBLIC_KEY
cargo xtask paddle-package
target=${CARGO_TARGET_DIR:-target}
xcrun --sdk macosx swiftc -parse-as-library -warnings-as-errors \
    crates/platform-macos/store/Paddle.swift release/paddle/CheckLicense.swift \
    "$target/paddle-adapter/sandbox/arm64/Distribution.swift" -o "$work/check"
"$work/check" "$(sed -n '2p' "$work/keys")" "$(sed -n '3p' "$work/keys")"
