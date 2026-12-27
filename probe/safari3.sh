#!/bin/bash
# The prototype in the cases that matter.
sw_vers -productVersion; mkdir -p pics; swiftc -O probe/saf.swift -o saf 2>&1 | grep error; swiftc -O probe/sprof.swift -o sprof 2>&1 | grep error
pic() { screencapture -x pics/$1.png; }
python3 - <<'PY' &
import http.server,time
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if 'icon' not in self.path: open('hits.txt','a').write(f"{self.path} {self.headers.get('Cookie','no cookie')}\n")
        self.send_response(200); self.send_header('Content-Type','text/html'); self.send_header('Set-Cookie','who='+self.path.strip('/').split('/')[0]+'; Max-Age=99999; Path=/'); self.end_headers(); self.wfile.write(b'<title>'+self.path.encode()+b'</title><p>'+self.path.encode())
    def log_message(self,*a): pass
http.server.ThreadingHTTPServer(('127.0.0.1',8123),H).serve_forever()
PY
W=http://127.0.0.1:8123
hits() { sed 's/^/  hit /' hits.txt 2>/dev/null; : > hits.txt; }
try() { echo "-- $*"; ./sprof open "$@"; sleep 1; hits; }
quit() { osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "q" using command down'; for i in 1 2 3 4 5 6 7 8 9 10; do pgrep -x Safari > /dev/null || break; sleep 1; done; pgrep -x Safari > /dev/null && echo "  still runs"; }
open -a Safari $W/start; sleep 10; hits; echo "== without profiles"; ./sprof list; try @default $W/none1 field; try @private $W/none2 field
osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "," using command down'; sleep 4
./saf press Profiles; sleep 2; ./saf press StartUsingProfilesButton; sleep 2
./saf set CreateProfileFormNameTextField "Work Ä/ß?"; sleep 1; ./saf press CreateProfileFormCreateProfileButton; sleep 4
osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "w" using command down'; sleep 1
P="Work Ä/ß?"
echo "== with a profile"; ./sprof list; try "$P" $W/a1 field; try "$P" "$W/a2?x=1&y=%20z#part" field; try "$P" $W/a3 system; try @default $W/h1 field; try @private $W/p1 field; try @private $W/p2 system; try "Gone" $W/g field
echo "== a window of the profile"; ./saf wins | head -3; ./saf tree 6 | grep -i "profile\|TabGroup" | sort | uniq -c | head; pic 1-windows
echo "== fullscreen"; ./sprof full on; sleep 4; try "$P" $W/f1 field; pic 2-full; ./sprof full off; sleep 3
echo "== Safari does not run"; quit; try "$P" $W/n1 field; quit; try @private $W/n2 field; quit; sleep 1; try "$P" $W/n3 system
for l in de ru ar ja zh-Hans; do echo "== $l"; quit; open -a Safari --args -AppleLanguages "($l)"; sleep 5; ./sprof list; try "$P" $W/$l field; try @private $W/$l-p field; done; pic 3-last
echo "== many windows"; quit; open -a Safari; sleep 4; for i in 1 2 3 4 5 6 7 8; do ./sprof open @default $W/m$i field | grep -c OPENED | tr -d '\n'; done; echo; hits | wc -l; try "$P" $W/many field
echo "== in a sandbox"; cp sprof boxed; cat > box.plist <<'P2'
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>com.apple.security.app-sandbox</key><true/></dict></plist>
P2
mkdir -p Box.app/Contents/MacOS; cp sprof Box.app/Contents/MacOS/Box; cat > Box.app/Contents/Info.plist <<'P3'
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.box</string><key>CFBundleExecutable</key><string>Box</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
P3
codesign -s - -f --entitlements box.plist Box.app 2>&1 | tail -1; ./Box.app/Contents/MacOS/Box list; ./Box.app/Contents/MacOS/Box open "$P" $W/boxed field; hits
echo "== the list of profiles in the file"; D=~/Library/Containers/com.apple.Safari/Data/Library/Safari; ls $D/Profiles | head -4; sqlite3 -readonly "$D/SafariTabs.db" "select id, type, subtype, title, external_uuid, length(extra_attributes) from bookmarks where subtype > 0 or title like 'Work%' limit 8" 2>&1; sqlite3 -readonly "$D/SafariTabs.db" "select hex(extra_attributes) from bookmarks where title like 'Work%' limit 1" 2>&1 | xxd -r -p > extra.plist; plutil -p extra.plist 2>&1 | head -20
exit 0
