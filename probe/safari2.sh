#!/bin/bash
# Two profiles, then a link into each of them and into a private window.
sw_vers -productVersion; mkdir -p pics; swiftc -O probe/saf.swift -o saf 2>&1 | grep error
pic() { screencapture -x pics/$1.png; }
now() { perl -MTime::HiRes=time -e 'printf "%d\n", time*1000'; }
# Notes each page that is loaded, with the time.
python3 - <<'PY' &
import http.server,time,threading
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if 'favicon' not in self.path and 'apple' not in self.path: open('hits.txt','a').write(f"{int(time.time()*1000)} {self.path} {self.headers.get('Cookie','no cookie')}\n")
        self.send_response(200); self.send_header('Content-Type','text/html'); self.send_header('Set-Cookie','who='+self.path.strip('/').split('/')[0]+'; Max-Age=99999; Path=/'); self.end_headers(); self.wfile.write(b'<title>'+self.path.encode()+b'</title><p>'+self.path.encode())
    def log_message(self,*a): pass
http.server.ThreadingHTTPServer(('127.0.0.1',8123),H).serve_forever()
PY
W=http://127.0.0.1:8123
hits() { cat hits.txt 2>/dev/null | sed 's/^/  hit /'; : > hits.txt; }
open -a Safari $W/start; sleep 10; hits
osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "," using command down'; sleep 4
./saf press Profiles; sleep 2; ./saf press StartUsingProfilesButton; sleep 2
./saf set CreateProfileFormNameTextField "Work Ä"; sleep 1; ./saf press CreateProfileFormCreateProfileButton; sleep 4; pic 1-one
echo "== after one profile"; ./saf tree 7 | grep -v "NS:\|AXToolbar\|AXWebArea" | head -40
osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "w" using command down'; sleep 2
echo "== File menu"; ./saf menu 2 | head -24
echo "== Window menu"; ./saf menu 2,3,4,5,6,7,8,9 | grep -i "newwindow\|profile"
echo "== windows"; ./saf wins
echo "== a window of the profile"
ID=$(./saf menu 2 | grep -o "NewWindow?[^']*" | grep -v "isDefaultProfile=true" | head -1); echo "  id $ID"
T=$(now); ./saf press "$ID"; sleep 3; ./saf wins; pic 2-window
echo "== open -a into the front window"; T=$(now); open -a Safari $W/work1; sleep 6; ./saf wins; hits; echo "  asked at $T"; pic 3-open
echo "== a second link"; open -a Safari $W/work2; sleep 5; ./saf wins; hits; pic 4-second
echo "== the default profile again"; ./saf press "NewWindow?isDefaultProfile=true"; sleep 3; open -a Safari $W/home1; sleep 5; ./saf wins; hits
echo "== private"; ./saf press NewPrivateWindow; sleep 3; ./saf wins; open -a Safari $W/private1; sleep 5; ./saf wins; hits; pic 5-private
echo "== the address field of a new window"; ./saf press "$ID"; sleep 3
osascript -e 'tell application "Safari" to get {name, URL of current tab} of windows' 2>&1 | head -3
osascript -e "tell application \"Safari\" to set URL of current tab of front window to \"$W/script1\"" 2>&1; sleep 5; ./saf wins; hits
echo "== defaults"; defaults read com.apple.Safari 2>&1 | grep -i profile | head; ls -la ~/Library/Containers/com.apple.Safari/Data/Library/Safari 2>&1 | head -30
exit 0
