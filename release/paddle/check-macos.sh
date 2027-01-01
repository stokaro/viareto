#!/bin/bash
# From the repository root, using public test vectors and a reserved test host.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fixtures=release/paddle/fixtures.txt
export PADDLE_ENV=sandbox VIARETO_CHECKOUT_URL=https://checkout.example/viareto/
IFS= read -r VIARETO_LICENSE_PUBLIC_KEY < "$fixtures"
export VIARETO_LICENSE_PUBLIC_KEY
cargo xtask paddle-package
target=${CARGO_TARGET_DIR:-target}
xcrun --sdk macosx swiftc -parse-as-library -warnings-as-errors \
    crates/platform-macos/store/Paddle.swift release/paddle/CheckLicense.swift \
    "$target/paddle-adapter/sandbox/arm64/Distribution.swift" -o "$work/check"
"$work/check" < "$fixtures"
