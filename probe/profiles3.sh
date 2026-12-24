#!/bin/bash
# Installs more browsers on a disposable GitHub runner and starts profiles.py there.
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics t
cargo build -q -p viareto-cli || exit 1
case "$RUNNER_OS" in
macOS) echo "== macOS $(sw_vers -productVersion)"; for c in brave-browser vivaldi chromium opera; do brew install --cask $c > t/$c.log 2>&1 || tail -2 t/$c.log; done; for a in "Brave Browser" Vivaldi Chromium Opera; do xattr -dr com.apple.quarantine "/Applications/$a.app" 2>/dev/null; done; python3 probe/profiles.py ;;
Windows) for c in brave vivaldi chromium opera; do choco install $c -y --no-progress > t/$c.log 2>&1 || tail -3 t/$c.log; done; python probe/profiles.py ;;
Linux) . /etc/os-release; echo "== $PRETTY_NAME"; sudo apt-get update -q > t/apt.log 2>&1; sudo apt-get install --yes --no-install-recommends xvfb openbox imagemagick dbus-user-session >> t/apt.log 2>&1
  for s in brave vivaldi opera; do sudo snap install $s > t/$s.log 2>&1 || tail -2 t/$s.log; done
  sudo loginctl enable-linger $USER; export XDG_RUNTIME_DIR=/run/user/$(id -u) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus DISPLAY=:77 XDG_CURRENT_DESKTOP=GNOME; sleep 2
  sudo sysctl -q kernel.apparmor_restrict_unprivileged_userns=0; Xvfb :77 -screen 0 1280x900x24 -noreset > t/xvfb.log 2>&1 & sleep 1; openbox > /dev/null 2>&1 & dbus-update-activation-environment --systemd DISPLAY; python3 probe/profiles.py ;;
esac
exit 0
