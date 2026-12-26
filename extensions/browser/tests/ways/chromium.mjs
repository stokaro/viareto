// Drives Chromium through its DevTools protocol.

import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

import { Connection, soon } from "./connection.mjs";

const PORT = 9333;
const at = (path) => `http://127.0.0.1:${PORT}/json${path}`;

export class Chromium {
  static async start({ program, extension, port, env, profile }) {
    const browser = new Chromium();
    browser.command = [
      program,
      [
        // A container and a runner have no rights for the sandbox.
        "--no-sandbox",
        `--user-data-dir=${profile}`,
        `--load-extension=${extension}`,
        "--no-first-run",
        "--no-default-browser-check",
        `--remote-debugging-port=${PORT}`,
        "--host-resolver-rules=MAP *.test 127.0.0.1",
        `--unsafely-treat-insecure-origin-as-secure=http://listed.test:${port}`,
        "--disable-features=DisableLoadExtensionCommandLineSwitch,HttpsUpgrades",
      ],
      { env, stdio: "ignore" },
    ];
    const [name, args, options] = browser.command;
    browser.process = spawn(name, [...args, "about:blank"], options);
    await soon(() => fetch(at("/version")));
    // The extension sets its rules after it has been installed.
    await sleep(3000);
    return browser;
  }

  async #pages() {
    const targets = await (await fetch(at("/list"))).json();
    return targets.filter((target) => target.type === "page");
  }

  /** Opens an address in a tab and closes all others. */
  async only(address) {
    const made = await (await fetch(at(`/new?${address}`), { method: "PUT" })).json();
    for (const page of await this.#pages()) {
      if (page.id !== made.id) {
        await fetch(at(`/close/${page.id}`));
      }
    }
    this.page?.socket.close();
    this.page = await soon(() => Connection.open(made.webSocketDebuggerUrl));
    await soon(async () => {
      if ((await this.run("document.title")) !== "links") {
        throw new Error("the page is not there");
      }
    });
  }

  async tabs() {
    return (await this.#pages()).map((page) => page.url);
  }

  async run(expression) {
    const { result } = await this.page.send("Runtime.evaluate", { expression, returnByValue: true });
    return result.value;
  }

  async click(id, { button = 0, key } = {}) {
    const [x, y] = await this.run(`(() => {
      const box = document.getElementById("${id}").getBoundingClientRect();
      return [box.x + 20, box.y + box.height / 2];
    })()`);
    const mouse = {
      x,
      y,
      button: button === 1 ? "middle" : "left",
      buttons: button === 1 ? 4 : 1,
      modifiers: { Control: 2, Shift: 8 }[key] ?? 0,
      clickCount: 1,
    };
    for (const type of ["mousePressed", "mouseReleased"]) {
      // The page can be gone before the answer.
      this.page.send("Input.dispatchMouseEvent", { type, ...mouse }).catch(() => {});
    }
  }

  /** Another start of the browser with a link, as another app does it. */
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
