import assert from 'node:assert/strict';
import { test } from 'node:test';
import { anchors, problems } from './check-links.mjs';

const page = (html) => anchors(html);
const found = (pages, files = []) => problems(new Map(Object.entries(pages)), async (path) => files.includes(path));

test('links to pages, places, files, and other sites are fine', async () => {
  const pages = {
    '/': page('<a href="/a/#x">a</a> <a href="https://example.com/">b</a> <img src="/i.webp">'),
    '/a/': page('<h2 id="x">x</h2> <a href="../">up</a> <a href="mailto:a@example.com">m</a>'),
  };
  assert.deepEqual(await found(pages, ['/i.webp']), []);
});

test('a missing page, place, or file is a problem', async () => {
  const pages = { '/': page('<a href="/b/">b</a> <a href="/#y">y</a> <img src="/i.webp"> <p id="z"><p id="z">') };
  assert.equal((await found(pages)).length, 4);
});
