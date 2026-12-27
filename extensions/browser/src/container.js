// Opens links in a container of Firefox.
//
// Viareto starts Firefox with `ext+viareto:` and a number, and Firefox shows
// this page. The program of Viareto has the links for the number, once. Any
// web page can lead here with a number of its own, and gets nothing.

const HOST = "com.stokaro.viareto";

/** The program answers at once, because nobody is asked. */
const PATIENCE = 5000;

/** Asks the program over one connection, a message at a time. */
function connection() {
  const port = chrome.runtime.connectNative(HOST);
  return (message) =>
    new Promise((done, failed) => {
      const late = setTimeout(() => failed(new Error("no answer")), PATIENCE);
      const listen = (answer) => {
        clearTimeout(late);
        port.onMessage.removeListener(listen);
        done(answer);
      };
      port.onMessage.addListener(listen);
      port.onDisconnect.addListener(() => failed(new Error("it ended")));
      port.postMessage(message);
    });
}

/** Opens each link in a tab behind this one. Without links it is an empty tab. */
async function open({ links, container, background }) {
  const { index, windowId } = await chrome.tabs.getCurrent();
  const cookieStoreId = `firefox-container-${container}`;
  const tabs = links.length > 0 ? links.map((url) => ({ url })) : [{}];
  for (const [at, tab] of tabs.entries()) {
    const place = { ...tab, windowId, index: index + 1 + at, active: at === 0 && !background };
    try {
      await chrome.tabs.create({ ...place, cookieStoreId });
    } catch (error) {
      if (at === 0) {
        // Nothing is open, so Viareto opens the links without the container.
        throw error;
      }
      await chrome.tabs.create(place);
    }
  }
}

/** Closes this tab, but not the window with it. */
async function leave() {
  for (let left = 40; left > 0; left -= 1) {
    const { id, windowId } = await chrome.tabs.getCurrent();
    if ((await chrome.tabs.query({ windowId })).length > 1) {
      await chrome.tabs.remove(id);
      return;
    }
    await new Promise((done) => setTimeout(done, 250));
  }
  document.body.textContent = "Nothing waits here any more. You can close this tab.";
}

try {
  const token = decodeURIComponent(location.hash.slice(1)).replace(/^ext\+viareto:/, "");
  const call = connection();
  const parcel = await call({ ask: "container", token });
  if (parcel.answer === "open") {
    const error = await open(parcel).then(
      () => null,
      (error) => error.message,
    );
    await call({ ask: "opened", error });
  }
} catch (error) {
  // Viareto notices that nobody has fetched the links, and opens them itself.
  console.warn(error);
}
await leave();
