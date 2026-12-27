// The page in Chromium that takes the place of a link while Viareto decides.

const TAKEN = "taken";

/** The address of a web page, or null. Any page can lead here with any text. */
function web(text) {
  try {
    const url = new URL(text);
    return url.protocol === "http:" || url.protocol === "https:" ? url.href : null;
  } catch {
    return null;
  }
}

const link = web(location.hash.slice(1));

/** Gives the tab back what it had before the click. */
function leave() {
  if (history.length > 1) {
    history.back();
  } else {
    chrome.runtime.sendMessage({ close: true });
  }
}

if (link === null || history.state === TAKEN) {
  // The user came here again with the button Forward, or nothing is here.
  leave();
} else {
  // The picker of Viareto can take any time.
  setTimeout(() => {
    document.body.textContent = "Viareto asks where this link opens.";
  }, 1000);
  const answer = await chrome.runtime.sendMessage({ link }).catch(() => null);
  const next = answer ? answer.link && web(answer.link) : link;
  if (next === null) {
    history.replaceState(TAKEN, "");
    leave();
  } else {
    location.replace(next);
  }
}
