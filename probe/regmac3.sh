#!/bin/bash
# Browsers whose casks do not install: from the vendor's own files, on a disposable Mac of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics t; cargo build -q -p viareto-cli || exit 1
lists() { find "$HOME/Library/Application Support" -maxdepth 7 \( -name 'Local State' -o -name profiles.ini \) 2>/dev/null | sort; }
get() { curl -fsSL -o t/x.$2 "$1" || { echo "$1 | no download"; return; }; rm -rf t/x; mkdir t/x
  if [ $2 = dmg ]; then yes | hdiutil attach -nobrowse -mountpoint /tmp/vol t/x.dmg > /dev/null 2>&1; app=$(ls -d /tmp/vol/*.app | head -1); sudo ditto "$app" "/Applications/$(basename "$app")"; hdiutil detach /tmp/vol > /dev/null 2>&1; else ditto -xk t/x.zip t/x; app=$(ls -d t/x/*.app | head -1); sudo ditto "$app" "/Applications/$(basename "$app")"; fi
  local a="/Applications/$(basename "$app")"; sudo xattr -dr com.apple.quarantine "$a"; local i="$a/Contents/Info"
  lists > t/l0.txt; open -g -a "$a"; for n in $(seq 1 25); do sleep 2; lists > t/l1.txt; cmp -s t/l0.txt t/l1.txt || break; done; sleep 2; lists > t/l1.txt
  echo "$(basename "$app") | $(defaults read "$i" CFBundleIdentifier) | $(defaults read "$i" CFBundleShortVersionString) | CrProductDirName: $(defaults read "$i" CrProductDirName 2>/dev/null) | $(comm -13 t/l0.txt t/l1.txt | sed "s|$HOME/||" | tr '\n' ';')"; screencapture -x "pics/$(basename "$app" .app | tr -d ' ').png"; pkill -f "$a/"; sleep 2; pkill -9 -f "$a/"; }
get https://downloads.vivaldi.com/snapshot/Vivaldi.8.4.4255.6.universal.dmg dmg
get https://download.cdn.yandex.net/browser/update/26_12_1_2531_125327_m_s_r/yandex.dmg dmg
get https://releases.diabrowser.com/release/Dia-1.63.0-94068.zip zip
get https://releases.arc.net/release/Arc-1.178.2-93916.zip zip
sleep 5; WANT="vivaldi-snapshot yandex dia arc" python3 probe/regprof.py; exit 0
