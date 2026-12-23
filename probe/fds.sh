#!/bin/bash
# Does an app that `open` starts keep the pipes of the caller?
mkdir -p pics; exec > >(tee pics/fds.txt) 2>&1
sw_vers -productVersion
cat > wait.py <<'P'
import subprocess, sys, time
start = time.time()
child = subprocess.Popen(sys.argv[1:], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
child.wait(); print("  open ended after %.1f s" % (time.time() - start), flush=True)
try:
    out, err = child.communicate(timeout=20); print("  the pipes ended after %.1f s" % (time.time() - start), out, err)
except subprocess.TimeoutExpired:
    print("  the pipes are still open after %.1f s" % (time.time() - start))
P
C="/Applications/Google Chrome.app"
echo "== Chrome with arguments"; python3 wait.py /usr/bin/open -n -a "$C" --args --incognito --no-first-run about:blank
P=$(pgrep -x "Google Chrome" | head -1); lsof -a -p $P -d 0,1,2; ps -o pid,ppid,args -p $P | cut -c1-120
pkill -x "Google Chrome"; sleep 3
echo "== Chrome with a link"; python3 wait.py /usr/bin/open -a "$C" http://localhost:1/; P=$(pgrep -x "Google Chrome" | head -1); lsof -a -p $P -d 0,1,2; pkill -x "Google Chrome"; sleep 3
echo "== Firefox with arguments"; python3 wait.py /usr/bin/open -n -a /Applications/Firefox.app --args -private-window about:blank; P=$(pgrep -x firefox | head -1); lsof -a -p $P -d 0,1,2; pkill -x firefox
echo "== Edge with arguments"; python3 wait.py /usr/bin/open -n -a "/Applications/Microsoft Edge.app" --args --inprivate --no-first-run about:blank; P=$(pgrep -x "Microsoft Edge" | head -1); lsof -a -p $P -d 0,1,2; pkill -x "Microsoft Edge"
exit 0
