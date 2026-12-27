// The question about a link that was clicked on a page, and its answer.
//
// The browser starts the program of Viareto for each question. It passes the
// question on to the application and brings the answer. Whatever goes wrong,
// the page opens its link, so that no click is lost.

const HOST = "com.stokaro.viareto";

/** The page opens its link when it has heard nothing for this long. */
const PATIENCE = 2000;

/** A number for this profile. Viareto learns from it which profile asks. */
async function install() {
  const { install } = await chrome.storage.local.get("install");
  if (install) {
    return install;
  }
  const made = crypto.randomUUID();
  await chrome.storage.local.set({ install: made });
  return made;
}

/** Sends one message to Viareto. The last answer counts. */
export function call(message, connect = (name) => chrome.runtime.connectNative(name)) {
  return new Promise((done) => {
    let port = null;
    const finish = (answer) => {
      clearTimeout(timer);
      port?.disconnect();
      done(answer);
    };
    const failed = (why) => finish({ answer: "failed", why });
    let timer = setTimeout(() => failed("no answer"), PATIENCE);
    try {
      port = connect(HOST);
    } catch (error) {
      failed(error.message);
      return;
    }
    port.onMessage.addListener((answer) => {
      if (answer.answer === "wait") {
        // The user has the question on the screen and takes any time.
        clearTimeout(timer);
        return;
      }
      finish(answer);
    });
    port.onDisconnect.addListener(() => failed(chrome.runtime.lastError?.message ?? "it ended"));
    port.postMessage(message);
  });
}

/**
 * Asks where a link goes. Returns the address that the tab has to open, or
 * null when it keeps what it has. `container` is the number of the one in
 * Firefox that the page is in.
 */
export async function ask(link, container) {
  const id = await install();
  // The program can start late. When the page has given up, it opens its link
  // itself, and nobody else may.
  const until = Date.now() + PATIENCE;
  const place = container ? { container: Number(container) } : {};
  const answer = await call({ ask: "link", link, install: id, until, ...place });
  switch (answer.answer) {
    case "leave":
      return null;
    case "stay":
      return answer.link;
    default:
      return link;
  }
}

/** Says that a link has arrived here from outside of a page. */
export async function arrived(link) {
  await call({ ask: "arrived", link, install: await install() });
}

/** The sites that the rules of Viareto send elsewhere, or null. */
export async function proposed() {
  const answer = await call({ ask: "sites" });
  return answer.answer === "sites" ? answer.sites : null;
}
