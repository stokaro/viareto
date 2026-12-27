// The extension in the browsers of several makers, on a disposable machine of GitHub Actions. It is loaded over the DevTools pipe,
// because Google Chrome does not take --load-extension. A click on a page belongs in Firefox, another one stays.
import { spawn, execFileSync } from "node:child_process";
import { chmod, cp, mkdir, mkdtemp, readFile, writeFile, stat } from "node:fs/promises";
import http from "node:http"; import { homedir, tmpdir } from "node:os"; import { join, resolve } from "node:path"; import { setTimeout as sleep } from "node:timers/promises";
if (!process.env.GITHUB_ACTIONS) process.exit(1);
const root = resolve("."); const { Chromium } = await import("file://" + join(root, "extensions/browser/tests/ways/chromium.mjs").replaceAll("\\", "/")); const { soon } = await import("file://" + join(root, "extensions/browser/tests/ways/connection.mjs").replaceAll("\\", "/"));
const os = process.platform, win = os === "win32", mac = os === "darwin", exe = win ? ".exe" : ""; const seen = [];
const server = http.createServer((q, a) => { const ua = q.headers["user-agent"]; const who = /Firefox\//.test(ua) ? "Firefox" : "Chromium"; if (q.url !== "/favicon.ico") seen.push(`${who} ${q.headers.host.split(":")[0]}${q.url}`);
  const there = `http://localhost:${server.address().port}`; const body = q.url.startsWith("/links") ? `<title>links</title><style>a{display:block;margin:12px;width:300px}</style><a id=plain href="${there}/plain${q.url.slice(6)}">plain</a><a id=blank target=_blank href="${there}/blank">blank</a><a id=stay href="${there}/stay">stay</a>` : `<title>${q.url}</title>${q.url}`; a.writeHead(200, { "content-type": "text/html" }); a.end(body); });
await new Promise((ok) => server.listen(0, "0.0.0.0", ok)); const port = server.address().port; const HERE = `http://127.0.0.1:${port}/links`;
const cli = join(root, "target/debug/viareto-cli" + exe), app = join(root, "target/debug/viareto" + exe);
const list = () => JSON.parse(execFileSync(cli, ["browsers", "--json"], { encoding: "utf8" })).browsers;
let browsers = list(); console.log("browsers:", browsers.map((b) => `${b.name} = ${b.id}`).join("; "));
const firefox = browsers.find((b) => /Firefox/.test(b.name));
const data = win ? join(process.env.APPDATA, "Viareto") : mac ? join(homedir(), "Library/Application Support/Viareto") : join(homedir(), ".config/viareto"); await mkdir(data, { recursive: true });
const state = os === "linux" ? join(homedir(), ".local/state/viareto") : data; await mkdir(state, { recursive: true }); await writeFile(join(state, "memory.json"), '{"welcomed":true}');
const rule = (n, type, value, browser) => ({ id: n, name: n, matchers: [{ type, values: [value] }], target: { type: "browser", browser } });
const pf = "C:\\Program Files", la = process.env.LOCALAPPDATA;
const makers = win ? [["Chrome", `${pf}\\Google\\Chrome\\Application\\chrome.exe`], ["Edge", `${pf} (x86)\\Microsoft\\Edge\\Application\\msedge.exe`], ["Brave", `${la}\\BraveSoftware\\Brave-Browser\\Application\\brave.exe`], ["Vivaldi", `${la}\\Vivaldi\\Application\\vivaldi.exe`]]
  : mac ? [["Chrome", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "Google/Chrome"], ["Edge", "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge", "Microsoft Edge"], ["Brave", "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser", "BraveSoftware/Brave-Browser"], ["Vivaldi", "/Applications/Vivaldi.app/Contents/MacOS/Vivaldi", "Vivaldi"]]
  : [["Chrome", "/usr/bin/google-chrome-stable", "google-chrome"], ["Edge", "/usr/bin/microsoft-edge", "microsoft-edge"], ["Brave", "/usr/bin/brave-browser", "BraveSoftware/Brave-Browser"], ["Vivaldi", "/usr/bin/vivaldi", "vivaldi"]];
