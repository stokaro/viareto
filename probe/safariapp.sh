#!/bin/bash
# Web apps of Chrome and Edge, empty private windows, and new windows of Edge on a disposable Mac of GitHub Actions.
mkdir -p pics www/app demo
for p in tab new other private; do echo "<title>Page $p</title><h1>$p</h1>" > www/$p.html; done
echo '<!doctype html><title>Chat start</title><link rel="manifest" href="/app/manifest.json"><h1>Chat start</h1>' > www/app/index.html
echo '<!doctype html><title>Chat room 7</title><link rel="manifest" href="/app/manifest.json"><h1>Room 7</h1>' > www/app/room7.html
echo '{"name":"Test Chat","short_name":"Chat","start_url":"/app/index.html","scope":"/app/","display":"standalone","icons":[{"src":"/app/192.png","sizes":"192x192","type":"image/png"},{"src":"/app/512.png","sizes":"512x512","type":"image/png"}]}' > www/app/manifest.json
for n in 192 512; do sips -z $n $n /System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/GenericApplicationIcon.icns -s format png --out www/app/$n.png > /dev/null; done
(cd www && exec python3 -u -m http.server 8000 --bind 127.0.0.1 > ../site.log 2>&1) &
cargo build -q -p viareto-cli || exit 1
CLI=$PWD/target/debug/viareto-cli; export VIARETO_DATA_DIR=$PWD/demo
echo '{"schema_version":1,"links":{"expand":false}}' > demo/settings.json
sw_vers -productVersion
mkdir -p "$HOME/Library/Application Support/Google/Chrome"; touch "$HOME/Library/Application Support/Google/Chrome/First Run"
mkdir -p "$HOME/Library/Application Support/Microsoft Edge"; touch "$HOME/Library/Application Support/Microsoft Edge/First Run"
for app in "Google Chrome" "Microsoft Edge" Firefox; do sudo xattr -dr com.apple.quarantine "/Applications/$app.app"; done
limit() { perl -e 'alarm shift; exec @ARGV' "$@"; }
titles() { for p in "$@"; do pgrep -xq "$p" || continue; limit 20 osascript -e "tell application \"System Events\" to get name of every window of (first process whose name is \"$p\")" 2>&1 | sed "s/^/    $p: /"; done; }
BEFORE=; asked() { local all; all=$(grep -a -o 'GET [^ ]*html[^ ]*' site.log | cut -c5- | tr '\n' ' '); echo "    asked: ${all#"$BEFORE"}"; BEFORE=$all; }
front() { limit 20 osascript -e 'tell application "System Events" to get name of first process whose frontmost is true' 2>&1 | sed 's/^/    in front: /'; }
A=http://localhost:8000

echo "== a web app of Safari"
/usr/bin/open -a Safari "$A/app/index.html"; sleep 12; titles Safari
limit 40 osascript <<'O' 2>&1
tell application "Safari" to activate
delay 2
tell application "System Events" to tell process "Safari"
  set found to "no entry"
  repeat with one in menu items of menu 1 of menu bar item "File" of menu bar 1
    try
      if name of one starts with "Add to Dock" then set found to (name of one) & " " & (enabled of one)
    end try
  end repeat
  log found
  click (first menu item of menu 1 of menu bar item "File" of menu bar 1 whose name starts with "Add to Dock")
  delay 4
  log (name of every button of every sheet of window 1)
end tell
O
screencapture -x pics/safari-sheet.png
limit 30 osascript -e 'tell application "System Events" to tell process "Safari" to click (first button of sheet 1 of window 1 whose name is "Add")' 2>&1
sleep 8; find "$HOME/Applications" -maxdepth 2 -name '*.app' > apps.txt; cat apps.txt; asked
while read -r app; do
  plutil -p "$app/Contents/Info.plist" | grep -i 'identifier\|URL\|http\|Manifest' | head -20
  id=$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist"); name=$(basename "$app" .app)
  printf '{"schema_version":1,"links":{"expand":false},"rules":[{"id":"a","name":"chat","target":{"type":"app","app":"%s"},"matchers":[{"type":"prefix","values":["%s/","http://127.0.0.1:8000/"]}]}]}' "$id" "$A" > demo/settings.json
  $CLI route "$A/app/room7.html"; ps -axo comm | grep -i 'web app' | head -5
  for state in closed running; do
    echo "  $state: a page of the app"; limit 60 $CLI open "$A/app/room7.html?$state"; sleep 8; titles "Web App" "$name"; asked; front
    echo "  $state: another site"; limit 60 $CLI open "http://127.0.0.1:8000/other.html?site-$state"; sleep 5; titles "Web App" "$name" Safari; asked; front
  done
  screencapture -x "pics/safari-app.png"
done < apps.txt
exit 0
