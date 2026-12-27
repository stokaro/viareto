// Drives Chromium through its DevTools protocol.

import { spawn } from "node:child_process";
import { writeFile } from "node:fs/promises";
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
    await soon(() => fetch(at("/version")), 120);
    // The extension sets its rules after it has been installed.
    await sleep(3000);
    return browser;
  }

  async #pages() {
    const targets = await (await fetch(at("/list"))).json();
    return targets.filter((target) => target.type === "page");
  }

  /** Opens an address in a tab and closes all others. */
  async only(address, title = "links") {
    const made = await (await fetch(at(`/new?${address}`), { method: "PUT" })).json();
    for (const page of await this.#pages()) {
      if (page.id !== made.id) {
        await fetch(at(`/close/${page.id}`));
      }
    }
    this.page?.socket.close();
    this.page = await soon(() => Connection.open(made.webSocketDebuggerUrl));
    await this.page.send("Page.bringToFront");
    await soon(async () => {
      if ((await this.run("document.title")) !== title) {
        throw new Error("the page is not there");
      }
    });
    // A click on a page that has not been drawn yet goes nowhere.
    const drawn = "new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))";
    await this.page.send("Runtime.evaluate", { expression: drawn, awaitPromise: true });
    await this.run("addEventListener('pointerdown', () => (window.hasClick = true), true)");
  }

  async tabs() {
    return (await this.#pages()).map((page) => page.url);
  }

  async run(expression) {
    const { result } = await this.page.send("Runtime.evaluate", { expression, returnByValue: true });
    return result.value;
  }

  async click(id, options) {
    await this.#press(id, options);
    await sleep(400);
    // The page is there and has seen nothing, so the click was too early.
    if ((await this.run("window.hasClick").catch(() => true)) === undefined) {
      const isHere = (await this.run("document.title").catch(() => "")) === "links";
      if (isHere) {
        await this.#press(id, options);
      }
    }
  }

  async #press(id, { button = 0, key, count = 1 } = {}) {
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
    };
    for (let clickCount = 1; clickCount <= count; clickCount += 1) {
      for (const type of ["mousePressed", "mouseReleased"]) {
        // The page can be gone before the answer.
        this.page.send("Input.dispatchMouseEvent", { type, ...mouse, clickCount }).catch(() => {});
      }
      await sleep(clickCount < count ? 120 : 0);
    }
  }

  /** Writes a picture of the page. */
  async photograph(file, look) {
    const features = [{ name: "prefers-color-scheme", value: look }];
    await this.page.send("Emulation.setEmulatedMedia", { features });
    const size = { width: 760, height: 640, deviceScaleFactor: 2, mobile: false };
    await this.page.send("Emulation.setDeviceMetricsOverride", size);
    const { data } = await this.page.send("Page.captureScreenshot");
    await writeFile(file, Buffer.from(data, "base64"));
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
