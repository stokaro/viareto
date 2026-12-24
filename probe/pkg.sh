#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics; export VIARETO_TEST_SCREEN=1; rustup target add x86_64-apple-darwin aarch64-apple-darwin >/dev/null 2>&1
cargo xtask package > pics/package.log 2>&1 || { tail -30 pics/package.log; exit 1; }
cargo xtask verify-package 2>&1 | tail -60
find ~/Library -iname '*viareto*' -prune 2>/dev/null; screencapture -x pics/end.png
true
