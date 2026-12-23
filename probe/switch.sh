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
asked() { echo "    asked: $(grep -a -o 'GET [^ ]*html[^ ]*' site.log | cut -c5- | tr '\n' ' ')"; }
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

new() { local all; all=$(grep -a -o 'GET [^ ]*html[^ ]*' site.log | cut -c5- | tr '\n' ' '); echo "    asked: ${all#"$BEFORE"}"; BEFORE=$all; }
BEFORE=; new
for pair in "Google Chrome|$HOME/Library/Application Support/Google/Chrome" "Microsoft Edge|$HOME/Library/Application Support/Microsoft Edge"; do
  browser=${pair%%|*}; data=${pair##*|}; app="/Applications/$browser.app"; ID=eohnidfnjpkphilpeohbfaccngcklkmp
  echo "== $browser"; python3 - "$data/Local State" <<'P'
import json,sys
s=json.load(open(sys.argv[1])); print('   app_shims', json.dumps(s.get('app_shims'))[:600]); print('   last', s.get('profile',{}).get('last_used'), list(s.get('profile',{}).get('info_cache',{})))
P
  ls "$data/Default/Web Applications/Manifest Resources"
  K=--app-launch-url-for-shortcuts-menu-item; R="$A/app/room7.html"
  for state in running closed; do
    stop() { [ $state = closed ] && { pkill -x "$browser"; pkill -f app_mode_loader; sleep 4; }; }
    stop; echo "  $state: the browser with a profile"; limit 30 /usr/bin/open -n -a "$app" --args --profile-directory=Default --app-id=$ID "$K=$R?profile-$state"; echo "    exit $?"; sleep 9; titles "$browser" app_mode_loader; new; front
    stop; echo "  $state: the browser without a profile"; limit 30 /usr/bin/open -n -a "$app" --args --app-id=$ID "$K=$R?none-$state"; echo "    exit $?"; sleep 9; titles "$browser" app_mode_loader; new
    stop; echo "  $state: outside of the app"; limit 30 /usr/bin/open -n -a "$app" --args --app-id=$ID "$K=$A/other.html?$state"; echo "    exit $?"; sleep 9; new
    stop; echo "  $state: the shim with the switch"; limit 30 /usr/bin/open -n -a "$HOME/Applications/${browser##* } Apps.localized/Test Chat.app" --args "$K=$R?shim-$state"; echo "    exit $?"; sleep 9; new
  done
  screencapture -x "pics/${browser##* }-switch.png"; pkill -x "$browser"; pkill -f app_mode_loader; sleep 3
done
exit 0
