#!/bin/bash
# Containers of Firefox with the package of the extension, on a disposable machine of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics esr; node --version
curl -fsSL -o esr/f.dmg "https://download.mozilla.org/?product=firefox-esr-latest-ssl&os=osx&lang=en-US" && hdiutil attach -quiet -nobrowse -mountpoint "$PWD/esr/m" esr/f.dmg; ls esr/m
sudo rm -rf /Applications/Firefox.app; sudo ditto "$(ls -d esr/m/*.app | head -1)" /Applications/Firefox.app; sudo xattr -dr com.apple.quarantine /Applications/Firefox.app; hdiutil detach -quiet "$PWD/esr/m"
/Applications/Firefox.app/Contents/MacOS/firefox --version
cargo xtask extension | tail -1; cargo build -q -p viareto -p viareto-cli || exit 1
perl -e 'alarm 420; exec @ARGV' node probe/box.mjs /Applications/Firefox.app/Contents/MacOS/firefox; screencapture -x pics/end.png; exit 0
