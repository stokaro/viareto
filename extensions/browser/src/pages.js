// Holds the links to the named sites while Viareto decides.
//
// Chromium leads such a navigation to `hand-over.html`, which asks. Firefox
// can hold the request itself. docs/decisions/in-browser-links.md has the
// reasons and what was tried.

import { arrived, ask } from "./ask.js";
import { isOn, rules, sites } from "./sites.js";

/** A rule for one tab has a number above all the others. */
const FOR_TABS = 100000;

/** Firefox holds a request. Chromium has rules. */
const HOLDS = chrome.runtime.getURL("").startsWith("moz-extension:");

async function named() {
  const { origins, permissions } = await chrome.permissions.getAll();
  return permissions.includes("nativeMessaging") ? sites(origins) : [];
}

/** Brings the rules of Chromium in line with the list. */
async function apply() {
  const names = await named();
  const old = await chrome.declarativeNetRequest.getDynamicRules();
  await chrome.declarativeNetRequest.updateDynamicRules({
    removeRuleIds: old.map((rule) => rule.id),
    addRules: rules(names, chrome.runtime.getURL("src/hand-over.html")),
  });
}

/** Lets one tab open the page that Viareto has left to it. */
async function pass(tabId) {
  const id = FOR_TABS + tabId;
  await chrome.declarativeNetRequest.updateSessionRules({
    removeRuleIds: [id],
    addRules: [
      {
        id,
        priority: 2,
        condition: { tabIds: [tabId], resourceTypes: ["main_frame"] },
        action: { type: "allow" },
      },
    ],
  });
  // The navigation starts at once, and the next click is a question again.
  setTimeout(
    () => chrome.declarativeNetRequest.updateSessionRules({ removeRuleIds: [id] }),
    1500,
  );
}

chrome.runtime.onMessage.addListener((message, sender, answer) => {
  if (sender.id !== chrome.runtime.id || !sender.tab) {
    return false;
  }
  const { id, incognito } = sender.tab;
  if (message.close) {
    chrome.tabs.remove(id);
    return false;
  }
  if (!message.link) {
    return false;
  }
  decide(message.link, incognito)
    .then(async (link) => {
      if (link !== null) {
        await pass(id);
      }
      answer({ link });
    })
    .catch(() => answer({ link: message.link }));
  return true;
});

/**
 * Any page can lead to `hand-over.html` with any address. Viareto hears only
 * of the named sites, as it does from the rules. A private window keeps its
 * links.
 */
async function decide(link, incognito) {
  return incognito || !isOn(await named(), link) ? link : ask(link);
}

/** Whether the user has allowed the program too. */
async function mayAsk() {
  return chrome.permissions.contains({ permissions: ["nativeMessaging"] });
}

// Firefox. A tab that has shown nothing yet closes when its link goes away.
const empty = new Set();
const opened = new Map();

async function hold(details) {
  const { tabId, url } = details;
  if (details.method !== "GET" || details.incognito || !(await mayAsk())) {
    return {};
  }
  if (!details.originUrl) {
    // It comes from the address bar or from another app, and stays.
    empty.delete(tabId);
    arrived(url);
    return {};
  }
  const link = await ask(url);
  if (link !== null) {
    empty.delete(tabId);
    opened.delete(tabId);
    return link === url ? {} : { redirectUrl: link };
  }
  if (empty.has(tabId) || details.timeStamp - (opened.get(tabId) ?? 0) < 1500) {
    chrome.tabs.remove(tabId);
  }
  return { cancel: true };
}

if (HOLDS) {
  // Firefox tells only about the sites that the user has allowed. The listener
  // has to be there at once, or a sleeping extension is not woken for it.
  const filter = { urls: ["*://*/*"], types: ["main_frame"] };
  chrome.webRequest.onBeforeRequest.addListener(hold, filter, ["blocking"]);
  chrome.tabs.onCreated.addListener((tab) => {
    empty.add(tab.id);
    if (tab.openerTabId !== undefined) {
      opened.set(tab.id, Date.now());
    }
  });
  chrome.tabs.onUpdated.addListener((id, change) => {
    if (change.status === "complete") {
      empty.delete(id);
    }
  });
  chrome.tabs.onRemoved.addListener((id) => {
    empty.delete(id);
    opened.delete(id);
  });
} else if (chrome.declarativeNetRequest) {
  chrome.permissions.onAdded.addListener(apply);
  chrome.permissions.onRemoved.addListener(apply);
  chrome.runtime.onInstalled.addListener(apply);
  chrome.runtime.onStartup.addListener(apply);
}
