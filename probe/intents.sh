#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }; sw_vers -productVersion; xcodebuild -version; ls -d /Applications/Xcode*; echo "variant $VARIANT"
n=0; shot() { n=$((n+1)); lim 20 screencapture -x pics/$(printf %02d $n)-$1.png; }
cargo xtask bundle > pics/bundle.log 2>&1 || { tail -30 pics/bundle.log; exit 1; }
mkdir -p int; cp probe/intents.Try.swift int/Try.swift; cp probe/intents.protocols.json int/protocols.json; cp probe/intents.build.sh int/build.sh
cat > box.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>com.apple.security.app-sandbox</key><true/>
<key>com.apple.security.temporary-exception.files.home-relative-path.read-write</key><array><string>/Library/Application Support/Viareto/</string></array>
</dict></plist>
P
cat > net.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>com.apple.security.app-sandbox</key><true/>
<key>com.apple.security.network.client</key><true/>
<key>com.apple.security.temporary-exception.files.home-relative-path.read-write</key><array><string>/Library/Application Support/Viareto/</string></array>
</dict></plist>
P
case $VARIANT in none) R=none;; box) R=$PWD/box.plist;; net) R=$PWD/net.plist;; esac
bash int/build.sh $PWD/ViaretoShortcuts.appex $R 2>&1 | tail -12 || exit 1
APP=/Applications/Viareto.app; ditto target/bundle/Viareto.app $APP; mkdir -p $APP/Contents/Extensions; ditto ViaretoShortcuts.appex $APP/Contents/Extensions/ViaretoShortcuts.appex
codesign --force --sign - $APP; codesign --verify --deep --strict -v $APP 2>&1 | tail -3
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D/run"; echo '{"welcomed":true}' > "$D/memory.json"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
"$register" -f $APP; open -g $APP; sleep 6; ls "$D" "$D/run"
"$register" -dump | grep -B2 -A12 'viareto.shortcuts' | head -40; pluginkit -m -v -A 2>/dev/null | grep -i viareto
cat > serve.py <<'P'
import os, socket, sys
p = os.path.expanduser("~/Library/Application Support/Viareto/run/try.sock")
s = socket.socket(socket.AF_UNIX); s.bind(p); s.listen(5)
while True:
    c, _ = s.accept(); print("got", c.recv(1000), flush=True); c.sendall(b"Safari from the socket"); c.close()
P
python3 serve.py > served.txt 2>&1 & V=$!
sudo log stream --style compact --predicate 'eventMessage CONTAINS[c] "viareto" AND NOT process == "kernel"' > pics/system.log 2>&1 & L=$!
open "shortcuts://create-shortcut"; sleep 12; shot create
lim 30 osascript -e 'tell application "System Events" to tell process "Shortcuts" to get {role, description, value} of every text field of entire contents of window 1' 2>&1 | cut -c1-600
lim 20 osascript -e 'tell application "System Events" to tell process "Shortcuts" to set frontmost to true' -e 'delay 1' -e 'tell application "System Events" to keystroke "f" using {command down}'; sleep 2; shot find
lim 20 osascript -e 'tell application "System Events" to keystroke "Viareto"'; sleep 5; shot search
lim 20 osascript -e 'tell application "System Events" to keystroke return'; sleep 3; shot added
lim 20 osascript -e 'tell application "Shortcuts" to quit'; sleep 5
cat > look.py <<'P'
import os, plistlib, sqlite3, pprint
c = sqlite3.connect(os.path.expanduser("~/Library/Shortcuts/Shortcuts.sqlite"), timeout=20)
print(list(c.execute("select Z_PK, ZNAME, ZACTIONCOUNT from ZSHORTCUT")))
for r in c.execute("select ZDATA from ZSHORTCUTACTIONS"): pprint.pprint(plistlib.loads(r[0]) if r[0] else None)
P
python3 look.py; shortcuts list
NAME=$(shortcuts list | head -1); lim 40 shortcuts run "$NAME" --output-path out.txt; echo "exit $?"; cat out.txt; echo; cat served.txt; shot ran
echo "== the settings of Focus"; open "x-apple.systempreferences:com.apple.Focus-Settings.extension"; sleep 8; shot focus
kill $V $L; python3 - <<'P'
import subprocess
P
grep -v 'xpc:conn' pics/system.log | grep -i 'shortcuts\|intent\|extension' | cut -c1-300 | head -60
true
