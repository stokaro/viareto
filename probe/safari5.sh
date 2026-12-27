#!/bin/bash
# The prototype in the cases that matter.
sw_vers -productVersion; mkdir -p pics; swiftc -O probe/saf.swift -o saf 2>&1 | grep error; swiftc -O probe/sprof.swift -o sprof 2>&1 | grep error
pic() { screencapture -x pics/$1.png; }
python3 - <<'PY' &
import http.server,time
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if 'icon' not in self.path: open('hits.txt','a').write(f"{self.path} {self.headers.get('Cookie','no cookie')}\n")
        self.send_response(200); self.send_header('Content-Type','text/html'); (None if 'who=' in str(self.headers.get('Cookie')) or 'icon' in self.path else self.send_header('Set-Cookie','who='+self.path.strip('/').split('/')[0]+'; Max-Age=99999; Path=/')); self.end_headers(); self.wfile.write(b'<title>'+self.path.encode()+b'</title><p>'+self.path.encode())
    def log_message(self,*a): pass
http.server.ThreadingHTTPServer(('127.0.0.1',8123),H).serve_forever()
PY
W=http://127.0.0.1:8123
hits() { sed 's/^/  hit /' hits.txt 2>/dev/null; : > hits.txt; }
try() { echo "-- $*"; ./sprof open "$@"; sleep 1; hits; }
quit() { osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "q" using command down'; for i in 1 2 3 4 5 6 7 8 9 10; do pgrep -x Safari > /dev/null || break; sleep 1; done; pgrep -x Safari > /dev/null && echo "  still runs"; }
open -a Safari $W/start; sleep 10; hits; 
osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "," using command down'; sleep 4
./saf press Profiles; sleep 2; ./saf press StartUsingProfilesButton; sleep 2
./saf set CreateProfileFormNameTextField "Work Ä/ß?"; sleep 1; ./saf press CreateProfileFormCreateProfileButton; sleep 4
osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "w" using command down'; sleep 1
P="Work Ä/ß?"

close() { osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "w" using {command down, shift down}'; }
./sprof open "$P" $W/mark-work system | tail -1; ./sprof open @default $W/mark-home system | tail -1; sleep 1; : > hits.txt; rm -f out.txt
for i in $(seq 1 15); do
  ./sprof open "$P" $W/new-work-$i system >> out.txt; close; ./sprof open @default $W/new-home-$i system >> out.txt; close; ./sprof open @private $W/new-private-$i system >> out.txt; close
  ./sprof tab "$P" $W/tab-work-$i >> out.txt; ./sprof tab Personal $W/tab-home-$i >> out.txt
  ./sprof open "$P" $W/field-work-$i field >> out.txt; close
done; sleep 2
echo "  opened $(grep -c OPENED out.txt), failed $(grep -c FAILED out.txt)"; grep FAILED out.txt | sort | uniq -c
python3 - <<'PY'
import collections
seen=collections.defaultdict(list)
for l in open('hits.txt'):
    path,_,cookie=l.strip().partition(' '); seen[path[1:]].append(cookie)
for way in ('new-work','new-home','new-private','tab-work','tab-home','field-work'):
    got=[seen.get(f'{way}-{i}',[]) for i in range(1,16)]
    print(f"  {way}: loaded once {sum(len(g)==1 for g in got)}, more than once {sum(len(g)>1 for g in got)}, never {sum(not g for g in got)}, marks {dict(collections.Counter(c for g in got for c in g))}")
PY
for w in "open.*new" x; do :; done; grep "OPENED" out.txt | sed 's/.*after \([0-9]*\) ms.*/\1/' | sort -n | awk '{a[NR]=$1} END {print "  ms: median " a[int((NR+1)/2)] ", slowest " a[NR]}'
exit 0
