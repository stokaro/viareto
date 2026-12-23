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
echo "== web apps"
P='[{"url":"http://localhost:8000/app/index.html","default_launch_container":"window","create_desktop_shortcut":true}]'
sudo mkdir -p "/Library/Managed Preferences"
for id in com.google.Chrome com.microsoft.Edge; do
  python3 -c 'import json,plistlib,sys; plistlib.dump({"WebAppInstallForceList": json.loads(sys.argv[1])}, open("policy.plist","wb"))' "$P"
  sudo cp policy.plist "/Library/Managed Preferences/$id.plist"
done
sudo killall cfprefsd; sleep 2
# Without `open`: the browsers are my own test programs here.
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --no-first-run about:blank > /dev/null 2>&1 &
"/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" --no-first-run about:blank > /dev/null 2>&1 &
sleep 40; asked
find "$HOME/Applications" -maxdepth 3 -name '*.app' | while read -r app; do echo "  $app"; plutil -p "$app/Contents/Info.plist" | grep -i 'identifier\|CrApp\|CFBundleURL\|http' ; done
find "$HOME/Applications" -maxdepth 3 -name '*Chat*.app' > apps.txt
while read -r app; do
  id=$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist"); echo "== $app $id"
  case $id in *edge*|*Edge*) browser="Microsoft Edge";; *) browser="Google Chrome";; esac
  printf '{"schema_version":1,"links":{"expand":false},"rules":[{"id":"a","name":"chat","target":{"type":"app","app":"%s"},"matchers":[{"type":"prefix","values":["%s/","http://127.0.0.1:8000/"]}]}]}' "$id" "$A" > demo/settings.json
  $CLI route "$A/app/room7.html"
  for state in "running" "closed"; do
    [ $state = closed ] && { pkill -x "$browser"; pkill -f app_mode_loader; sleep 4; }
    echo "  $state: a page of the app"; limit 60 $CLI open "$A/app/room7.html?$state"; sleep 10; titles "$browser" app_mode_loader; asked; front
    echo "  $state: behind another window"; open -a TextEdit; sleep 3; limit 60 $CLI open --background "$A/app/room7.html?behind-$state"; sleep 6; asked; front
    [ $state = closed ] && { pkill -x "$browser"; pkill -f app_mode_loader; sleep 4; }
    echo "  $state: two at once"; limit 60 $CLI open "$A/app/room7.html?two-$state" "$A/app/room7.html?three-$state"; sleep 10; titles "$browser" app_mode_loader; asked
    echo "  $state: outside of the app"; limit 60 $CLI open "$A/other.html?$state"; sleep 5; titles "$browser" app_mode_loader; asked
    echo "  $state: another site"; limit 60 $CLI open "http://127.0.0.1:8000/other.html?site-$state"; sleep 5; titles "$browser" app_mode_loader; asked
    echo "  $state: start"; limit 60 $CLI start --app "$id"; sleep 5; titles "$browser" app_mode_loader; asked
  done
  screencapture -x "pics/$browser-app.png"
done < apps.txt
exit 0
