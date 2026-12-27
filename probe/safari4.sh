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
tab() { echo "-- tab $*"; ./sprof tab "$@"; sleep 1; hits; }
echo "== a tab in the window that is there"; tab "$P" $W/t1; tab Personal $W/t2; tab "$P" $W/t3; tab "" $W/t4
echo "== a private window"; ./sprof open @private $W/q0 field | tail -1; ./saf tree 7 | sed -n '1,45p' | grep -v "NS:" | head -45
echo "== another app is in front"; open -a TextEdit; sleep 3; tab "$P" $W/t5; open -a TextEdit; sleep 2; try "$P" $W/t6 field
osascript -e 'tell application "System Events" to name of first process whose frontmost is true'
echo "== minimized"; ./sprof min; sleep 2; tab "$P" $W/u1; ./sprof min; sleep 2; try "$P" $W/u2 field
echo "== hidden"; osascript -e 'tell application "System Events" to set visible of process "Safari" to false'; sleep 2; tab "$P" $W/v1; osascript -e 'tell application "System Events" to set visible of process "Safari" to false'; sleep 2; try "$P" $W/v2 field
echo "== the settings are open"; osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "," using command down'; sleep 3; try "$P" $W/w1 field; tab "$P" $W/w2; osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "w" using command down'; sleep 1
echo "== a print panel"; ./saf press Print; sleep 4; pic 1-print; try "$P" $W/x1 field; tab "$P" $W/x2; pic 2-after
echo "== no window at all"; ./saf press CloseAllWindows; osascript -e 'tell application "System Events" to key code 53'; sleep 1; osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "w" using {command down, option down}'; sleep 3; ./saf wins; try "$P" $W/y1 field; ./saf wins
echo "== the names of the permission"; E=/System/Library/ExtensionKit/Extensions/SecurityPrivacyExtension.appex/Contents/Resources/Localizable.loctable; plutil -convert xml1 -o l.xml $E; python3 -c "import plistlib; d=plistlib.load(open('l.xml','rb'))['en']; print('  ', d.get('ACCESSIBILITY'), '|', d.get('ALL_FILES'))"
open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"; sleep 8; pic 3-pane
exit 0
