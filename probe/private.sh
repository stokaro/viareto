#!/bin/bash
# Private and new windows of real browsers on a disposable Mac of GitHub Actions.
mkdir -p pics www demo
for p in private-1 private-2 tab new; do echo "<title>Page $p</title><h1>$p</h1>" > www/$p.html; done
(cd www && exec python3 -m http.server 8000 --bind 127.0.0.1 >/dev/null 2>&1) &
cargo build -q -p viareto-cli || exit 1
CLI=$PWD/target/debug/viareto-cli; export VIARETO_DATA_DIR=$PWD/demo
$CLI browsers --json > pics/browsers.json
python3 -c 'import json; [print(b["id"], b.get("family"), b.get("path")) for b in json.load(open("pics/browsers.json"))["browsers"]]'
mkdir -p "$HOME/Library/Application Support/Google/Chrome"; touch "$HOME/Library/Application Support/Google/Chrome/First Run"
mkdir -p "$HOME/Library/Application Support/Microsoft Edge"; touch "$HOME/Library/Application Support/Microsoft Edge/First Run"
limit() { perl -e 'alarm shift; exec @ARGV' "$@"; }
sw_vers -productVersion
for app in "Google Chrome" "Microsoft Edge" Firefox; do echo "$app: $(xattr "/Applications/$app.app" | tr '\n' ' ')"; done
# The question of the system at the first start of an app from the web.
limit 25 /usr/bin/open -n -a "/Applications/Google Chrome.app" --args --incognito about:blank & sleep 12; screencapture -x pics/first.png; wait $!; echo "open ended with $?"
pkill -x "Google Chrome"; pkill -x CoreServicesUIAgent; sleep 2
for app in "Google Chrome" "Microsoft Edge" Firefox; do sudo xattr -dr com.apple.quarantine "/Applications/$app.app"; done
list() {
  if [ "$1" = Firefox ]; then
    limit 20 osascript -e 'tell application "System Events" to get name of every window of (first process whose name is "firefox")' 2>&1
  else
    limit 20 osascript -e "tell application \"$1\"" -e 'set found to {}' -e 'repeat with w in windows' -e 'set end of found to (mode of w) & ": " & (title of every tab of w as text)' -e 'end repeat' -e 'return found' -e 'end tell' 2>&1
  fi | sed 's/^/    /'
}
A=http://localhost:8000
check() {
  local id=$1 name=$2 process=$3
  echo "=== $name"
  printf '{"schema_version":1,"links":{"expand":false},"primary":{"type":"browser","browser":"%s"},"rules":[{"id":"a","name":"p","target":{"type":"private","app":"%s"},"matchers":[{"type":"prefix","values":["%s/private"]}]},{"id":"b","name":"n","new_window":true,"target":{"type":"browser","browser":"%s"},"matchers":[{"type":"prefix","values":["%s/new"]}]},{"id":"c","name":"t","target":{"type":"browser","browser":"%s"},"matchers":[{"type":"prefix","values":["%s/"]}]}]}' $id $id $A $id $A $id $A > demo/settings.json
  for step in private-1:20 tab:8 new:8 private-2:8; do
    page=${step%%:*}; echo "  $page"
    limit 60 $CLI open $A/$page.html; echo "    exit $?"; sleep ${step##*:}; list "$name"
    screencapture -x "pics/$process-$page.png"
  done
  echo "  start, while it runs"; limit 60 $CLI start; sleep 4; list "$name"
  pkill -x "$process"; sleep 4
}
check com.google.Chrome "Google Chrome" "Google Chrome"
check com.microsoft.edgemac "Microsoft Edge" "Microsoft Edge"
check org.mozilla.firefox Firefox firefox
kill %1
exit 0
