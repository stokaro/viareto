#!/usr/bin/env python3
"""Goes through the ledger with the packaged application. Runs on a disposable machine only."""
import functools, http.server, urllib.error, urllib.request, json, os, pathlib, platform, shutil, subprocess, sys, threading, time

assert os.environ.get("GITHUB_ACTIONS"), "only on a runner"
HOME = pathlib.Path.home()
D = HOME / "Library/Application Support/Viareto"
ROOT = os.getcwd()
P = (pathlib.Path("pics")).resolve(); P.mkdir(exist_ok=True); D.mkdir(parents=True, exist_ok=True)
APP = "/Applications/Viareto.app"
CLI = str(pathlib.Path("target/debug/viareto-cli").resolve())
OS = int(platform.mac_ver()[0].split(".")[0])
CHROME, FIREFOX, SAFARI, EDGE = "com.google.Chrome", "org.mozilla.firefox", "com.apple.Safari", "com.microsoft.edgemac"
results = []

def sh(*a, **k):
    r = subprocess.run(a, capture_output=True, text=True, **k)
    return (r.stdout + r.stderr).strip()
def osa(text): return sh("osascript", "-e", text)
def ev(text): return osa('tell application "System Events" to ' + text)
def ui(text): return osa('tell application "System Events" to tell process "Viareto" to ' + text)
def jxa(text): return sh("osascript", "-l", "JavaScript", "-e", text)
def shot(name): sh("/usr/sbin/screencapture", "-x", str(P / f"{name}.png"))
def key(code, using=""): ev(f"key code {code}" + (f" using {{{using}}}" if using else ""))
def ok(record, what, passed, seen=""):
    results.append((record, bool(passed)))
    print(f"{'ok  ' if passed else 'FAIL'} {record}: {what}" + ("" if passed else f"   -- {str(seen)[:600]}"), flush=True)
def part(name): print(f"== {name}", flush=True)
def browser(i, profile=None):
    t = {"type": "browser", "browser": i}
    if profile: t["profile"] = profile
    return t
def private(i): return {"type": "private", "app": i}
def write(**over):
    s = {"schema_version": 1, "primary": browser(SAFARI), "history": {"keep": True},
         "links": {"expand": False}, "picker": {"skip_when_locked": False}, "alternative_key": "shift"}
    s.update(over); (D / "settings.json").write_text(json.dumps(s))
def saved(): return json.loads((D / "settings.json").read_text())
def history():
    try: return json.loads((D / "history.json").read_text())["links"]
    except Exception: return []
def clear(): (D / "history.json").write_text('{"links": []}')
def wait(test, limit=20):
    end = time.time() + limit
    while time.time() < end:
        r = test()
        if r: return r
        time.sleep(0.3)
    return test()
def links(count, limit=20):
    h = wait(lambda: len(history()) >= count and history(), limit) or history()
    return [(x["link"], x["name"]) for x in reversed(h)]
def click(*urls, count=None):
    """Opens links from an app of its own, as a user does, and returns where they went."""
    clear()
    for u in urls: sh("open", "-a", "/tmp/Sender.app", "--args", u) if False else sh("/tmp/Sender.app/Contents/MacOS/sender", u)
    got = links(len(urls) if count is None else count); time.sleep(0.5)
    return got
def front(): return ev("get name of first process whose frontmost is true")
def windows(app): return osa(f'tell application "System Events" to tell process "{app}" to get name of every window')
def count(app): 
    n = osa(f'tell application "System Events" to tell process "{app}" to get count of windows'); return int(n) if n.isdigit() else -1
def press_at(x, y):
    jxa(f'ObjC.import("CoreGraphics"); [5,1,2].forEach(function(t){{var e=$.CGEventCreateMouseEvent($(),t,$.CGPointMake({x},{y}),0); $.CGEventPost(0,e); delay(0.15)}})')
def middle(what):
    """The middle of something on the screen, or None."""
    p, z = ui(f"get position of {what}"), ui(f"get size of {what}")
    try: (a, b), (c, d) = [int(v) for v in p.split(",")], [int(v) for v in z.split(",")]
    except ValueError: return None
    return a + c // 2, b + d // 2
ICON = "menu bar item 1 of menu bar 2"
def menu_open():
    at = middle(ICON)
    if not at: print("  there is no icon to click"); return False
    press_at(*at); time.sleep(1.5); return True
