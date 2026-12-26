#!/bin/bash
# The extension with the running application, on a disposable machine of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics; cargo build -q -p viareto -p viareto-cli || exit 1; node --version
sudo xattr -dr com.apple.quarantine /Applications/Firefox.app "/Applications/Microsoft Edge.app" 2>/dev/null; perl -e 'alarm 700; exec @ARGV' node probe/real.mjs; screencapture -x pics/end.png; find ~/Library/Application\ Support -name 'com.stokaro.viareto.json' 2>/dev/null; exit 0
