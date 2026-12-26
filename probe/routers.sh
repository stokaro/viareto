#!/bin/bash
# The files that the other routers write themselves, read by viareto-cli import. On a disposable machine of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p t pics; cargo build -q -p viareto-cli || exit 1; V=$PWD/target/debug/viareto-cli; export VIARETO_DATA_DIR=$PWD/t/data; export GH_TOKEN
get() { gh release download -R "$1" -p "$2" -D t/get --clobber 2>&1 | tail -1; ls t/get; }
$V browsers | head -20
if [ "$(uname)" = Darwin ]; then
  export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ENV_HINTS=1; brew install --cask -q finicky 2>&1 | tail -2; ls -d /Applications/Finicky.app; defaults read /Applications/Finicky.app/Contents/Info CFBundleShortVersionString
  cat > ~/.finicky.js <<'E'
export default {
  defaultBrowser: "Safari",
  handlers: [
    { match: ["example.com/*", "*.example.org/*"], browser: "Google Chrome" },
    { match: finicky.matchHostnames(["www.apple.com"]), browser: { name: "org.mozilla.firefox", openInBackground: true } },
    { match: (url) => url.host === "a.example", browser: "Firefox" },
  ],
};
E
  echo "== Finicky"; $V import --from finicky --dry-run; echo "exit $?"
  open -a /Applications/Finicky.app; sleep 12; ls -la ~/Library/Application\ Support/Finicky 2>/dev/null; pkill -x Finicky
  get Browsers-software/browsers 'Browsers.dmg' ; ls t/get; f=$(ls t/get/* | head -1); case $f in *.dmg) hdiutil attach -nobrowse -mountpoint /tmp/vol "$f" > /dev/null; sudo ditto /tmp/vol/*.app /Applications/Browsers.app;; *.zip) ditto -xk "$f" t/x; sudo ditto t/x/*.app /Applications/Browsers.app;; *.tar.*) mkdir -p t/x; tar -xf "$f" -C t/x; sudo ditto $(find t/x -name '*.app' -maxdepth 3 | head -1) /Applications/Browsers.app;; esac
  sudo xattr -dr com.apple.quarantine /Applications/Browsers.app; defaults read /Applications/Browsers.app/Contents/Info CFBundleShortVersionString; open -a /Applications/Browsers.app https://example.com/; sleep 15; screencapture -x pics/browsers.png; pkill -x browsers; C=~/Library/Application\ Support/software.Browsers/config.json
else
  sudo apt-get update -qq > /dev/null; sudo apt-get install -y -qq xvfb imagemagick dbus-x11 libxkbcommon-x11-0 > /dev/null 2>&1; get Browsers-software/browsers 'browsers_amd64.deb'; sudo apt-get install -y -qq ./t/get/browsers_amd64.deb > t/apt.log 2>&1 || tail -3 t/apt.log; dpkg -L browsers | grep bin; B=$(command -v browsers); export DISPLAY=:77; (Xvfb :77 -screen 0 1280x900x24 > /dev/null 2>&1 &); sleep 2; (timeout 25 dbus-run-session -- "$B" https://example.com/ > t/b.log 2>&1 &); sleep 15; import -window root pics/browsers.png; sleep 12; tail -5 t/b.log; C=~/.config/software.Browsers/config.json
fi
echo "== Browsers"; ls -la "$(dirname "$C")"; head -c 1500 "$C"; echo; $V import --from browsers --dry-run --json; echo "exit $?"
# Rules in the form of its own window, with the identities that it uses itself.
python3 - "$C" <<'P'
import json,sys,subprocess,os
p=sys.argv[1]; d=json.load(open(p)) if os.path.exists(p) else {}
mac=sys.platform=="darwin"
chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" if mac else "/usr/bin/google-chrome-stable"; fire="/Applications/Firefox.app/Contents/MacOS/firefox" if mac else "firefox"
d["rules"]=[{"source_app":None,"url_pattern":"**.example.com","opener":{"profile":chrome+"#Default","incognito":False}},{"source_app":None,"url_pattern":"example.org/x/*","opener":{"profile":fire+"#","incognito":True}}]
d["default_profile"]={"profile":fire+"#","incognito":False}; d["profile_order"]=[fire+"#",chrome+"#Default"]
os.makedirs(os.path.dirname(p),exist_ok=True); json.dump(d,open(p,"w"))
P
$V import --from browsers --primary --list; echo "exit $?"; for l in https://b.example.com/ https://example.org/x/y https://example.net/; do $V route $l; done; $V browsers | head -8; exit 0
