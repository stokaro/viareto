// The button in the toolbar and the two commands in the context menu.
//
// The address of the page comes with the click (the permission "activeTab"),
// and the menu hands over the address of a link. Nothing reads the page.
// `pages.js` has the links that go to Viareto without a command.

import { command, original } from "./address.js";
import "./pages.js";

const LINK = "link";
const PAGE = "page";

/** Hands the address to Viareto. The tab keeps its page. */
async function send(tab, address) {
  const link = original(address);
  if (link === null) {
    await refuse(tab);
    return;
  }
  await chrome.tabs.update(tab?.id, { url: command(link) });
}

/** Says on the button that there is nothing to send, until the page changes. */
async function refuse(tab) {
  const tabId = tab?.id;
  await chrome.action.setBadgeText({ tabId, text: "!" });
  await chrome.action.setTitle({
    tabId,
    title: "Only this browser can open this page",
  });
}

// A browser keeps the commands, so they are made once for each version.
chrome.runtime.onInstalled.addListener(async () => {
  await chrome.contextMenus.removeAll();
  chrome.contextMenus.create({
    id: LINK,
    title: "Open Link with Viareto",
    contexts: ["link"],
  });
  chrome.contextMenus.create({
    id: PAGE,
    title: "Open Page with Viareto",
    contexts: ["page"],
  });
});

chrome.contextMenus.onClicked.addListener((info, tab) =>
  send(tab, info.menuItemId === LINK ? info.linkUrl : info.pageUrl),
);

chrome.action.onClicked.addListener((tab) => send(tab, tab.url));