def menu_items(): return ui(f"get name of menu items of menu 1 of {ICON}")
def menu_click(name):
    if not menu_open(): return
    item = f'menu item "{name}" of menu 1 of {ICON}'; at = middle(item)
    if name.startswith("Start "): ui("click " + item)
    elif at: press_at(*at)
    else: print(f"  the menu has no {name}: {menu_items()}"); shot(f"menu-failed-{len(results)}"); escape()
    time.sleep(1.5)
def escape(): key(53); time.sleep(0.7)
def texts(window=None):
    which = f'window "{window}"' if window else "window 1"
    return osa(f'''
tell application "System Events" to tell process "Viareto"
  set found to entire contents of {which}
  set out to ""
  repeat with one in found
    set e to contents of one
    set r to "?"
    set n to ""
    set d to ""
    set v to ""
    try
      set r to role of e
    end try
    try
      set n to name of e as text
    end try
    try
      set d to description of e as text
    end try
    try
      set v to value of e as text
    end try
    set out to out & r & "|" & n & "|" & d & "|" & v & linefeed
  end repeat
  return out
end tell''')
PICKER = "Choose a browser for the link"
def picker(): return PICKER in windows("Viareto")
def close(name):
    ui(f'click (first button of window "{name}" whose subrole is "AXCloseButton")'); time.sleep(1)
    if name in windows("Viareto"): print(f"  {name} is still open:", windows("Viareto"))
def quit_app():
    osa('tell application id "com.stokaro.viareto" to quit'); wait(lambda: not sh("pgrep", "-x", "viareto"), 8)
def start(): sh("open", APP); time.sleep(4)

# ---------------------------------------------------------------- preparation
print(sh("sw_vers"))
for a in ["Google Chrome", "Firefox", "Microsoft Edge"]: sh("sudo", "xattr", "-dr", "com.apple.quarantine", f"/Applications/{a}.app")
sh("ditto", "target/bundle/Viareto.app", APP)
LS = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
sh(LS, "-f", APP)
# An app that opens a link the way an app does, and stand-ins for two apps of services.
pathlib.Path("/tmp/Sender.app/Contents/MacOS").mkdir(parents=True, exist_ok=True)
pathlib.Path("/tmp/sender.m").write_text('''#import <AppKit/AppKit.h>
int main(int c, char **v) { @autoreleasepool { [NSApplication sharedApplication];
for (int i = 1; i < c; i++) [[NSWorkspace sharedWorkspace] openURL:[NSURL URLWithString:@(v[i])]];
[[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:1.5]]; } }''')
print(sh("clang", "-framework", "AppKit", "-o", "/tmp/Sender.app/Contents/MacOS/sender", "/tmp/sender.m"))
pathlib.Path("/tmp/Sender.app/Contents/Info.plist").write_text('<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.sender</string><key>CFBundleName</key><string>Sender</string><key>CFBundleExecutable</key><string>sender</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/></dict></plist>')
sh("codesign", "--force", "--sign", "-", "/tmp/Sender.app")
def stand_in(name, bundle, scheme):
    log = f"/tmp/{name}.log"
    pathlib.Path(f"/tmp/{name}.applescript").write_text(f'on open location u\ndo shell script "echo " & quoted form of u & " >> {log}"\nend open location\non run\nend run\n')
    app = f"/Applications/{name}.app"; sh("osacompile", "-s", "-o", app, f"/tmp/{name}.applescript")
    p = app + "/Contents/Info.plist"
    sh("plutil", "-replace", "CFBundleIdentifier", "-string", bundle, p)
    sh("plutil", "-insert", "CFBundleURLTypes", "-json", json.dumps([{"CFBundleURLName": name, "CFBundleURLSchemes": [scheme]}]), p)
    sh("codesign", "--force", "--sign", "-", app); sh(LS, "-f", app)
    return lambda: pathlib.Path(log).read_text().split() if os.path.exists(log) else []
zoom = stand_in("zoom.us", "us.zoom.xos", "zoommtg")
write(); (D / "memory.json").write_text('{"welcomed":true}')
start()
print("  icon:", middle(ICON)); menu_open(); shot("00-menu"); print("  item:", middle(f'menu item 1 of menu 1 of {ICON}')); escape()
x, y = (570, 364) if OS == 15 else (512, 373)
def agrees():
    menu_click("Make Viareto the Default Browser…"); time.sleep(4); shot("00-question")
    press_at(x, y); time.sleep(4); return json.loads(sh(CLI, "default-browser", "--json"))["is_viareto"]
