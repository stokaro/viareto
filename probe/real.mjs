// The extension with the running application, on a disposable machine: a click in one real browser that belongs in another one.
import { spawn, execFileSync } from "node:child_process";
import { cp, mkdir, mkdtemp, readFile, writeFile, readdir } from "node:fs/promises";
import http from "node:http"; import { homedir, tmpdir } from "node:os"; import { join, resolve } from "node:path"; import { setTimeout as sleep } from "node:timers/promises";
const root = resolve("."); const { Chromium } = await import("file://" + join(root, "extensions/browser/tests/ways/chromium.mjs").replaceAll("\\", "/")); const { Firefox } = await import("file://" + join(root, "extensions/browser/tests/ways/firefox.mjs").replaceAll("\\", "/"));
const win = process.platform === "win32", exe = win ? ".exe" : ""; const seen = [];
const server = http.createServer((q, a) => { const ua = q.headers["user-agent"]; const who = /Edg\//.test(ua) ? "Edge" : /Firefox\//.test(ua) ? "Firefox" : /Chrome\//.test(ua) ? "Chrome" : ua; if (q.url !== "/favicon.ico") seen.push(`${who} ${q.headers.host.split(":")[0]}${q.url}`);
  const there = `http://localhost:${server.address().port}`; const body = q.url === "/links" ? `<title>links</title><style>a{display:block;margin:12px;width:300px}</style><a id=plain href="${there}/plain">plain</a><a id=blank target=_blank href="${there}/blank">blank</a><a id=stay href="${there}/stay">stay</a>` : `<title>${q.url}</title>${q.url}`; a.writeHead(200, { "content-type": "text/html" }); a.end(body); });
await new Promise((ok) => server.listen(0, "0.0.0.0", ok)); const port = server.address().port; const HERE = `http://127.0.0.1:${port}/links`;
const cli = join(root, "target/debug/viareto-cli" + exe), app = join(root, "target/debug/viareto" + exe);
const browsers = JSON.parse(execFileSync(cli, ["browsers", "--json"], { encoding: "utf8" })).browsers; const id = (name) => browsers.find((b) => b.name.includes(name))?.id; console.log("browsers:", browsers.map((b) => `${b.name} = ${b.id}`).join("; "));
const data = win ? join(process.env.APPDATA, "Viareto") : join(homedir(), "Library/Application Support/Viareto"); await mkdir(data, { recursive: true });
const rule = (n, type, value, browser) => ({ id: n, name: n, matchers: [{ type, values: [value] }], target: { type: "browser", browser } });
const settings = (own, other) => JSON.stringify({ schema_version: 2, primary: { type: "browser", browser: own }, links: { on_pages: true, expand: false }, picker: { skip_when_locked: false }, rules: [rule("stay", "contains", "/stay", own), rule("listed", "hostname", "localhost", other)] });
await writeFile(join(data, "memory.json"), '{"welcomed":true}');
const temp = await mkdtemp(join(tmpdir(), "real-")); const extension = join(temp, "extension"); await cp(join(root, "extensions/browser"), extension, { recursive: true });
for (const [name, other, program] of [["Firefox", "Edge", win ? "C:\\Program Files\\Mozilla Firefox\\firefox.exe" : "/Applications/Firefox.app/Contents/MacOS/firefox"], ["Edge", "Firefox", win ? "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe" : "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"]]) {
  console.log(`\n== a page in ${name}, its links belong in ${other}`); const isFirefox = name === "Firefox";
  try {
    await writeFile(join(data, "settings.json"), settings(id(name), id(other)));
    const running = spawn(app, [], { stdio: "ignore" }); await sleep(6000);
    console.log(execFileSync(cli, ["doctor", "--json"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).split("\n").filter((l) => /can ask|cannot ask/.test(l)).join("\n") || "no finding");
  } catch (e) { console.log(String(e.stdout ?? e).split("\n").filter((l) => /can ask|cannot ask|Error/.test(l)).join("\n")); }
  const manifest = JSON.parse(await readFile(join(root, "extensions/browser/manifest.json"), "utf8")); manifest.host_permissions = ["*://*.localhost/*"]; manifest.permissions.push("nativeMessaging"); delete manifest.optional_permissions; if (isFirefox) delete manifest.incognito; await writeFile(join(extension, "manifest.json"), JSON.stringify(manifest));
  const profile = join(temp, name); await mkdir(profile, { recursive: true });
  if (!isFirefox && !win) { const from = join(homedir(), "Library/Application Support/Microsoft Edge/NativeMessagingHosts"); console.log("files:", await readdir(from).catch(() => [])); await cp(from, join(profile, "NativeMessagingHosts"), { recursive: true }).catch((e) => console.log(e.message)); }
  let browser; try { browser = await (isFirefox ? Firefox : Chromium).start({ program, extension, port, env: process.env, profile }); } catch (e) { console.log("does not start:", e.message); continue; }
  for (const [link, options] of [["plain"], ["blank"], ["plain", { button: 1 }], ["stay"]]) {
    try { await browser.only(HERE); seen.length = 0; const at = Date.now(); await browser.click(link, options); while (Date.now() - at < 45000 && !seen.some((l) => l.includes('localhost'))) await sleep(200); const took = Date.now() - at; await sleep(6000); console.log(`  ${link}: first request after ${took} ms`); console.log(`  ${link}${options ? " with the middle button" : ""}: requests ${JSON.stringify(seen.filter((l) => l.includes("localhost")))}; tabs ${JSON.stringify((await browser.tabs()).map((t) => t.replace(`:${port}`, "")))}`); } catch (e) { console.log("  failed:", e.message); }
  }
  await browser.stop(); if (win) { for (const p of ["viareto.exe", "msedge.exe", "firefox.exe"]) try { execFileSync("taskkill", ["/F", "/IM", p], { stdio: "ignore" }); } catch {} } else for (const p of ["viareto", "Microsoft Edge", "firefox"]) try { execFileSync("pkill", ["-x", p]); } catch {}
  await sleep(3000);
}
process.exit(0);
