#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics; export VIARETO_TEST_SCREEN=1; rustup target add x86_64-apple-darwin aarch64-apple-darwin >/dev/null 2>&1
cargo xtask package > pics/package.log 2>&1 || { tail -30 pics/package.log; exit 1; }
for run in 1 2 3; do echo "######## run $run"; cargo xtask verify-package 2>&1 | tail -60; [ -d target/package/universal-apple-darwin/kept ] && cp -R target/package/universal-apple-darwin/kept pics/kept-$run; done
ls -R pics | head -40; true
