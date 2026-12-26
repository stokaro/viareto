#!/bin/bash
# The storage folder of Slack, and the editions of the Linux stores with a real user session.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics t; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }
if [ "$(uname)" = Darwin ]; then
  sw_vers -productVersion; HOMEBREW_NO_AUTO_UPDATE=1 lim 400 brew install --cask -q slack > t/brew.txt 2>&1; sudo xattr -dr com.apple.quarantine /Applications/Slack.app
  open -a /Applications/Slack.app; sleep 45; D="$HOME/Library/Application Support/Slack"; ls -la "$D/storage"; ls -la "$D/installation" | head; python3 -c "import json,sys; print(sorted(json.load(open(sys.argv[1]))))" "$D/local-settings.json"
  A=/Applications/Slack.app/Contents/Resources/app.asar
  strings -n 6 "$A" | grep -o '.\{60\}root-state.\{60\}' | head -5; strings -n 6 "$A" | grep -o '.\{80\}slack://doc?team.\{120\}' | head -3
  codesign -d --entitlements - /Applications/Slack.app 2>/dev/null | grep -i sandbox; exit 0
fi
. /etc/os-release; echo "$PRETTY_NAME"; sudo apt-get update -qq; sudo apt-get install -y -qq flatpak dbus-x11 xvfb imagemagick dbus-user-session xdg-desktop-portal xdg-desktop-portal-gtk > t/apt.txt 2>&1
sudo loginctl enable-linger $USER; export XDG_RUNTIME_DIR=/run/user/$(id -u); for i in 1 2 3 4 5 6 7 8; do [ -S $XDG_RUNTIME_DIR/bus ] && break; sleep 1; done; export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus; ls $XDG_RUNTIME_DIR | tr '\n' ' '; echo
export DISPLAY=:77; (Xvfb :77 -screen 0 1280x800x24 > /dev/null 2>&1 &); sleep 2; systemctl --user import-environment DISPLAY
sudo snap install slack 2>&1 | tail -1; systemd-run --user --scope snap run slack --disable-gpu > t/snap.log 2>&1 & sleep 60; import -window root pics/snap.png; tail -4 t/snap.log | cut -c1-200
echo "== snap"; find $HOME/snap/slack -maxdepth 5 -type d -name storage 2>/dev/null; readlink $HOME/snap/slack/current; ls $HOME/snap/slack/current/.config/Slack 2>/dev/null | tr '\n' ' '; echo; pkill -f /snap/slack
flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo; flatpak --user install -y --noninteractive flathub com.slack.Slack > t/flatpak.txt 2>&1 || tail -3 t/flatpak.txt
flatpak --user run --nosocket=wayland com.slack.Slack --disable-gpu > t/flat.log 2>&1 & sleep 60; import -window root pics/flatpak.png; tail -6 t/flat.log | cut -c1-200
echo "== flatpak"; find $HOME/.var/app/com.slack.Slack -maxdepth 4 -type d -name storage 2>/dev/null; ls $HOME/.var/app/com.slack.Slack/config $HOME/.var/app/com.slack.Slack/config/Slack 2>/dev/null | tr '\n' ' '; flatpak --user info -M com.slack.Slack | grep -i filesystems
exit 0
