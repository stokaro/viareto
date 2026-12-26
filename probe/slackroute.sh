#!/bin/bash
# Viareto with a made-up list of workspaces in each edition of Slack.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics t; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }
STATE=\'{"settings":{"token":"SECRET"},"workspaces":{"T06AGC46Q":{"domain":"acme","id":"T06AGC46Q","name":"Acme Inc.","order":0,"token":"SECRET"},"E1":{"domain":"acme-org","id":"E1","name":"Org"}}}'
cargo build -q -p viareto-cli || exit 1; CLI=target/debug/viareto-cli; export VIARETO_DATA_DIR=$PWD/t/data; mkdir -p $VIARETO_DATA_DIR; echo '{"schema_version":2,"links":{"expand":false}}' > $VIARETO_DATA_DIR/settings.json
ask() { for l in "https://acme.slack.com/archives/C07345NC8/p1794187000000100?thread_ts=1794186944.520669&cid=C07345NC8" "https://stranger.slack.com/archives/C07345NC8" "https://acme.enterprise.slack.com/archives/C1"; do $CLI route --offline "$l" 2>&1 | tail -3 | sed 's/^/    /'; done; $CLI doctor 2>/dev/null | grep -i -A2 workspaces | sed 's/^/    /'; $CLI doctor --json 2>/dev/null | grep -c "SECRET\|Acme"; }
put() { mkdir -p "$1/storage"; echo "$STATE" > "$1/storage/root-state.json"; }
if [ "$(uname)" = Darwin ]; then
  sw_vers -productVersion; HOMEBREW_NO_AUTO_UPDATE=1 lim 400 brew install --cask -q slack > t/brew.txt 2>&1; sudo xattr -dr com.apple.quarantine /Applications/Slack.app
  open -g -a /Applications/Slack.app; sleep 20; D="$HOME/Library/Application Support/Slack"; echo "== nobody has signed in"; ask; osascript -e 'tell application "Slack" to quit'; sleep 4; pkill -x Slack; put "$D"; echo "== a list"; ask; echo '{"teams":{}}' > "$D/storage/root-state.json"; echo "== another form"; ask; chmod 000 "$D/storage"; echo "== refused"; ask; chmod 700 "$D/storage"; put "$D"
  $CLI open "https://acme.slack.com/archives/C07345NC8" 2>&1 | tail -3; sleep 12; pgrep -x Slack > /dev/null && echo "Slack runs"; screencapture -x pics/slack.png; exit 0
fi
. /etc/os-release; echo "$PRETTY_NAME"; sudo apt-get update -qq; sudo apt-get install -y -qq flatpak dbus-user-session > t/apt.txt 2>&1
curl -fsSL -o t/slack.deb https://downloads.slack-edge.com/desktop-releases/linux/x64/4.53.304/slack-desktop-4.53.304-amd64.deb && sudo apt-get install -y -qq ./t/slack.deb > t/deb.txt 2>&1; ls /usr/share/applications | grep -i slack
echo "== deb"; put $HOME/.config/Slack; ask; sudo apt-get remove -y -qq slack-desktop > /dev/null 2>&1; mv $HOME/.config/Slack t/away
sudo snap install slack 2>&1 | tail -1; ls /var/lib/snapd/desktop/applications | grep -i slack; export XDG_DATA_DIRS=/usr/share:/var/lib/snapd/desktop
mkdir -p $HOME/snap/slack/272; ln -sfn 272 $HOME/snap/slack/current; echo "== snap"; ask; put $HOME/snap/slack/current/.config/Slack; ask; sudo snap remove slack > /dev/null 2>&1
flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo; flatpak --user install -y --noninteractive flathub com.slack.Slack > t/flatpak.txt 2>&1 || tail -3 t/flatpak.txt; export XDG_DATA_DIRS=/usr/share:$HOME/.local/share/flatpak/exports/share
echo "== flatpak"; put $HOME/.var/app/com.slack.Slack/config/Slack; ask
exit 0
