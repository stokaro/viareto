// The links that have just left a tab.
//
// A double click asks twice. A page that leads to a named site by itself does
// it again when its tab comes back, without an end. Neither may fill another
// browser with tabs.

/** Two questions within this time come from one double click. */
const DOUBLE = 1000;

/** The same link leaves a tab this often in a minute, and then it stays. */
const SAME = 2;
const MINUTE = 60000;

/** So many links leave a tab in ten seconds. No user is that fast. */
const MANY = 10;
const RUSH = 10000;

export class Gone {
  #tabs = new Map();

  /**
   * Asks `question` about the link, unless the tab has the answer already.
   * Returns what the tab has to open, or null.
   */
  async ask(tab, link, question, now = Date.now()) {
    const before = (this.#tabs.get(tab) ?? []).filter((one) => now - one.at < MINUTE);
    const same = before.filter((one) => one.link === link);
    const last = same.at(-1);
    if (last && (last.isOpen || now - last.at < DOUBLE)) {
      return last.answer;
    }
    const rush = before.filter((one) => now - one.at < RUSH);
    if (same.length >= SAME || rush.length >= MANY) {
      return link;
    }
    const one = { link, at: now, isOpen: true, answer: question(link) };
    this.#tabs.set(tab, [...before, one]);
    let answer = link;
    try {
      answer = await one.answer;
      return answer;
    } finally {
      one.isOpen = false;
      if (answer !== null) {
        // It has not left, so the next click is a question again.
        this.#tabs.set(tab, this.#tabs.get(tab)?.filter((other) => other !== one) ?? []);
      }
    }
  }

  /** The tab is closed. */
  forget(tab) {
    this.#tabs.delete(tab);
  }
}
