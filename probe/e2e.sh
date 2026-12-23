#!/bin/zsh
[ -n "$GITHUB_ACTIONS" ] || { echo "only on a runner"; exit 1; }
cargo build -q --locked -p viareto-cli
python3 probe/safari2.py
exit 0
