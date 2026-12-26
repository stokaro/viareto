// Runs the extension in a real browser and opens links in every way there is.
//
//   node run.mjs chromium /usr/bin/chromium /path/to/viareto-cli
//   node run.mjs firefox /usr/bin/firefox /path/to/viareto-cli
//
// It needs Linux, a display and Node 22. Two sites are on this computer. The
// rules send one of them to a program that writes down what it gets, and its
// pages with "stay" to the browser itself.

import assert from "node:assert/strict";
import { chmod, cp, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import http from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { isDeepStrictEqual } from "node:util";

import { Chromium } from "./chromium.mjs";
import { Firefox } from "./firefox.mjs";

const [family, program, cli] = process.argv.slice(2);
const isChromium = family === "chromium";
const folder = await mkdtemp(join(tmpdir(), "viareto-ways-"));
const seen = [];

const server = http.createServer((request, response) => {
  const site = request.headers.host.split(":")[0];
  if (request.url !== "/favicon.ico") {
    seen.push(`${request.method} ${site}${request.url}`);
  }
  const { port } = server.address();
  const there = `http://listed.test:${port}`;
  if (request.url.startsWith("/to/")) {
    response.writeHead(302, { location: `${there}/${request.url.slice(4)}` });
    response.end();
    return;
  }
  let [type, body] = ["text/html", `<title>${request.url}</title>${request.url}`];
  if (request.url === "/worker.js") {
    type = "text/javascript";
    body = `addEventListener("install", () => skipWaiting());
      addEventListener("activate", (event) => event.waitUntil(clients.claim()));
      addEventListener("fetch", (event) => {
        if (event.request.url.includes("/offline")) {
          const headers = { "content-type": "text/html" };
          event.respondWith(new Response("<title>offline</title>", { headers }));
        }
      });`;
  } else if (request.url === "/stay-register") {
    body = `<title>register</title><script>navigator.serviceWorker.register("/worker.js")
      .then(() => navigator.serviceWorker.ready).then(() => (document.title = "ready"))</script>`;
  } else if (request.url === "/auto") {
    // The browser may not keep such a page, so it runs again when the tab
    // comes back.
    response.setHeader("cache-control", "no-store");
    body = `<title>auto</title><script>
      addEventListener("unload", () => {});
      setTimeout(() => (location.href = "${there}/by-itself"), 1500);</script>`;
  } else if (request.url === "/links") {
    const link = (id, address, more = "") =>
      `<a id="${id}" href="${address}" ${more}>${id}</a>`;
    body = `<title>links</title><style>a, button { display: block; margin: 8px; width: 300px }</style>
      ${link("plain", `${there}/plain`)} ${link("blank", `${there}/blank`, "target=_blank")}
      ${link("noopener", `${there}/noopener`, 'target=_blank rel="noopener noreferrer"')}
      ${link("stay", `${there}/stay`)} ${link("redirect", "/to/redirected")}
      ${link("script", `javascript:location.href='${there}/script'`)}
      ${link("marks", `${there}/marks?a=1%202&b=x+y&u=%C3%A9#part=1&z`)}
      ${link("other", "/other")} ${link("offline", `${there}/offline`)}
      ${link("auto", "/auto")} ${link("clean", `${there}/stay-clean?utm_source=x&a=1`)}
      <button id="window" onclick="window.open('${there}/window')">window</button>
      <form action="${there}/get"><button id="get">get</button></form>
      <form method="post" action="${there}/post"><button id="post">post</button></form>`;
  }
  request.resume();
  response.writeHead(200, { "content-type": type });
  response.end(body);
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
const { port } = server.address();
const HERE = `http://other.test:${port}`;
const THERE = `http://listed.test:${port}`;

// The browser that gets the links, and the settings of Viareto.
const log = join(folder, "log");
const fake = join(folder, "fake");
await writeFile(fake, `#!/bin/sh\nfor link in "$@"; do echo "$link" >> "${log}"; done\n`);
await chmod(fake, 0o755);
const applications = join(folder, "share/applications");
await mkdir(applications, { recursive: true });
const entry = (name, exec) =>
  `[Desktop Entry]\nType=Application\nName=${name}\nExec=${exec} %U\nMimeType=x-scheme-handler/https;x-scheme-handler/http;\nCategories=WebBrowser;\n`;
await writeFile(join(applications, "other-browser.desktop"), entry("Other", fake));
await writeFile(join(applications, `${family}.desktop`), entry("Browser", program));
const rule = (id, type, value, browser) => ({
  id,
  name: id,
  matchers: [{ type, values: [value] }],
  target: { type: "browser", browser },
});
const settings = {
  schema_version: 2,
  links: { on_pages: true, expand: false, clean: true },
  rules: [
    rule("stay", "contains", "/stay", family),
    rule("listed", "domain", "listed.test", "other-browser"),
    rule("docs", "domain", "docs.example", "other-browser"),
  ],
};
await mkdir(join(folder, "data"));
await writeFile(join(folder, "data/settings.json"), JSON.stringify(settings));

// Nobody can answer the question of the browser for a site, so this copy of
// the extension has the permissions from the start.
const extension = join(folder, "extension");
await cp(new URL("../..", import.meta.url), extension, { recursive: true });
const manifest = JSON.parse(await readFile(join(extension, "manifest.json"), "utf8"));
manifest.host_permissions = ["*://*.listed.test/*"];
manifest.permissions.push("nativeMessaging");
delete manifest.optional_permissions;
if (!isChromium) {
  delete manifest.incognito;
}
await writeFile(join(extension, "manifest.json"), JSON.stringify(manifest));

const home = join(folder, "home");
const hosts = isChromium
  ? join(folder, "profile/NativeMessagingHosts")
  : join(home, ".mozilla/native-messaging-hosts");
await mkdir(hosts, { recursive: true });
const host = { name: "com.stokaro.viareto", description: "Viareto", path: cli, type: "stdio" };
if (isChromium) {
  const ids = await readFile(new URL("../../../../crates/system/src/hosts.rs", import.meta.url), "utf8");
  const id = /CHROMIUM: \[&str; \d+\] = \["([a-p]{32})"/.exec(ids)[1];
  host.allowed_origins = [`chrome-extension://${id}/`];
} else {
  host.allowed_extensions = ["extension@viareto.stokaro.com"];
}
await writeFile(join(hosts, `${host.name}.json`), JSON.stringify(host));

const env = {
  ...process.env,
  HOME: home,
  VIARETO_DATA_DIR: join(folder, "data"),
  XDG_DATA_DIRS: join(folder, "share"),
  XDG_DATA_HOME: join(folder, "home/share"),
};
const Browser = isChromium ? Chromium : Firefox;
const browser = await Browser.start({ program, extension, port, env, profile: join(folder, "profile") });

const got = async () => {
  const text = await readFile(log, "utf8").catch(() => "");
  return text.split("\n").filter(Boolean);
};
let failures = 0;

/**
 * Opens a link from a page of its own. `opened` is what the other browser
 * gets, `asked` what the site hears, and `tabs` what is left.
 */
async function way(name, act, { opened = [], asked = [], tabs = ["other.test/links"] }) {
  await browser.only(`${HERE}/links`);
  await rm(log, { force: true });
  seen.length = 0;
  await act();
  const short = (address) => address.replace(/^https?:\/\//, "").replace(`:${port}`, "");
  const look = async () => ({
    opened: (await got()).map(short),
    asked: seen.filter((line) => line.includes("listed.test") && !line.includes("worker.js")),
    tabs: (await browser.tabs()).map(short).sort(),
  });
  const expected = { opened, asked, tabs: [...tabs].sort() };
  const isRight = async () => isDeepStrictEqual(await look(), expected);
  // A busy machine takes longer. What is right has to stay so.
  for (let left = 60; left > 0 && !(await isRight()); left -= 1) {
    await sleep(250);
  }
  await sleep(700);
  try {
    assert.deepEqual(await look(), expected);
    console.log(`ok   ${name}`);
  } catch (error) {
    failures += 1;
    console.log(`FAIL ${name}\n${error.message}`);
  }
}

const click = (id, options) => () => browser.click(id, options);
const leaves = (path) => ({ opened: [`listed.test/${path}`] });
const both = ["other.test/links"];
await way("a click", click("plain"), leaves("plain"));
await way("a middle click", click("plain", { button: 1 }), leaves("plain"));
await way("a click with Control", click("plain", { key: "Control" }), leaves("plain"));
await way("a click with Shift", click("plain", { key: "Shift" }), leaves("plain"));
await way("a link for a new tab", click("blank"), leaves("blank"));
await way("the same without an opener", click("noopener"), leaves("noopener"));
await way("a new window from a script", click("window"), leaves("window"));
await way("a new address from a script", click("script"), leaves("script"));
await way("a redirect by the server", click("redirect"), leaves("redirected"));
await way("a form that asks", click("get"), leaves("get?"));
await way("every sign of an address", click("marks"), leaves("marks?a=1%202&b=x+y&u=%C3%A9#part=1&z"));
await way("a link that stays", click("stay"), {
  asked: ["GET listed.test/stay"],
  tabs: ["listed.test/stay"],
});
await way("a link that stays and is cleaned", click("clean"), {
  asked: ["GET listed.test/stay-clean?a=1"],
  tabs: ["listed.test/stay-clean?a=1"],
});
await way("a double click", async () => {
  await browser.click("plain", { count: 2 });
  await sleep(2500);
}, leaves("plain"));
// A page that goes there by itself would do it again and again.
await way("a page that goes there by itself", async () => {
  await browser.click("auto");
  await sleep(12000);
}, isChromium
  ? {
      opened: ["listed.test/by-itself", "listed.test/by-itself"],
      asked: ["GET listed.test/by-itself"],
      tabs: ["listed.test/by-itself"],
    }
  : { opened: ["listed.test/by-itself"], tabs: ["other.test/auto"] });
await way("a link that stays, in a new tab", click("stay", { button: 1 }), {
  asked: ["GET listed.test/stay"],
  tabs: [...both, "listed.test/stay"],
});
await way("a form that sends", click("post"), {
  asked: ["POST listed.test/post"],
  tabs: ["listed.test/post"],
});
await way("a link to another site", click("other"), { tabs: ["other.test/other"] });
if (isChromium) {
  await way("the button Forward", async () => {
    await browser.click("plain");
    await sleep(2000);
    await browser.run("history.forward()");
  }, leaves("plain"));
}
await way("a link from another app", () => browser.outside(`${THERE}/outside`), isChromium
  ? leaves("outside")
  : { asked: ["GET listed.test/outside"], tabs: [...both, "listed.test/outside"] });

// A page that the site's own program delivers.
await way("a site with a service worker", () => browser.run(`location.href = "${THERE}/stay-register"`), {
  asked: ["GET listed.test/stay-register"],
  tabs: ["listed.test/stay-register"],
});
await way("a page of a service worker", click("offline"), isChromium
  ? { tabs: ["listed.test/offline"] }
  : leaves("offline"));

if (isChromium) {
  // The list has the site with a permission, and proposes the one of a rule.
  const options = `chrome-extension://${host.allowed_origins[0].split("/")[2]}/src/options.html`;
  await browser.only(options, "Viareto: links on pages");
  const lines = `JSON.stringify(["sites", "proposed"].map((id) =>
    [...document.getElementById(id).querySelectorAll("span")].map((line) => line.textContent)))`;
  const right = JSON.stringify([["listed.test"], ["docs.example"]]);
  let shown = "";
  for (let left = 40; left > 0 && shown !== right; left -= 1) {
    shown = await browser.run(lines);
    await sleep(250);
  }
  failures += shown === right ? 0 : 1;
  console.log(`${shown === right ? "ok  " : "FAIL"} the page with the sites: ${shown}`);
  if (process.env.PICTURES) {
    for (const look of ["light", "dark"]) {
      await browser.photograph(join(process.env.PICTURES, `chromium-options-${look}.png`), look);
    }
  }

  // A page can lead to the page that asks with any address of its own.
  const page = `chrome-extension://${host.allowed_origins[0].split("/")[2]}/src/hand-over.html`;
  await way("a trick with another address", () => browser.run(`location.href = "${page}#${HERE}/trick"`), {
    tabs: ["other.test/trick"],
  });
  await way("a trick with a script", () => browser.run(`location.href = "${page}#javascript:alert(1)"`), {});
}

// A program that starts too late decides nothing, because the page does not
// wait any more.
const late = join(folder, "late");
await writeFile(late, `#!/bin/sh\nsleep 3\nexec "${cli}" "$@"\n`);
await chmod(late, 0o755);
await writeFile(join(hosts, `${host.name}.json`), JSON.stringify({ ...host, path: late }));
await way("a program that is late", async () => {
  await browser.click("plain");
  await sleep(5000);
}, { asked: ["GET listed.test/plain"], tabs: ["listed.test/plain"] });

// Without the program every link opens where it was clicked.
await rm(join(hosts, `${host.name}.json`));
await way("no Viareto", click("plain"), {
  asked: ["GET listed.test/plain"],
  tabs: ["listed.test/plain"],
});

await browser.stop();
server.close();
server.closeAllConnections();
await rm(folder, { recursive: true, force: true });
console.log(failures === 0 ? "every way is right" : `${failures} ways are wrong`);
process.exit(failures === 0 ? 0 : 1);
