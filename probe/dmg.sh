#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
rustup target add x86_64-apple-darwin >/dev/null 2>&1; softwareupdate --install-rosetta --agree-to-license >/dev/null 2>&1
mkdir -p pics; export VIARETO_TEST_SCREEN=1
if [ -z "$(ls target/package/universal-apple-darwin/*.dmg 2>/dev/null)" ]; then cargo xtask package > pics/package.log 2>&1 || { tail -20 pics/package.log; exit 1; }; fi
cargo xtask verify-package 2>/dev/null
cp target/package/universal-apple-darwin/* pics/
swift - <<'S'
import AppKit
let image = NSWorkspace.shared.icon(forFile: "/Users/runner/work/viareto/viareto/target/icon/Viareto.app")
print(image.size)
S
ditto target/package/x /dev/null 2>/dev/null; true
