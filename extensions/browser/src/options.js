// The page with the list of sites.

import { proposed } from "./ask.js";
import { host, pattern, sites } from "./sites.js";

const PROGRAM = "nativeMessaging";
const part = (id) => document.getElementById(id);
let offers = [];

async function listed() {
  return sites((await chrome.permissions.getAll()).origins);
}

/** The browser asks the user. It has to be the first thing after a click. */
async function add(names) {
  const wanted = { permissions: [PROGRAM], origins: names.map(pattern) };
  if (chrome.runtime.getURL("").startsWith("moz-extension:")) {
    // Firefox tells the user what leaves the browser.
    wanted.data_collection = ["browsingActivity"];
  }
  try {
    return await chrome.permissions.request(wanted);
  } catch {
    // A version that does not know this kind of permission.
    delete wanted.data_collection;
    return chrome.permissions.request(wanted);
  }
}

function line(name, button) {
  const item = document.createElement("li");
  const text = document.createElement("span");
  text.textContent = name;
  item.append(text);
  if (button) {
    item.append(button);
  }
  return item;
}

function removal(name) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Remove";
  button.setAttribute("aria-label", `Remove ${name}`);
  button.addEventListener("click", async () => {
    await chrome.permissions.remove({ origins: [pattern(name)] });
    await draw();
  });
  return button;
}

/** What the containers of Firefox need. The cookies themselves stay unread. */
const CONTAINERS = { permissions: [PROGRAM, "cookies"] };

async function drawContainers() {
  if (!chrome.runtime.getURL("").startsWith("moz-extension:")) {
    return;
  }
  const isOpen = await chrome.permissions.contains(CONTAINERS);
  part("containers").hidden = false;
  part("containers-state").textContent = isOpen
    ? "Links can open in the containers of this profile."
    : "Firefox lets an extension choose a container only with the permission for cookies. Viareto does not read them.";
  const button = part("containers-switch");
  button.textContent = isOpen ? "Stop opening links in containers" : "Open links in containers";
  button.onclick = async () => {
    // The browser asks the user, so nothing may come before this.
    await (isOpen
      ? chrome.permissions.remove({ permissions: ["cookies"] })
      : chrome.permissions.request(CONTAINERS));
    await draw();
  };
}

async function draw() {
  await drawContainers();
  const names = await listed();
  part("sites").replaceChildren(...names.map((name) => line(name, removal(name))));
  const { permissions } = await chrome.permissions.getAll();
  const may = permissions.includes(PROGRAM);
  const rules = may ? await proposed() : null;
  part("state").textContent =
    names.length === 0
      ? "No site is here yet, so every link on a page opens in this browser."
      : rules === null
        ? "Viareto does not answer. Turn on “Answer the browser extension” in its settings, on the page Links."
        : "";
  offers = (rules ?? []).filter((name) => !names.includes(name));
  part("proposal").hidden = offers.length === 0;
  part("proposed").replaceChildren(...offers.map((name) => line(name)));
}

part("add").addEventListener("submit", async (event) => {
  event.preventDefault();
  const name = host(part("site").value);
  part("problem").textContent = name ? "" : "Type the name of a site, such as example.com.";
  if (name && (await add([name]))) {
    part("site").value = "";
  }
  await draw();
});

part("add-all").addEventListener("click", async () => {
  await add(offers);
  await draw();
});

part("workers").hidden = chrome.runtime.getURL("").startsWith("moz-extension:");
await draw();
