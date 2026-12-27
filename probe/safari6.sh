#!/bin/bash
# The application itself with a real Safari.
[ -n "$GITHUB_ACTIONS" ] || exit 1
sw_vers -productVersion; mkdir -p pics data; cargo xtask bundle > bundle.txt 2>&1 || { tail -20 bundle.txt; exit 1; }; cargo build -q -p viareto-cli || exit 1
swiftc -O probe/saf.swift -o saf 2>&1 | grep error; swiftc -O probe/sprof.swift -o sprof 2>&1 | grep error
APP=$PWD/target/bundle/Viareto.app; BIN=$(ls $APP/Contents/MacOS/* | head -1); CLI=$(ls target/debug/viareto-cli); export VIARETO_DATA_DIR=$PWD/data
python3 - <<'PY' &
import http.server,time
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        mark=str(self.headers.get('Cookie'))
        if 'icon' not in self.path: open('hits.txt','a').write(f"{self.path} {mark}\n")
        self.send_response(200); self.send_header('Content-Type','text/html')
        if 'who=' not in mark and 'icon' not in self.path: self.send_header('Set-Cookie','who='+self.path.strip('/').split('/')[0]+'; Max-Age=99999; Path=/')
        self.end_headers(); self.wfile.write(b'<title>'+self.path.encode()+b'</title><p>'+self.path.encode())
    def log_message(self,*a): pass
http.server.ThreadingHTTPServer(('127.0.0.1',8123),H).serve_forever()
PY
W=http://127.0.0.1:8123; P="Work Ä/ß?"
hits() { sort hits.txt 2>/dev/null | uniq -c | sed 's/^/  hit /'; : > hits.txt; }
front() { open -a Safari; }
key() { osascript -e "tell application \"System Events\" to tell process \"Safari\" to $1"; }
quit() { key 'keystroke "q" using command down'; for i in 1 2 3 4 5 6 7 8 9 10; do pgrep -x Safari > /dev/null || break; sleep 1; done; }
python3 - "$P" <<'PY'
import json,sys
s='com.apple.Safari'; r=lambda i,v,t:{"id":i,"name":i,"matchers":[{"type":"contains","values":[v]}],"target":t}
json.dump({"schema_version":2,"primary":{"type":"browser","browser":s},"links":{"expand":False,"clean":False},"history":{"keep":True},"rules":[
 r("work","/work",{"type":"browser","browser":s,"profile":sys.argv[1]}), r("home","/home",{"type":"browser","browser":s,"profile":"DefaultProfile"}),
 r("quiet","/quiet",{"type":"private","app":s}), r("gone","/gone",{"type":"browser","browser":s,"profile":"Gone"})]}, open('data/settings.json','w'))
json.dump({"welcomed":True}, open('data/memory.json','w'))
PY
open -a Safari $W/start; sleep 10
key 'keystroke "," using command down'; sleep 4; ./saf press Profiles; sleep 2; ./saf press StartUsingProfilesButton; sleep 2
./saf set CreateProfileFormNameTextField "$P"; sleep 1; ./saf press CreateProfileFormCreateProfileButton; sleep 4; key 'keystroke "w" using command down'; sleep 1
./sprof open "$P" $W/mark-w system | tail -1; ./sprof open @default $W/mark-h system | tail -1; hits
echo "== without the wish"; $CLI browsers | grep -i -A4 safari; $CLI browsers --json | python3 -c "import json,sys; print([ (b['name'],b.get('profiles_unknown'),[p['name'] for p in b['profiles']]) for b in json.load(sys.stdin)['browsers'] if 'Safari' in b['name']])"
$CLI open $W/work-early; sleep 4; hits
echo '{}' > data/safari.json
"$BIN" > app.txt 2>&1 & sleep 8; echo "== the note"; cat data/safari.json | tr -d '\n'; echo
link() { open -g -a "$APP" "$1"; sleep 3; }
echo "== ten rounds"; for i in 1 2 3 4 5 6 7 8 9 10; do link $W/work-$i; link $W/home-$i; link $W/quiet-$i; link $W/plain-$i; done; sleep 3; hits; ./saf wins; screencapture -x pics/1.png
echo "== a profile that is gone"; link $W/gone-1; sleep 3; hits
echo "== three links at once"; open -g -a "$APP" $W/work-a $W/home-a $W/quiet-a $W/work-b; sleep 10; hits
echo "== Safari does not run"; quit; link $W/work-cold; sleep 9; hits; quit; link $W/quiet-cold; sleep 9; hits
echo "== German"; quit; open -a Safari --args -AppleLanguages "(de)"; sleep 5; link $W/work-de; link $W/home-de; link $W/quiet-de; sleep 3; hits; cat data/safari.json | tr -d '\n'; echo
echo "== fullscreen"; ./sprof full on; sleep 4; link $W/work-full; link $W/home-full; sleep 4; hits; ./sprof full off; sleep 2
echo "== the command"; $CLI browsers | grep -i -A5 safari; $CLI open $W/work-cli; sleep 4; hits; $CLI doctor 2>&1 | grep -i -B1 -A2 "profil"
osascript -e 'tell application "System Events" to name of first process whose frontmost is true'
echo "== Viareto said"; cat app.txt; $CLI history 2>/dev/null | head -12
exit 0
