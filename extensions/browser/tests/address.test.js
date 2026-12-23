import assert from "node:assert/strict";
import test from "node:test";

import { command, original } from "../src/address.js";

const PAGE = "https://example.com/a%20b?x=1&y=ü#part";
const ENCODED = encodeURIComponent(PAGE);

test("a web address stays as it is", () => {
  for (const address of [PAGE, "http://localhost:3000/", "HTTPS://EXAMPLE.com"]) {
    assert.equal(original(address), address);
  }
});

test("the reader mode has the address of the page", () => {
  for (const address of [
    `about:reader?url=${ENCODED}`,
    `read://https_example.com/?url=${ENCODED}`,
    `chrome-distiller://9b7f_1/?time=12&title=A&url=${ENCODED}`,
    `view-source:${PAGE}`,
  ]) {
    assert.equal(original(address), PAGE, address);
  }
});

test("other pages stay in this browser", () => {
  for (const address of [
    undefined,
    "",
    "about:blank",
    "about:reader",
    "about:reader?url=about%3Aconfig",
    "chrome://settings/",
    "chrome-extension://abc/page.html?url=https%3A%2F%2Fexample.com%2F",
    "file:///etc/passwd",
    "javascript:alert(1)",
    "mailto:someone@example.com",
    "viareto:open?url=https%3A%2F%2Fexample.com%2F",
  ]) {
    assert.equal(original(address), null, address);
  }
});

test("the command carries the whole address", () => {
  const text = command(PAGE);
  // The tests of crates/core/src/scheme.rs read the same text.
  assert.equal(
    text,
    "viareto:open?url=https%3A%2F%2Fexample.com%2Fa%2520b%3Fx%3D1%26y%3D%C3%BC%23part&from=extension",
  );
  assert.ok(text.startsWith("viareto:open?"));
  assert.ok(!text.includes("#"));
  const parameters = new URL(text).searchParams;
  assert.deepEqual([...parameters.keys()], ["url", "from"]);
  assert.equal(parameters.get("url"), PAGE);
  assert.equal(parameters.get("from"), "extension");
});
