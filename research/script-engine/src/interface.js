// What a script sees. Every engine runs this file first, so the classes
// behave the same in each. `host` is the only function from outside: it
// takes texts and returns a text or nothing.
((host, link, appId, appName) => {
  "use strict";
  const PARTS = ["href", "origin", "protocol", "username", "password", "host",
    "hostname", "port", "pathname", "search", "hash"];
  const { parse, stringify } = JSON;
  const read = (json) => (json == null ? null : parse(json));
  // Half of a surrogate pair cannot leave the engine.
  const text = (value) => `${value}`.toWellFormed();

  let owned = null;

  class URLSearchParams {
    #pairs = [];
    #changed = null;

    constructor(init = "") {
      if (owned !== null) {
        this.#changed = owned;
        owned = null;
      }
      if (init !== null && (typeof init === "object" || typeof init === "function")) {
        if (typeof init[Symbol.iterator] === "function") {
          for (const pair of init) {
            const [...both] = pair;
            if (both.length !== 2) throw new TypeError("Each parameter needs a name and a value");
            this.#pairs.push([text(both[0]), text(both[1])]);
          }
        } else {
          for (const key of Object.keys(init)) this.#pairs.push([text(key), text(init[key])]);
        }
      } else {
        this.#pairs = read(host("query", text(init).replace(/^\?/, "")));
      }
    }

    // For the URL that owns the parameters.
    static read(params, search) {
      params.#pairs = read(host("query", search.replace(/^\?/, "")));
    }

    #tell() {
      this.#changed?.(this.toString());
    }

    get size() { return this.#pairs.length; }
    append(name, value) {
      this.#pairs.push([text(name), text(value)]);
      this.#tell();
    }
    delete(name, value) {
      name = text(name);
      if (value !== undefined) value = text(value);
      this.#pairs = this.#pairs.filter(([n, v]) =>
        n !== name || (value !== undefined && v !== value));
      this.#tell();
    }
    get(name) {
      name = text(name);
      return this.#pairs.find(([n]) => n === name)?.[1] ?? null;
    }
    getAll(name) {
      name = text(name);
      return this.#pairs.filter(([n]) => n === name).map(([, v]) => v);
    }
    has(name, value) {
      name = text(name);
      if (value !== undefined) value = text(value);
      return this.#pairs.some(([n, v]) => n === name && (value === undefined || v === value));
    }
    set(name, value) {
      name = text(name);
      value = text(value);
      const first = this.#pairs.findIndex(([n]) => n === name);
      if (first < 0) {
        this.#pairs.push([name, value]);
      } else {
        this.#pairs = this.#pairs.filter(([n], index) => n !== name || index === first);
        this.#pairs[first] = [name, value];
      }
      this.#tell();
    }
    sort() {
      this.#pairs.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
      this.#tell();
    }
    forEach(callback, self) {
      for (let i = 0; i < this.#pairs.length; i++) {
        const [name, value] = this.#pairs[i];
        callback.call(self, value, name, this);
      }
    }
    *entries() {
      for (let i = 0; i < this.#pairs.length; i++) yield [...this.#pairs[i]];
    }
    *keys() { for (const [name] of this.entries()) yield name; }
    *values() { for (const [, value] of this.entries()) yield value; }
    [Symbol.iterator]() { return this.entries(); }
    toString() { return host("form", stringify(this.#pairs)); }
    get [Symbol.toStringTag]() { return "URLSearchParams"; }
  }
  const readParams = URLSearchParams.read;
  delete URLSearchParams.read;

  class URL {
    #parts;
    #params;

    constructor(url, base) {
      const parts = read(base === undefined
        ? host("parse", text(url))
        : host("parse", text(url), text(base)));
      if (parts === null) throw new TypeError(`Not a valid URL: ${url}`);
      this.#parts = parts;
      owned = (query) => { this.#change("search", query, true); };
      this.#params = new URLSearchParams(parts[9]);
    }

    static canParse(url, base) { return URL.parse(url, base) !== null; }
    static parse(url, base) {
      try { return new URL(url, base); } catch { return null; }
    }

    static {
      PARTS.forEach((part, index) => {
        const property = {
          configurable: true,
          enumerable: true,
          get() { return this.#parts[index]; },
        };
        if (part !== "origin") {
          property.set = function (value) { this.#change(part, text(value), false); };
        }
        Object.defineProperty(this.prototype, part, property);
      });
    }

    #change(part, value, fromParams) {
      const parts = read(host("set", this.#parts[0], part, value));
      if (parts === null) {
        // As in browsers, only a wrong href is an error.
        if (part === "href") throw new TypeError(`Not a valid URL: ${value}`);
        return;
      }
      this.#parts = parts;
      if (!fromParams && (part === "href" || part === "search")) {
        readParams(this.#params, parts[9]);
      }
    }

    // The standard keeps web links on the schemes of the web.
    setAnyProtocol(scheme) {
      const href = host("scheme", this.#parts[0], text(scheme));
      if (href == null) throw new TypeError(`Not a valid scheme: ${scheme}`);
      this.href = href;
    }

    get searchParams() { return this.#params; }
    toString() { return this.#parts[0]; }
    toJSON() { return this.#parts[0]; }
    get [Symbol.toStringTag]() { return "URL"; }
  }

  const lines = [];
  const show = (value) => {
    if (typeof value === "string") return value;
    if (value instanceof Error) return `${value}`;
    if (value instanceof URL || value instanceof URLSearchParams) return value.toString();
    if (typeof value === "object" && value !== null) {
      try { return stringify(value) ?? `${value}`; } catch { return "[object]"; }
    }
    return String(value);
  };
  const log = (...values) => { lines.push(text(values.map(show).join(" "))); };

  const define = (name, value) => Object.defineProperty(globalThis, name, {
    configurable: true, writable: true, enumerable: false, value,
  });
  const context = {
    url: new URL(link),
    sourceApp: appId === null ? undefined : Object.freeze({ id: appId, name: appName }),
  };
  define("$", context);
  define("URL", URL);
  define("URLSearchParams", URLSearchParams);
  define("console", { log, info: log, debug: log, warn: log, error: log });
  define("crypto", { randomUUID: () => host("uuid") });

  // Called after the script. A text is as good as a URL.
  return () => stringify([text(context.url), lines]);
})
