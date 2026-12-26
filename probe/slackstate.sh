#!/bin/bash
# bash probe/slackstate.sh: where each edition of Slack keeps what it knows of its workspaces, without an account.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics t; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }
shape() { python3 - "$1" <<'P'
import json, sys
v = json.load(open(sys.argv[1]))
print("   ", "top:", ", ".join(sorted(v)))
w = v.get("workspaces"); print("    workspaces:", type(w).__name__, len(w) if hasattr(w, "__len__") else w)
P
}
found() { echo "== $1"; find "${@:2}" -name 'root-state.json' 2>/dev/null | while read -r f; do echo "  $f"; ls -l "$f" | cut -c1-60; shape "$f"; done; for d in "${@:2}"; do ls "$d" 2>/dev/null | head -40 | tr '\n' ' '; echo; done; }
if [ "$(uname)" = Darwin ]; then
  sw_vers -productVersion; HOMEBREW_NO_AUTO_UPDATE=1 lim 400 brew install --cask -q slack > t/brew.txt 2>&1 || tail -3 t/brew.txt; sudo xattr -dr com.apple.quarantine /Applications/Slack.app; defaults read /Applications/Slack.app/Contents/Info CFBundleShortVersionString; defaults read /Applications/Slack.app/Contents/Info CFBundleIdentifier
  codesign -d --entitlements - /Applications/Slack.app 2>/dev/null | grep -A1 -i 'sandbox\|application-groups' | head
  open -a /Applications/Slack.app; sleep 40; screencapture -x pics/slack.png
  found "direct download" "$HOME/Library/Application Support/Slack"; ls -d "$HOME/Library/Containers/"*slack* "$HOME/Library/Group Containers/"*slack* 2>/dev/null
  A=/Applications/Slack.app/Contents/Resources/app.asar
else
  export DISPLAY=:77; (Xvfb :77 -screen 0 1280x800x24 > /dev/null 2>&1 &); sleep 2; . /etc/os-release; echo "$PRETTY_NAME"
  sudo apt-get update -qq; sudo apt-get install -y -qq flatpak dbus-x11 xvfb imagemagick > t/apt.txt 2>&1; pgrep Xvfb > /dev/null || { (Xvfb :77 -screen 0 1280x800x24 > /dev/null 2>&1 &); sleep 2; }
  curl -fsSL -o t/slack.deb https://downloads.slack-edge.com/desktop-releases/linux/x64/4.53.304/slack-desktop-4.53.304-amd64.deb && sudo apt-get install -y -qq ./t/slack.deb > t/deb.txt 2>&1; dpkg -s slack-desktop | grep Version
  (dbus-run-session -- slack --no-sandbox --disable-gpu > t/slack.log 2>&1 &); sleep 35; import -window root pics/deb.png; pkill -f /usr/lib/slack/slack; found "deb" "$HOME/.config/Slack"; A=/usr/lib/slack/resources/app.asar
  sudo snap install slack 2>&1 | tail -1; snap list slack 2>/dev/null; (dbus-run-session -- /snap/bin/slack --no-sandbox --disable-gpu > t/snap.log 2>&1 &); sleep 45; import -window root pics/snap.png; pkill -f /snap/slack; tail -3 t/snap.log; found "snap" $HOME/snap/slack
  flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo; flatpak --user install -y --noninteractive flathub com.slack.Slack > t/flatpak.txt 2>&1 || tail -3 t/flatpak.txt; flatpak --user info com.slack.Slack | grep -i 'version\|commit' | head -3
  (dbus-run-session -- flatpak --user run com.slack.Slack > t/flat.log 2>&1 &); sleep 45; import -window root pics/flatpak.png; tail -3 t/flat.log; found "flatpak" $HOME/.var/app/com.slack.Slack
fi
echo "== the parts of slack: links that the program names"; ls -l "$A" | cut -c1-60; strings -n 6 "$A" | grep -o 'slack://[a-zA-Z_?=&{}$.-]*' | sort | uniq -c | sort -rn | head -20; strings -n 4 "$A" | grep -o '["'"'"']\(thread_ts\|message_ts\|share-file\|magic-login\|canvas\|huddle\)["'"'"']' | sort | uniq -c | head -20
exit 0
