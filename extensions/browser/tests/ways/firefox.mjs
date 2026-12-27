// Drives Firefox through WebDriver BiDi.
// <https://w3c.github.io/webdriver-bidi/>

import { spawn } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { setTimeout as sleep } from "node:timers/promises";

import { Connection, soon } from "./connection.mjs";

const PORT = 9334;
const KEYS = { Control: "\uE009", Shift: "\uE008" };

export class Firefox {
  static async start({ program, extension, env, profile }) {
    const browser = new Firefox();
    await mkdir(profile, { recursive: true });
    const preferences = {
      "network.dns.localDomains": "listed.test,other.test",
      "browser.shell.checkDefaultBrowser": false,
      "browser.aboutwelcome.enabled": false,
      "datareporting.policy.dataSubmissionEnabled": false,
      "dom.security.https_first": false,
      "dom.security.https_only_mode": false,
      "dom.disable_open_during_load": false,
      "dom.serviceWorkers.testing.enabled": true,
    };
    const lines = Object.entries(preferences).map(
      ([name, value]) => `user_pref("${name}", ${JSON.stringify(value)});\n`,
    );
    await writeFile(`${profile}/user.js`, lines.join(""));
    browser.command = [program, ["--profile", profile], { env, stdio: "ignore" }];
    const [name, args, options] = browser.command;
    browser.process = spawn(name, [...args, `--remote-debugging-port=${PORT}`], options);
    // The first start on a new machine takes half a minute.
    const address = `ws://127.0.0.1:${PORT}/session`;
    browser.session = await soon(() => Connection.open(address), 120);
    await browser.session.send("session.new", { capabilities: {} });
    await browser.session.send("webExtension.install", {
      extensionData: { type: "path", path: extension },
    });
    await sleep(2000);
    return browser;
  }

  async #contexts() {
    return (await this.session.send("browsingContext.getTree", { maxDepth: 0 })).contexts;
  }

  /**
   * The containers, as the protocol calls them: the tabs outside of one come
   * first, and then those that every Firefox has, in their order.
   */
  async containers() {
    const { userContexts } = await this.session.send("browser.getUserContexts", {});
    return userContexts.map((one) => one.userContext);
  }

  /** Opens an address in a tab and closes all others. */
  async only(address, title, userContext) {
    const place = userContext ? { userContext } : {};
    const { context } = await this.session.send("browsingContext.create", { type: "tab", ...place });
    for (const other of await this.#contexts()) {
      if (other.context !== context) {
        await this.session.send("browsingContext.close", { context: other.context });
      }
    }
    this.context = context;
    await this.session.send("browsingContext.navigate", {
      context,
      url: address,
      wait: "complete",
    });
  }

  async tabs(userContext) {
    const all = await this.#contexts();
    const wanted = all.filter((one) => !userContext || one.userContext === userContext);
    return wanted.map((context) => context.url);
  }

  async run(expression) {
    const { result } = await this.session.send("script.evaluate", {
      expression: `JSON.stringify((${expression}) ?? null)`,
      target: { context: this.context },
      awaitPromise: false,
    });
    return result?.value === undefined ? undefined : JSON.parse(result.value);
  }

  async click(id, { button = 0, key, count = 1 } = {}) {
    const [x, y] = await this.run(`(() => {
      const box = document.getElementById("${id}").getBoundingClientRect();
      return [Math.round(box.x + 20), Math.round(box.y + box.height / 2)];
    })()`);
    const mouse = [{ type: "pointerMove", x, y }];
    for (let left = count; left > 0; left -= 1) {
      const pause = { type: "pause", duration: left > 1 ? 120 : 0 };
      mouse.push({ type: "pointerDown", button }, { type: "pointerUp", button }, pause);
    }
    const actions = [{ type: "pointer", id: "mouse", actions: mouse }];
    if (key) {
      const value = KEYS[key];
      const pause = { type: "pause" };
      const keys = [{ type: "keyDown", value }, pause, pause, { type: "keyUp", value }];
      actions.unshift({ type: "key", id: "keys", actions: keys });
    }
    // The page can be gone before the answer.
    this.session.send("input.performActions", { context: this.context, actions }).catch(() => {});
    await sleep(300);
  }

  async outside(address) {
    const [name, args, options] = this.command;
    spawn(name, [...args, address], options);
    await sleep(500);
  }

  async stop() {
    this.process.kill();
    await sleep(500);
  }
}
