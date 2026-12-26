#!/bin/bash
# Profiles of the browsers that got an entry, on a disposable machine of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p t pics; cargo build -q -p viareto-cli || exit 1
if [ "$(uname)" = Darwin ]; then
  export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
  for c in $GET; do brew install --cask -q $c > t/$c.txt 2>&1 || echo "$c is not installed"; done; sudo xattr -dr com.apple.quarantine /Applications/*.app 2>/dev/null; sleep 5
  PY=python3
else
  sudo apt-get update -qq > /dev/null 2>&1; sudo apt-get install -y -qq --no-install-recommends flatpak dbus-user-session xvfb openbox xdotool imagemagick > t/apt.log 2>&1
  sudo loginctl enable-linger $USER; export XDG_RUNTIME_DIR=/run/user/$(id -u) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus; sleep 2; sudo sysctl -q kernel.apparmor_restrict_unprivileged_userns=0
  flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
  for c in $GET; do flatpak install --user -y --noninteractive flathub $c > t/$c.txt 2>&1 || echo "$c is not installed"; done
  export XDG_DATA_DIRS="$HOME/.local/share/flatpak/exports/share:/usr/local/share:/usr/share" DISPLAY=:77; (Xvfb :77 -screen 0 1280x900x24 -noreset > t/xvfb.log 2>&1 &); sleep 1; (openbox > /dev/null 2>&1 &); dbus-update-activation-environment --systemd DISPLAY XDG_DATA_DIRS 2>/dev/null
  PY=python3
fi
$PY probe/regprof.py; exit 0
