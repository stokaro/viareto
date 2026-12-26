#!/bin/bash
# What a browser that has never run does with its first link, without Viareto, on a disposable machine of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1; mkdir -p pics
sudo xattr -dr com.apple.quarantine "/Applications/Microsoft Edge.app" 2>/dev/null
cat > probe/serve.py <<'PY'
import http.server, time
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        print("  request", time.strftime("%H:%M:%S"), self.path, "Edge" if "Edg/" in self.headers.get("user-agent", "") else "other", flush=True)
        self.send_response(200); self.send_header("content-type", "text/html"); self.end_headers(); self.wfile.write(b"<title>control</title>control")
    def log_message(self, *a): pass
http.server.ThreadingHTTPServer(("127.0.0.1", 8123), H).serve_forever()
PY
python3 probe/serve.py > served.txt 2>&1 & 
sleep 2; ls -d ~/Library/Application\ Support/Microsoft\ Edge 2>&1 | tail -1
for n in first second third; do
  echo "== $n $(date +%H:%M:%S)"; open -a "/Applications/Microsoft Edge.app" "http://localhost:8123/$n"
  for i in $(seq 1 45); do grep -q "/$n " served.txt && break; sleep 1; done; echo "  waited $i s"; screencapture -x pics/$n.png
done
echo "== served"; cat served.txt; exit 0