menu_click("Make Viareto the Default Browser…"); time.sleep(4); shot("00-refuse"); press_at(*((452, 364) if OS == 15 else (512, 407))); time.sleep(5)
menu_open(); items = menu_items(); shot("00-refused"); escape(); ok("routing.default-browser", "after a refusal the warning stays and there is no message", "Make Viareto the Default" in items and "Message" not in items, items)
for attempt in range(1, 4):
    if agrees(): print("  attempt", attempt); break
state = json.loads(sh(CLI, "default-browser", "--json")); print("default:", state["is_viareto"]); ok("routing.default-browser", "the user agrees", state["is_viareto"], state)
menu_open(); ok("routing.default-browser", "no message after it", "Message" not in menu_items(), menu_items()); escape()
sh("open", "-g", "-a", "Google Chrome", "--args", "--no-first-run", "--no-default-browser-check", "--disable-features=MediaRouter", "about:blank"); time.sleep(8)
sh("open", "-n", "-g", "-a", "Google Chrome", "--args", "--profile-directory=Profile 1", "--disable-features=MediaRouter", "about:blank"); time.sleep(6)
sh("open", "-g", "-a", "Firefox"); time.sleep(8)

class Hop(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(302 if self.path.startswith("/s") else 200)
        if self.path.startswith("/s"): self.send_header("Location", "https://example.com/expanded?utm_medium=x")
        self.end_headers(); self.wfile.write(b"page")
    def log_message(self, *a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", 8123), Hop).serve_forever, daemon=True).start()

E = "https://example.com/"
def expect(record, what, got, want): ok(record, what, got == want, f"{got} instead of {want}")


def pb(text): subprocess.run(["pbcopy"], input=text, text=True)
def typed(text): osa(f'tell application "System Events" to keystroke {json.dumps(text, ensure_ascii=False)}'); time.sleep(0.4)
def find(role, name, window=1, nth=1, app="Viareto"):
    """The middle of the control with this role, whose name, description or value is `name`."""
    r = osa(f'''
tell application "System Events" to tell process "{app}"
  set found to entire contents of window {window}
  set n to 0
  repeat with one in found
    set e to contents of one
    set hit to false
    try
      if role of e is "{role}" then
        try
          if (name of e as text) is {json.dumps(name, ensure_ascii=False)} then set hit to true
        end try
        try
          if (description of e as text) is {json.dumps(name, ensure_ascii=False)} then set hit to true
        end try
      end if
    end try
    if hit then
      set n to n + 1
      if n is {nth} then
        set p to position of e
        set z to size of e
        return ((item 1 of p) + (item 1 of z) div 2 as text) & "," & ((item 2 of p) + (item 2 of z) div 2 as text)
      end if
    end if
  end repeat
  return "none"
end tell''')
    try: a, b = r.split(","); return int(a), int(b)
    except ValueError: print(f"  no {role} {name}: {r}"); return None
def right(x, y):
    jxa(f'ObjC.import("CoreGraphics"); [5,3,4].forEach(function(t){{var e=$.CGEventCreateMouseEvent($(),t,$.CGPointMake({x},{y}),1); $.CGEventPost(0,e); delay(0.2)}})'); time.sleep(1.5)
def push(role, name, window=1, nth=1, app="Viareto"):
    at = find(role, name, window, nth, app)
    if at: press_at(*at); time.sleep(1)
    return at
E = "https://example.com/"

part("Safari")

print(sh("pluginkit", "-mAv", "-p", "com.apple.Safari.web-extension"))
osa('quit app "Google Chrome"'); osa('quit app "Safari"'); time.sleep(3)
APPEX = pathlib.Path(APP) / "Contents/PlugIns/ViaretoSafari.appex/Contents/Resources"
dst = pathlib.Path("/tmp/extension"); shutil.copytree(APPEX, dst)
m = json.loads((dst / "manifest.json").read_text()); print("  manifest:", json.dumps(m)[:900])
# The trial cannot click in a window that is driven, so its copy sends the page by itself.
m["permissions"].append("tabs"); m["host_permissions"] = ["http://127.0.0.1/*"]; (dst / "manifest.json").write_text(json.dumps(m))
b = dst / "src/background.js"; b.write_text(b.read_text() + """
const say = (what) => fetch("http://127.0.0.1:8124/say?" + encodeURIComponent(what)).catch(() => {});
say("loaded; menus " + typeof chrome.contextMenus?.create + ", action " + typeof chrome.action?.onClicked);
let step = 0;
const ways = [
  ["tabs.update", (tab) => send(tab, tab.url)],
  ["tabs.create", (tab) => chrome.tabs.create({ url: command(original(tab.url)) })],
];
chrome.tabs.onUpdated.addListener(async (id, change, tab) => {
  say("updated " + JSON.stringify(change) + " " + tab.url);
  if (change.status !== "complete" || step >= ways.length) return;
  const [name, run] = ways[step++];
  tab = { ...tab, url: "https://example.com/safari?way=" + name };
  say("runs " + name);
  try { await run(tab); say(name + " done, badge " + (await chrome.action.getBadgeText({ tabId: tab.id }))); }
  catch (e) { say(name + " failed: " + e); }
});
""")
pathlib.Path("/tmp/site").mkdir(exist_ok=True)
pathlib.Path("/tmp/site/article.html").write_text("<!doctype html><title>Article</title><a id=a href='https://example.com/linked?x=1#part'>A linked page to click</a><h1>Heading</h1>")
threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", 8124), functools.partial(http.server.SimpleHTTPRequestHandler, directory="/tmp/site")).serve_forever, daemon=True).start()
PAGE = "http://127.0.0.1:8124/article.html"
urllib.request.urlopen(PAGE).read(); time.sleep(3); shot("w0-network")
if osa('tell application "System Events" to tell process "UserNotificationCenter" to get count of windows') not in ("0", ""): press_at(453, 339); time.sleep(1)
write(primary=browser(CHROME))
print("  driver:", sh("safaridriver", "--version"), sh("sudo", "safaridriver", "--enable"))
drv = subprocess.Popen(["safaridriver", "-p", "4460", "--diagnose"], stdout=open("/tmp/sd.log", "w"), stderr=subprocess.STDOUT); time.sleep(2)
def wd(method, path, data=None):
    req = urllib.request.Request("http://127.0.0.1:4460" + path, method=method, data=None if data is None else json.dumps(data).encode(), headers={"content-type": "application/json"})
    try: r = urllib.request.urlopen(req, timeout=90).read(); print("  ", method, path[-40:], r[:500]); return json.loads(r)["value"]
    except urllib.error.HTTPError as e: print("  ", method, path[-40:], e.code, e.read()[:500]); return None
    except Exception as e: print("  ", method, path[-40:], repr(e)); return None
s = wd("POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "safari"}}})
if s:
    i = "/session/" + s["sessionId"]
    def answer(name):
        for b in ("Allow", "Open", "Always Allow"):
            at = find("AXButton", b, app="Safari")
            if at: press_at(*at); time.sleep(4); shot(name); return
    clear(); wd("POST", i + "/url", {"url": PAGE + "?control"}); time.sleep(3)
    print("  control, a link of the page:", wd("POST", i + "/execute/sync", {"script": "const a = document.createElement('a'); a.id = 'c'; a.textContent = 'Control'; a.href = 'viareto:open?url=https%3A%2F%2Fexample.com%2Fcontrol'; document.body.prepend(a); return a.href", "args": []}))
    e = wd("POST", i + "/element", {"using": "css selector", "value": "#c"}); print("  element", e)
    if e: wd("POST", i + "/element/" + list(e.values())[0] + "/click", {})
    time.sleep(5); shot("z-control"); answer("z-answered"); print("  history of the control", history())
    got = wd("POST", i + "/webextension", {"type": "path", "path": "/tmp/extension"})
    if got is None: got = wd("POST", i + "/webextension/install", {"path": "/tmp/extension"})
    time.sleep(3)
    def answer(name):
        for b in ("Allow", "Open", "Always Allow"):
            at = find("AXButton", b, app="Safari")
            if at: press_at(*at); time.sleep(4); shot(name); return
    for way in (0, 1):
        clear(); wd("POST", i + "/url", {"url": PAGE + f"?way={way}"}); time.sleep(6); shot(f"y{way}-page"); print("  windows:", windows("Safari")); answer(f"y{way}-answered"); print("  history", way, history())
    wd("DELETE", i); time.sleep(3)
print(open("/tmp/sd.log").read()[-1500:])
for f in sorted((HOME / "Library/Logs/com.apple.WebDriver").glob("*"))[-2:]: print(f, f.read_text(errors="replace")[-3000:])
