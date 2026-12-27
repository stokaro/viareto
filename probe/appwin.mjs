// A page in an app window of every browser that is there, on a disposable machine of GitHub Actions.
import { spawnSync, execFileSync } from "node:child_process"; import http from "node:http"; import { setTimeout as sleep } from "node:timers/promises"; import { mkdirSync } from "node:fs";
if (!process.env.GITHUB_ACTIONS) process.exit(1);
const os = process.platform, win = os === "win32", mac = os === "darwin", exe = win ? ".exe" : ""; const seen = [];
const page = `<title>t</title><script>const s=()=>fetch("/say?p="+encodeURIComponent(location.pathname+location.search)+"&bar="+window.toolbar.visible+"&mode="+["browser","standalone","minimal-ui","window-controls-overlay"].filter(m=>matchMedia("(display-mode: "+m+")").matches)+"&frame="+(outerHeight-innerHeight)+"&size="+outerWidth+"x"+outerHeight);setTimeout(s,1200)</script>`;
const server = http.createServer((q, a) => { const u = new URL(q.url, "http://x"); if (u.pathname === "/say") { seen.push(Object.fromEntries(u.searchParams)); a.end(); return; } if (u.pathname !== "/favicon.ico") seen.push({ got: q.url }); a.writeHead(200, { "content-type": "text/html" }); a.end(page); });
await new Promise((ok) => server.listen(0, "127.0.0.1", ok)); const port = server.address().port; mkdirSync("pics", { recursive: true });
const cli = `target/debug/viareto-cli${exe}`, open = `target/debug/examples/open${exe}`;
const all = JSON.parse(execFileSync(cli, ["browsers", "--json"], { encoding: "utf8" })).browsers; console.log("system:", process.platform); console.log("browsers:", all.map((b) => `${b.name} = ${b.id}`).join("; "));
const kill = (b) => { if (win) spawnSync("taskkill", ["/F", "/T", "/IM", b.path.split("\\").pop()]); else if (mac) spawnSync("pkill", ["-9", "-f", b.path + "/Contents"]); else spawnSync("pkill", ["-9", "-f", (/brave|chrome|edge|vivaldi|opera|firefox|chromium/.exec(b.id) ?? [b.id])[0]]); };
const run = async (b, what, ...args) => { seen.length = 0; const tag = `/${what.replaceAll(" ", "-")}?q='$(id)'&x=a%20b`; const r = spawnSync(open, [...(process.env.EXTRA ? [`--argument=${process.env.EXTRA}`] : []), ...args, b.id, `http://localhost:${port}${tag}`], { encoding: "utf8", timeout: 60000 }); for (let i = 0; i < 100 && !seen.some((s) => s.p); i++) await sleep(300); await sleep(1500);
  const got = seen.filter((s) => s.got).map((s) => s.got); const say = seen.filter((s) => s.p).map((s) => `bar=${s.bar} mode=${s.mode} frame=${s.frame} size=${s.size}`); console.log(`  ${what}: ${got.length === 1 && got[0] === tag ? "once, as sent" : JSON.stringify(got)} | ${say.join(" ; ") || "NOTHING"}${r.status ? " | " + (r.stderr || r.error) : ""}`); };
for (const b of all.filter((b) => !process.env.ONLY || process.env.ONLY.split(',').includes(b.id))) { console.log(`\n== ${b.name} ${b.version ?? ""} ${b.path}`); if (/Safari/.test(b.name)) continue; const fire = b.family === "firefox";
  await run(b, "first start"); kill(b); await sleep(3000); await run(b, "plain start");
  if (!fire) { await run(b, "app while it runs", "--app-window"); kill(b); await sleep(3000); await run(b, "app as a start", "--app-window"); await run(b, "tab beside it"); await run(b, "app with a size", "--app-window", "--argument=--window-size=640,480"); }
  else await run(b, "own switch", "--argument=--new-window", "--argument={link}");
  if (mac) spawnSync("screencapture", ["-x", `pics/${b.id}.png`]); kill(b); await sleep(1500); }
server.close(); process.exit(0);
