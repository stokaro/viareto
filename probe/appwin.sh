#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics
if [ "$(uname)" = Darwin ]; then
  for c in brave-browser vivaldi opera opera-gx ungoogled-chromium helium-browser comet yandex arc thebrowsercompany-dia naver-whale; do brew install --cask --quiet $c > /dev/null 2>&1 && echo "installed $c" || echo "no $c"; done
  sudo xattr -dr com.apple.quarantine /Applications/*.app 2>/dev/null
  cargo build -q -p viareto-cli && cargo build -q -p viareto-system --example open || exit 1
  perl -e 'alarm 1500; exec @ARGV' node probe/appwin.mjs
else
  sudo install -d /etc/apt/keyrings
  curl -fsSL https://repo.vivaldi.com/stable/linux_signing_key.pub | gpg --dearmor | sudo tee /etc/apt/keyrings/vivaldi.gpg > /dev/null
  echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/vivaldi.gpg] https://repo.vivaldi.com/stable/deb/ stable main" | sudo tee /etc/apt/sources.list.d/vivaldi-probe.list > /dev/null
  sudo curl -fsSLo /etc/apt/keyrings/brave.gpg https://brave-browser-apt-release.s3.brave.com/brave-browser-archive-keyring.gpg
  echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/brave.gpg] https://brave-browser-apt-release.s3.brave.com/ stable main" | sudo tee /etc/apt/sources.list.d/brave-probe.list > /dev/null
  curl -fsSL https://deb.opera.com/archive.key | gpg --dearmor | sudo tee /etc/apt/keyrings/opera.gpg > /dev/null
  echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/opera.gpg] https://deb.opera.com/opera-stable/ stable non-free" | sudo tee /etc/apt/sources.list.d/opera-probe.list > /dev/null
  sudo apt-get update -qq 2>&1 | tail -2; echo "opera-stable opera-stable/add-deb-source boolean false" | sudo debconf-set-selections
  sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq brave-browser vivaldi-stable opera-stable openbox xvfb dbus-x11 2>&1 | tail -1
  cargo build -q -p viareto-cli && cargo build -q -p viareto-system --example open || exit 1
  google-chrome --version; microsoft-edge --version; brave-browser --version; vivaldi --version; mkdir -p ~/.config/google-chrome; touch "$HOME/.config/google-chrome/First Run"; ONLY=google-chrome EXTRA=--no-sandbox timeout 1500 xvfb-run -a -s "-screen 0 1400x1000x24 -noreset" dbus-run-session -- sh -c "openbox & sleep 1; node probe/appwin.mjs"
fi
exit 0
