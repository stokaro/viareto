#!/bin/bash
# Installs browsers one after another, starts each, and says its identity, its version and where it keeps its profiles.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics t; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }; sw_vers -productVersion
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1; SUP="$HOME/Library/Application Support"
lists() { find "$SUP" "$HOME/Library/Containers" -maxdepth 7 \( -name 'Local State' -o -name profiles.ini \) 2>/dev/null | sort; }
lists > t/before.txt
one() {
  local cask=$1; ls -d /Applications/*.app "$HOME/Applications"/*.app 2>/dev/null | sort > t/apps0.txt
  lim 420 brew install --cask -q "$cask" > t/$cask.txt 2>&1 || { echo "$cask | not installed: $(grep -v '^$' t/$cask.txt | tail -1 | cut -c1-120)"; return; }
  ls -d /Applications/*.app "$HOME/Applications"/*.app 2>/dev/null | sort > t/apps1.txt; local app; app=$(comm -13 t/apps0.txt t/apps1.txt | head -1); [ -n "$app" ] || { echo "$cask | no new app"; return; }
  sudo xattr -dr com.apple.quarantine "$app" 2>/dev/null; local info="$app/Contents/Info"; local id version; id=$(defaults read "$info" CFBundleIdentifier 2>/dev/null); version=$(defaults read "$info" CFBundleShortVersionString 2>/dev/null)
  local web; web=$(plutil -extract CFBundleURLTypes json -o - "$info.plist" 2>/dev/null | grep -c '"https"')
  lists > t/l0.txt; lim 20 open -g -a "$app" 2>/dev/null; for i in 1 2 3 4 5 6 7 8 9 10 11 12; do sleep 2; lists > t/l1.txt; cmp -s t/l0.txt t/l1.txt || break; done; sleep 2; lists > t/l1.txt
  echo "$cask | $id | $version | https:$web | $(comm -13 t/l0.txt t/l1.txt | sed "s|$HOME/||" | tr '\n' ';') | $(basename "$app")"
  screencapture -x "pics/$cask.png" 2>/dev/null; pkill -f "$app/" ; sleep 1; pkill -9 -f "$app/"; brew uninstall --cask -q --force "$cask" > /dev/null 2>&1
}
for c in $CASKS; do one $c; done; exit 0
