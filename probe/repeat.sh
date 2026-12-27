#!/bin/bash
# The extension in the browsers of several makers, on a disposable machine of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics; node --version
if [ "$(uname)" = Darwin ]; then
  brew install --cask --quiet brave-browser vivaldi 2>&1 | tail -2
  for a in Firefox "Google Chrome" "Microsoft Edge" "Brave Browser" Vivaldi; do sudo xattr -dr com.apple.quarantine "/Applications/$a.app" 2>/dev/null; done
  cargo build -q -p viareto -p viareto-cli || exit 1
  perl -e 'alarm 900; exec @ARGV' node probe/repeat.mjs; screencapture -x pics/end.png
else
  sudo install -d /etc/apt/keyrings
  curl -fsSL https://repo.vivaldi.com/stable/linux_signing_key.pub | gpg --dearmor | sudo tee /etc/apt/keyrings/vivaldi.gpg > /dev/null
  echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/vivaldi.gpg] https://repo.vivaldi.com/stable/deb/ stable main" | sudo tee /etc/apt/sources.list.d/vivaldi-probe.list > /dev/null
  sudo curl -fsSLo /etc/apt/keyrings/brave.gpg https://brave-browser-apt-release.s3.brave.com/brave-browser-archive-keyring.gpg
  echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/brave.gpg] https://brave-browser-apt-release.s3.brave.com/ stable main" | sudo tee /etc/apt/sources.list.d/brave-probe.list > /dev/null
  sudo apt-get update -qq 2>&1 | tail -2; sudo apt-get install -y -qq brave-browser vivaldi-stable libgtk-4-dev libadwaita-1-dev openbox xvfb dbus-x11 2>&1 | tail -1
  cargo build -q -p viareto -p viareto-cli || exit 1
  timeout 900 xvfb-run -a -s "-screen 0 1400x1000x24 -noreset" dbus-run-session -- sh -c "openbox & sleep 1; node probe/repeat.mjs"
fi
exit 0