const limit = (work, ms, what) => Promise.race([work, sleep(ms).then(() => { throw new Error(`${what} takes too long`); })]);
const temp = await mkdtemp(join(tmpdir(), "brands-")); const extension = join(temp, "extension"); await cp(join(root, "extensions/browser"), extension, { recursive: true });
const manifest = JSON.parse(await readFile(join(root, "extensions/browser/manifest.json"), "utf8")); manifest.host_permissions = ["*://*.localhost/*"]; manifest.permissions.push("nativeMessaging"); delete manifest.optional_permissions; await writeFile(join(extension, "manifest.json"), JSON.stringify(manifest));
const settings = (own) => JSON.stringify({ schema_version: 2, primary: { type: "browser", browser: own }, history: { keep: true }, links: { on_pages: true, expand: false }, picker: { skip_when_locked: false }, rules: [rule("stay", "contains", "/stay", own), rule("listed", "hostname", "localhost", firefox.id)] });
// The window of Vivaldi is a page of its own, which has to stay.
const real = globalThis.fetch; globalThis.fetch = async (url, options) => { const answer = await real(url, options); if (!String(url).endsWith("/json/list")) return answer; const all = await answer.json(); return { json: async () => all.filter((t) => !/^chrome-extension:\/\/mpognobbkildjkofajifpdfhcoklimli|^chrome:\/\/vivaldi-webui|^devtools:/.test(t.url)) }; };
let running;
for (const [name, program, folder] of makers) {
  console.log(`\n== ${name} ${program}`); if (!(await stat(program).catch(() => null))) { console.log("  not there:", program); continue; }
  const own = browsers.find((b) => (name === "Chrome" ? /^Google Chrome$/ : new RegExp(name)).test(b.name)); if (!own) { console.log("  Viareto does not find it"); continue; }
  await writeFile(join(data, "settings.json"), settings(own.id)); running?.kill(); await sleep(1500); running = spawn(app, [], { stdio: "ignore" }); await sleep(6000);
  try { console.log("  " + execFileSync(cli, ["doctor", "--json"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).split("\n").filter((l) => /can ask|cannot ask/.test(l)).join("")); } catch (e) { console.log("  " + String(e.stdout ?? e).split("\n").filter((l) => /can ask|cannot ask|Error/.test(l)).join("")); }
  const profile = join(temp, name); await mkdir(profile, { recursive: true });
  if (folder) { const from = join(homedir(), mac ? "Library/Application Support" : ".config", folder, "NativeMessagingHosts"); const is = await stat(join(from, "com.stokaro.viareto.json")).catch(() => null); console.log(`  the file is ${is ? "" : "NOT "}in ${folder}/NativeMessagingHosts`); await cp(from, join(profile, "NativeMessagingHosts"), { recursive: true }).catch(() => {}); 
    if (os === "linux") { const w = join(temp, "wrapper"); await writeFile(w, `#!/bin/bash\n{ echo "--- $1"; p=$PPID; for i in 1 2 3 4 5 6; do [ "$p" -gt 1 ] || break; echo "$p exe=$(readlink /proc/$p/exe) comm=$(cat /proc/$p/comm) args=$(tr '\\0' '|' < /proc/$p/cmdline | cut -c1-160)"; p=$(awk '/^PPid/{print $2}' /proc/$p/status); done; env | grep -E "^(XDG|PATH|HOME|CHROME)" ; } >> ${join(temp, "chain")} 2>&1\nexec ${cli} "$@"\n`); await chmod(w, 0o755); const f = join(profile, "NativeMessagingHosts/com.stokaro.viareto.json"); const m = JSON.parse(await readFile(f, "utf8")); m.path = w; await writeFile(f, JSON.stringify(m)); } }
  const browser = new Chromium(); if (name === "Vivaldi") {
    // Its tabs belong to its own window, so a tab that is there gets the address.
    const { Connection } = await import("file://" + join(root, "extensions/browser/tests/ways/connection.mjs").replaceAll("\\", "/"));
    browser.only = async function (address, title = "links") {
      const tabs = (await (await real("http://127.0.0.1:9333/json/list")).json()).filter((t) => t.type === "page" && /^(about:blank|http:|chrome-extension:..bcec)/.test(t.url)); if (!tabs.length) throw new Error("no tab");
      for (const tab of tabs.slice(1)) await real(`http://127.0.0.1:9333/json/close/${tab.id}`);
      this.page?.socket.close(); this.page = await soon(() => Connection.open(tabs[0].webSocketDebuggerUrl)); await this.page.send("Page.navigate", { url: address }); await this.page.send("Page.bringToFront");
      await soon(async () => { if ((await this.run("document.title")) !== title) throw new Error("the page is not there"); }); await sleep(1500); await this.run("addEventListener('pointerdown', () => (window.hasClick = true), true)");
    };
  }
  const args = [`--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check", "--remote-debugging-port=9333", "--remote-debugging-pipe", "--enable-unsafe-extension-debugging", ...(os === "linux" ? ["--no-sandbox"] : []), "about:blank"];
  browser.command = [program, args, {}]; browser.process = spawn(program, args, { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
  const [to, from] = [browser.process.stdio[3], browser.process.stdio[4]]; let text = ""; const answers = []; from.on("data", (d) => { text += d; let at; while ((at = text.indexOf("\0")) >= 0) { answers.push(JSON.parse(text.slice(0, at))); text = text.slice(at + 1); } }); to.on("error", () => {}); from.on("error", () => {});
  try {
    await soon(() => fetch("http://127.0.0.1:9333/json/version")); const v = await (await fetch("http://127.0.0.1:9333/json/version")).json(); console.log("  " + v.Browser);
    to.write(JSON.stringify({ id: 1, method: "Extensions.loadUnpacked", params: { path: extension } }) + "\0"); for (let i = 0; i < 50 && !answers.some((a) => a.id === 1); i++) await sleep(200); console.log("  extension:", JSON.stringify(answers.find((a) => a.id === 1)?.result ?? answers)); await sleep(1500);
    const id = answers.find((a) => a.id === 1)?.result?.id; await limit(browser.only(`chrome-extension://${id}/src/options.html`, "Viareto: links on pages"), 20000, "the page of the extension");
    const asked = async (expression) => { await browser.run(`(${expression}).then((it) => (window.got = JSON.stringify(it)), (e) => (window.got = String(e))); 0`); for (let i = 0; i < 40; i++) { const it = await browser.run("window.got"); if (it) { await browser.run("delete window.got; 0"); return it; } await sleep(150); } return "nothing"; };
    for (let i = 0; i < 20; i++) { const n = await asked("chrome.declarativeNetRequest.getDynamicRules().then((r) => r.length)"); if (n !== "0") { console.log(`  rules: ${n}, after ${i} looks`); break; } await sleep(500); }
    console.log("  answer:", await asked(`new Promise((done) => { const p = chrome.runtime.connectNative("com.stokaro.viareto"); const all = []; p.onMessage.addListener((m) => { all.push(m); if (m.answer !== "wait") done(all); }); p.onDisconnect.addListener(() => done([...all, chrome.runtime.lastError?.message])); p.postMessage({ ask: "link", link: "http://localhost:${port}/stay", until: Date.now() + 2000 }); })`));
    const kept = async () => { const t = await readFile(join(state, "history.json"), "utf8").catch(() => "{}"); return (t.match(/"[^"]*localhost[^"]*"/g) ?? []); };
    for (let n = 1; n <= 12; n++) {
      await limit(browser.only(`${HERE}?${name}${n}`), 20000, "the page with the links"); seen.length = 0; const at = Date.now(); let presses = 0; const press = browser.page.send.bind(browser.page); browser.page.send = (m, p) => { if (p?.type === "mousePressed") { presses++; } return press(m, p); };
      await browser.click("plain", { count: 1 }); while (Date.now() - at < 30000 && !seen.some((l) => l.includes("localhost"))) await sleep(100); await sleep(3000);
      const got = seen.filter((l) => l.includes("localhost")); const mine = (await kept()).filter((l) => l.includes(`/plain?${name}${n}"`));
      console.log(`  ${got.length === 1 ? "ok  " : "FAIL"} ${n}: ${got.length} requests, ${mine.length} in the history, ${presses} presses, ${(await browser.tabs()).length} tabs`);
    }
  } catch (e) { console.log("  failed:", e.message); try { console.log("  targets:", JSON.stringify((await (await real("http://127.0.0.1:9333/json/list")).json()).map((t) => [t.type, t.url.slice(0, 90)]))); } catch {} }
  if (os === "linux") { const t = await readFile(join(temp, "chain"), "utf8").catch(() => "none"); console.log(t.split("--- ")[1]?.split("\n").map((l) => "  chain " + l).join("\n")); await writeFile(join(temp, "chain"), ""); }
  browser.process.kill(); if (os === "linux") for (const p of ["chrome", "msedge", "brave", "vivaldi-bin"]) try { execFileSync("pkill", ["-x", p]); } catch {}
  for (let i = 0; i < 40; i++) { if (!(await real("http://127.0.0.1:9333/json/version").catch(() => null))) break; await sleep(500); } await sleep(1500);
}
running?.kill(); process.exit(0);
