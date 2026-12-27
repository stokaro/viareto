// The links that have just left a tab.
//
// A double click asks twice. A page that leads to a named site by itself does
// it again when its tab comes back, without an end. Neither may fill another
// browser with tabs.

/**
 * A question so soon after the last answer comes from the second half of a
 * double click. A slow computer can take long for the first half.
 */
const DOUBLE = 1000;

/** The same link leaves a tab this often in a minute, and then it stays. */
const SAME = 2;
const MINUTE = 60000;

/** So many links leave a tab in ten seconds. No user is that fast. */
const MANY = 10;
const RUSH = 10000;

export class Gone {
  #tabs = new Map();
  #clock;

  constructor(clock = Date.now) {
    this.#clock = clock;
  }

  /**
   * Asks `question` about the link, unless the tab has the answer already.
   * Returns what the tab has to open, or null.
   */
  async ask(tab, link, question) {
    const now = this.#clock();
    const before = (this.#tabs.get(tab) ?? []).filter((one) => now - one.at < MINUTE);
    const same = before.filter((one) => one.link === link);
    const last = same.at(-1);
    if (last && now - last.end < DOUBLE) {
      return last.answer;
    }
    const rush = before.filter((one) => now - one.at < RUSH);
    if (same.length >= SAME || rush.length >= MANY) {
      return link;
    }
    const one = { link, at: now, end: Infinity, answer: question(link) };
    this.#tabs.set(tab, [...before, one]);
    let answer = link;
    try {
      answer = await one.answer;
      return answer;
    } finally {
      one.end = this.#clock();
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
