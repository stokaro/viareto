import assert from "node:assert/strict";
import test from "node:test";

import { call } from "../src/ask.js";
import { Gone } from "../src/gone.js";
import { host, isOn, pattern, rules, sites } from "../src/sites.js";

test("a site is what the user types without the rest of an address", () => {
  for (const [text, expected] of [
    ["example.com", "example.com"],
    ["  WWW.Example.com/start?x=1 ", "example.com"],
    ["https://docs.example.com:8080/", "docs.example.com"],
    ["*.example.com", "example.com"],
    ["bücher.example", "xn--bcher-kva.example"],
    ["localhost", "localhost"],
    ["", null],
    ["example", null],
    ["two words.example", null],
    ["ftp://example.com", null],
    ["javascript:alert(1)", null],
  ]) {
    assert.equal(host(text), expected, text);
  }
});

test("the list is the list of permissions", () => {
  const origins = [pattern("b.example"), pattern("a.example"), pattern("a.example"), "*://*/*"];
  assert.deepEqual(sites(origins), ["a.example", "b.example"]);
  assert.deepEqual(sites(undefined), []);
});

test("only an address on a named site is a question", () => {
  const names = ["a.example", "localhost"];
  for (const address of ["https://a.example/", "http://b.A.example:8080/x", "http://localhost:1/"]) {
    assert.ok(isOn(names, address), address);
  }
  for (const address of [
    "https://ba.example/",
    "https://a.example.org/",
    "https://other.example/#https://a.example/",
    "javascript:alert('a.example')",
    "ftp://a.example/",
    "a.example",
    "",
  ]) {
    assert.ok(!isOn(names, address), address);
  }
});

test("a rule leads its site and nothing else to the page that asks", () => {
  const [rule, other] = rules(["a.example", "b-c.example"], "chrome-extension://id/page.html");
  assert.notEqual(rule.id, other.id);
  const matches = (link) => new RegExp(rule.condition.regexFilter).test(link);
  for (const link of [
    "https://a.example/",
    "http://www.a.example:8080/x?y#z",
    "https://a.example?x",
  ]) {
    assert.ok(matches(link), link);
  }
  for (const link of [
    "https://ba.example/",
    "https://a.example.org/",
    "https://aXexample/",
    "https://b.example/?u=https://a.example/",
    "https://b.example/a.example/",
  ]) {
    assert.ok(!matches(link), link);
  }
  assert.equal(rule.action.redirect.regexSubstitution, "chrome-extension://id/page.html#\\0");
  assert.deepEqual(rule.condition.resourceTypes, ["main_frame"]);
  assert.deepEqual(rule.condition.requestMethods, ["get"]);
});

/** The other end of the connection to the program. */
class Port {
  constructor(answers, ends = false) {
    this.sent = [];
    this.isOpen = true;
    const event = () => {
      const listeners = [];
      return { addListener: (one) => listeners.push(one), say: (it) => listeners.forEach((one) => one(it)) };
    };
    this.onMessage = event();
    this.onDisconnect = event();
    this.postMessage = (message) => {
      this.sent.push(message);
      setTimeout(() => {
        answers.forEach((answer) => this.onMessage.say(answer));
        if (ends) {
          this.onDisconnect.say(this);
        }
      });
    };
    this.disconnect = () => (this.isOpen = false);
  }
}

globalThis.chrome = { runtime: { lastError: { message: "no such program" } } };

test("the last answer counts, and the connection ends with it", async () => {
  const port = new Port([{ answer: "wait" }, { answer: "leave" }]);
  assert.deepEqual(await call({ ask: "link" }, () => port), { answer: "leave" });
  assert.deepEqual(port.sent, [{ ask: "link" }]);
  assert.equal(port.isOpen, false);
});

test("whatever goes wrong is an answer too", async () => {
  const gone = await call({}, () => new Port([], true));
  assert.deepEqual(gone, { answer: "failed", why: "no such program" });
  const refused = await call({}, () => {
    throw new Error("not allowed");
  });
  assert.deepEqual(refused, { answer: "failed", why: "not allowed" });
  const silent = await call({}, () => new Port([]));
  assert.deepEqual(silent, { answer: "failed", why: "no answer" });
});

test("a double click is one question", async () => {
  const gone = new Gone();
  let asked = 0;
  const leave = async () => ((asked += 1), null);
  const answers = [gone.ask(1, "a", leave, 0), gone.ask(1, "a", leave, 200)];
  assert.deepEqual(await Promise.all(answers), [null, null]);
  assert.equal(await gone.ask(1, "a", leave, 900), null);
  assert.equal(asked, 1);
  // Another tab and another link are other questions.
  await gone.ask(2, "a", leave, 300);
  await gone.ask(1, "b", leave, 300);
  assert.equal(asked, 3);
});

test("a click while the user is asked is no other question", async () => {
  const gone = new Gone();
  let say;
  const first = gone.ask(1, "a", () => new Promise((done) => (say = done)), 0);
  const second = gone.ask(1, "a", () => assert.fail("asked again"), 30000);
  say("a?clean");
  assert.deepEqual(await Promise.all([first, second]), ["a?clean", "a?clean"]);
});

test("a page that goes to a site by itself comes to an end", async () => {
  const gone = new Gone();
  const leave = async () => null;
  assert.equal(await gone.ask(1, "a", leave, 0), null);
  assert.equal(await gone.ask(1, "a", leave, 5000), null);
  assert.equal(await gone.ask(1, "a", leave, 10000), "a");
  assert.equal(await gone.ask(1, "a", leave, 70000), null, "a minute later");
  for (let at = 0; at < 10; at += 1) {
    assert.equal(await gone.ask(2, `link ${at}`, leave, at), null);
  }
  assert.equal(await gone.ask(2, "link 10", leave, 10), "link 10");
  gone.forget(2);
  assert.equal(await gone.ask(2, "link 11", leave, 11), null);
});

test("a link that stays can be asked about again", async () => {
  const gone = new Gone();
  const stay = async (link) => link;
  for (let at = 0; at < 5; at += 1) {
    assert.equal(await gone.ask(1, "a", stay, at * 2000), "a");
  }
  const breaks = () => Promise.reject(new Error("broken"));
  await assert.rejects(gone.ask(1, "b", breaks, 0));
});
