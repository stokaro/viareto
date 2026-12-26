# Two profiles in the browsers whose entries are in WANT, of a disposable GitHub runner, and links that Viareto sends to them.
import functools, glob, http.server, json, os, pathlib, shlex, shutil, sqlite3, subprocess, sys, tempfile, threading, time
assert os.environ.get("GITHUB_ACTIONS")
sys.stdout.reconfigure(encoding="utf-8", errors="replace", line_buffering=True)
OS = {"darwin": "mac", "win32": "win"}.get(sys.platform, "linux")
home = pathlib.Path.home(); work = pathlib.Path("t").resolve(); work.mkdir(exist_ok=True); pathlib.Path("pics").mkdir(exist_ok=True)
CLI = str(pathlib.Path("target/debug/viareto-cli" + (".exe" if OS == "win" else "")).resolve())
os.environ["VIARETO_DATA_DIR"] = str(work / "data")
roots = {"mac": [home / "Library/Application Support"], "win": [pathlib.Path(os.environ.get("LOCALAPPDATA", ".")), pathlib.Path(os.environ.get("APPDATA", "."))],
         "linux": [home / ".config", home / ".mozilla", home / "snap", home / ".var"]}[OS]
hits = []
class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        hits.append(self.path); body = f"<title>{self.path}</title>{self.path}".encode()
        self.send_response(200); self.send_header("Content-Type", "text/html"); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page); port = server.server_port; threading.Thread(target=server.serve_forever, daemon=True).start()
def run(*words, wait=60):
    try:
        p = subprocess.run(words, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=wait); return p.returncode, (p.stdout + p.stderr).strip()
    except subprocess.TimeoutExpired: return -1, "no end"
def browsers(): return json.loads(run(CLI, "browsers", "--json")[1])["browsers"]
def walk(name):
    for root in roots:
        for folder, folders, files in os.walk(root):
            if len(pathlib.Path(folder).parts) - len(root.parts) > 9: folders.clear()
            if name in files: yield pathlib.Path(folder) / name
def visited(page):
    found = []
    for name, table in (("History", "urls"), ("places.sqlite", "moz_places")):
        for file in walk(name):
            with tempfile.TemporaryDirectory() as to:
                try:
                    for tail in ("", "-wal", "-journal"):
                        if os.path.exists(str(file) + tail): shutil.copy(str(file) + tail, os.path.join(to, "x" + tail))
                    db = sqlite3.connect(os.path.join(to, "x")); n = db.execute(f"select count(*) from {table} where url like ?", (f"%/{page}",)).fetchone()[0]; db.close()
                    if n: found.append(str(file.parent))
                except Exception as e: pass
    return found
def programs(b):
    p = b["path"]
    if OS == "mac": return [pathlib.Path(x).name for x in glob.glob(p + "/Contents/MacOS/*")]
    if OS == "win": return [pathlib.Path(p).name]
    return []
def start(b, *words):
    if OS == "mac": subprocess.Popen(["/usr/bin/open", "-n", "-a", b["path"], "--args", *words])
    elif OS == "win": subprocess.Popen([b["path"], *words], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    else:
        line = next(l for l in open(b["path"], encoding="utf-8") if l.startswith("Exec="))[5:]
        subprocess.Popen([w for w in shlex.split(line) if not w.startswith("%")] + list(words), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
def end(b):
    for hard in (False, True):
        if OS == "win": run("taskkill", *(["/F", "/T"] if hard else []), "/IM", programs(b)[0])
        elif OS == "mac":
            for name in programs(b): run("pkill", *(["-9"] if hard else []), "-x", name)
        elif "." in b["id"] and run("flatpak", "kill", b["id"])[0] == 0: pass
        else:
            for name in ("chrome", "msedge", "brave", "vivaldi-bin", "opera", "firefox", "firefox-bin", "chromium", "zen", "floorp", "librewolf", "waterfox", "waterfox-bin", "helium", "firedragon"): run("pkill", *(["-9"] if hard else []), "-x", name)
        time.sleep(6 if not hard else 2)
def shot(name):
    if OS == "mac": run("screencapture", "-x", f"pics/{name}.png")
    elif OS == "linux": run("import", "-window", "root", f"pics/{name}.png")
QUIET = ["--no-first-run", "--no-default-browser-check"]
def names(b): return {p["id"]: p["name"] for p in b.get("profiles", [])}
for b in browsers():
    print(f"- {b['name']} | {b['id']} | {b.get('family')} | {b['path']} | {b.get('entry')} | {names(b)}")
b = next(b for b in browsers() if "palemoon" in b["path"].lower() or b["id"] == "org.mozilla.pale moon"); print(b["name"], b["id"], b["path"])
def say(title, words, page):
    code, said = run(CLI, "open", "--app", b["id"], *words, f"http://localhost:{port}/{page}"); time.sleep(12)
    print(f"  {title}: exit {code}; {said.splitlines()[:2]}; the page came {hits.count('/' + page)} time(s); history: {[os.path.basename(f) for f in visited(page)]}")
def plain(title, page, *words):
    if OS == "win": p = subprocess.run([b["path"], *words, f"http://localhost:{port}/{page}"], timeout=60) if title != "closed" else None; code = p.returncode if p else "-"
    else: code = "-"
    time.sleep(10); print(f"  by itself, {title} {words}: exit {code}; the page came {hits.count('/' + page)} time(s); history: {[os.path.basename(f) for f in visited(page)]}")
start(b, "about:blank"); time.sleep(16); end(b); start(b, "-CreateProfile", "Work"); time.sleep(8); end(b)
say("closed", [], "p1"); say("running", [], "p2"); say("running, a new window", ["--new-window"], "p3"); say("running again", [], "p4")
for n, words in enumerate(([], ["-new-tab"], ["-new-window"], ["-private"], ["-private-window"], ["-P", "Work"])): plain("running", f"q{n}", *words); shot(f"pale-{n}")
end(b); print("== the end")
