// The page in Chromium that takes the place of a link while Viareto decides.

const TAKEN = "taken";
const link = location.hash.slice(1);

/** Gives the tab back what it had before the click. */
function leave() {
  if (history.length > 1) {
    history.back();
  } else {
    chrome.runtime.sendMessage({ close: true });
  }
}

if (history.state === TAKEN) {
  // The user came here again with the button Forward.
  leave();
} else {
  // The picker of Viareto can take any time.
  setTimeout(() => {
    document.body.textContent = "Viareto asks where this link opens.";
  }, 1000);
  const answer = await chrome.runtime.sendMessage({ link }).catch(() => null);
  const next = answer ? answer.link : link;
  if (next === null) {
    history.replaceState(TAKEN, "");
    leave();
  } else {
    location.replace(next);
  }
}
