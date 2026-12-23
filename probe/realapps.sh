#!/bin/bash
# Links of services in their real apps, on a disposable Mac of GitHub Actions.
sw_vers -productVersion; mkdir -p pics demo
limit() { perl -e 'alarm shift; exec @ARGV' "$@"; }
for cask in zoom slack discord telegram; do HOMEBREW_NO_AUTO_UPDATE=1 limit 300 brew install --cask -q $cask > pics/brew-$cask.txt 2>&1 || tail -3 pics/brew-$cask.txt; done
for app in zoom.us Slack Discord Telegram; do [ -d "/Applications/$app.app" ] && { sudo xattr -dr com.apple.quarantine "/Applications/$app.app"; echo "$app $(defaults read "/Applications/$app.app/Contents/Info" CFBundleShortVersionString)"; }; done
cargo build -q -p viareto-cli || exit 1
CLI=$PWD/target/debug/viareto-cli; export VIARETO_DATA_DIR=$PWD/demo
echo '{"schema_version":1,"primary":{"type":"browser","browser":"com.apple.Safari"},"links":{"expand":false}}' > demo/settings.json
/usr/sbin/screencapture -x pics/start.png; sleep 1
titles() { limit 30 osascript -e 'tell application "System Events" to get {name, name of windows} of (every process whose background only is false)' 2>&1 | cut -c1-600; }
n=0
echo "== apps"
while read -r process link; do n=$((n+1))
  echo "-- $process"; $CLI route "$link"; limit 60 $CLI open "$link"; sleep 18; titles; limit 20 screencapture -x "pics/$n-${process// /}.png"
  ps -axo args= | grep -i -o '[a-z-]*:/[^ ]*' | grep -v '^https\?:\|^file:' | sort -u | head -5
  pkill -x "$process"; sleep 3
done <<'L'
AppStore https://apps.apple.com/us/app/xcode/id497799835
Podcasts https://podcasts.apple.com/us/podcast/the-daily/id1200361736
Music https://music.apple.com/us/album/thriller/269572838
zoom.us https://zoom.us/j/12345?pwd=abc
Slack https://app.slack.com/client/T00000000/C00000000
Discord https://discord.com/invite/discord-testers
Telegram https://t.me/telegram
L
exit 0
