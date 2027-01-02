// Opens the built site in Chrome, through the same server as on Cloudflare, and
// checks what a reader does with it.
//
//   npm run build && npm run check:browser
//
// CHROME names the browser. Without it the installed Google Chrome is used.
// SCREENSHOTS=folder also takes pictures.

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { chromium } from 'playwright-core';
import { pages } from './facts.mjs';

const port = 4331;
const site = `http://127.0.0.1:${port}`;
const root = new URL('../', import.meta.url);
const server = spawn('node', ['node_modules/wrangler/bin/wrangler.js', 'dev', '--local', '--ip', '127.0.0.1',
  '--port', String(port), '--show-interactive-dev-session=false'],
  { cwd: root, stdio: ['ignore', 'ignore', 'inherit'], env: { ...process.env, WRANGLER_SEND_METRICS: 'false', WRANGLER_HIDE_BANNER: 'true' } });

const paths = (await pages()).filter(({ name }) => name !== '404.md')
  .map(({ name }) => `/${name.replace(/(^|\/)?index\.mdx?$|\.mdx?$/, '$1')}/`.replace('//', '/')).sort();
const axe = await readFile(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8');
const tabOf = { darwin: 'macOS', win32: 'Windows', linux: 'Linux' };
let browser;

try {
  for (let left = 120; ; left -= 1) {
    if (await fetch(site).then((answer) => answer.ok, () => false)) break;
    assert.ok(left > 0, 'the server does not answer');
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: 'chrome' });
  const context = await browser.newContext({ baseURL: site, reducedMotion: 'reduce' });
  const errors = [];
  const open = async () => {
    const page = await context.newPage();
    watch(page);
    return page;
  };
  const watch = (page) => {
    page.on('pageerror', (error) => errors.push(`${page.url()}: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error') errors.push(`${page.url()}: ${message.text().slice(0, 200)}`);
    });
    page.on('request', (request) => {
      if (!request.url().startsWith(site) && !request.url().startsWith('data:')) errors.push(`a request to ${request.url()}`);
    });
  };
  const page = await open();
  const shot = async (page, name) => {
    if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/${name}.png` });
  };

  // Four pages at a time.
  const left = [...paths];
  await Promise.all(Array.from({ length: 4 }, async () => {
    const page = await open();
    for (let path = left.shift(); path; path = left.shift()) {
      await page.setViewportSize({ width: 1280, height: 900 });
      const answer = await page.goto(path);
      assert.equal(answer.status(), 200, path);
      assert.equal(new URL(page.url()).pathname, path, 'the address stays');
      assert.match(answer.headers()['content-security-policy'] ?? '', /default-src 'self'/, 'the headers are there');
      assert.equal(await page.locator('h1').count(), 1, `${path} has one title`);
      const canonical = await page.locator('link[rel=canonical]').getAttribute('href');
      assert.equal(canonical, `https://docs.viareto.com${path}`);
      const early = await page.locator('link[rel=preload][as=font]').evaluateAll((links) => links.map((link) => link.href).sort());
      const used = await page.evaluate(async () => {
        await document.fonts.ready;
        return performance.getEntriesByType('resource').map(({ name }) => name).filter((name) => name.endsWith('.woff2')).sort();
      });
      assert.equal(early.length, 2, `${path} asks for its fonts at once`);
      assert.deepEqual(used, early, `${path} loads each font once`);
      for (const width of [1280, 390]) {
        await page.setViewportSize({ width, height: 900 });
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${path} fits into ${width}`);
      }
    }
    await page.close();
  }));
  console.log(`${paths.length} pages open at their addresses and fit on a phone.`);

  // Both color schemes, on pages with each kind of content.
  await Promise.all(['light', 'dark'].map(async (colorScheme) => {
    const page = await open();
    await page.emulateMedia({ colorScheme });
    for (const path of ['/', '/start/install/', '/guides/rules/', '/guides/rule-examples/', '/editions/mac/', '/reference/keys/', '/reference/command-line/']) {
      await page.setViewportSize({ width: 1280, height: 900 });
      await page.goto(path, { waitUntil: 'networkidle' });
      await page.evaluate(axe);
      const { violations } = await page.evaluate(() => axe.run({ runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] }));
      for (const { id, nodes: all } of violations) {
        // Starlight's search button also shows its keys, which a screen reader gets as such.
        const nodes = all.filter(({ target }) => !(id === 'label-content-name-mismatch' && String(target).startsWith('button[data-open-modal')));
        if (nodes.length) errors.push(`${path} ${colorScheme}: ${id} ${nodes.slice(0, 2).map((node) => node.target)}`);
      }
      await shot(page, `${path.replaceAll('/', '-').replace(/^-|-$/g, '') || 'home'}-${colorScheme}`);
    }
    await page.close();
  }));

  // A browser keeps the fonts, so the next page has them at its first paint.
  await page.goto('/');
  for (const font of await page.locator('link[rel=preload][as=font]').evaluateAll((links) => links.map((link) => link.href))) {
    const answer = await context.request.get(font);
    assert.equal(answer.headers()['cache-control'], 'public, max-age=31536000, immutable', font);
  }

  // When the fonts and the pictures are late, the text does not move as they arrive.
  await Promise.all(['/', '/guides/rules/', '/reference/settings/', '/start/default-browser/'].map(async (path) => {
    const page = await open();
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.route(/\.(woff2|webp)$/, async (route) => {
      await new Promise((resolve) => setTimeout(resolve, 1500));
      await route.continue();
    });
    await page.addInitScript(() => {
      globalThis.moved = 0;
      new PerformanceObserver((list) => { for (const { value } of list.getEntries()) globalThis.moved += value; })
        .observe({ type: 'layout-shift', buffered: true });
    });
    await page.goto(path);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(300);
    const { moved, painted, loaded } = await page.evaluate(() => ({
      moved: globalThis.moved,
      painted: performance.getEntriesByName('first-contentful-paint')[0].startTime,
      loaded: Math.min(...performance.getEntriesByType('resource').filter(({ name }) => name.endsWith('.woff2')).map(({ responseEnd }) => responseEnd)),
    }));
    assert.ok(painted < loaded, `${path} shows its text before the fonts are there`);
    assert.ok(moved < 0.01, `${path} moves by ${moved.toFixed(4)} when its fonts and pictures arrive`);
    await page.close();
  }));

  // The head of a long table stays below the header of the site.
  await Promise.all([1280, 390].map(async (width) => {
    const page = await open();
    await page.setViewportSize({ width, height: 700 });
    for (const path of ['/reference/command-line/', '/reference/services/', '/reference/settings-file/', '/reference/conditions/']) {
      await page.goto(path);
      const { head, edge, top, bottom } = await page.evaluate(() => {
        const tables = [...document.querySelectorAll('.sl-markdown-content table')];
        const table = tables.reduce((a, b) => (b.offsetHeight > a.offsetHeight ? b : a));
        scrollTo({ top: scrollY + table.getBoundingClientRect().top + table.offsetHeight / 2 - 200, behavior: 'instant' });
        const bars = [...document.querySelectorAll('header.header, mobile-starlight-toc nav')].map((bar) => bar.getBoundingClientRect().bottom);
        const box = table.getBoundingClientRect();
        return { head: table.querySelector('th').getBoundingClientRect().top, edge: Math.max(...bars), top: box.top, bottom: box.bottom };
      });
      assert.ok(top < edge - 20 && bottom > edge + 60, `${path} at ${width}: the page is in the middle of the table`);
      assert.ok(Math.abs(head - edge) <= 2, `${path} at ${width}: the head is at ${head}, the header ends at ${edge}`);
    }
    await shot(page, `table-${width}`);
    await page.close();
  }));
  console.log('The fonts come early and move nothing, and the heads of tables stay in view.');

  // The search works only in the built site.
  await page.goto('/');
  await page.locator('site-search button[data-open-modal]').click();
  await page.locator('site-search input').fill('private window');
  await page.locator('.pagefind-ui__result-link').first().waitFor();
  assert.ok((await page.locator('.pagefind-ui__result-link').allInnerTexts()).some((text) => /private windows/i.test(text)));
  await page.keyboard.press('Escape');

  // The tabs are in step, on a page and between pages, and a choice stays.
  await page.goto('/start/default-browser/');
  assert.equal(await page.locator('.picture [role=tab][aria-selected=true]').innerText(), tabOf[process.platform]);
  await page.getByRole('tab', { name: 'Windows' }).first().click();
  assert.equal(await page.locator('.picture [role=tab][aria-selected=true]').innerText(), 'Windows');
  await page.goto('/guides/rules/');
  const shown = page.locator('.picture .shot img:visible').first();
  assert.match(await shown.getAttribute('alt'), /On Windows\.$/);

  // A picture follows the colors of the page, and a click shows it in its full
  // size without leaving the page.
  const light = await shown.getAttribute('src');
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.reload();
  const dark = await page.locator('.picture .shot img:visible').first().getAttribute('src');
  assert.notEqual(dark, light, 'the dark page has its own pictures');
  await page.emulateMedia({ colorScheme: 'light' });
  await page.reload();
  await page.locator('.picture .shot:visible').first().click();
  const large = page.locator('dialog.large-picture');
  assert.ok(await large.isVisible());
  assert.equal(await large.locator('img').getAttribute('src'), light);
  const { x, width } = await large.boundingBox();
  assert.ok(Math.abs(x - (page.viewportSize().width - x - width)) < 3, 'it is in the middle');
  await shot(page, 'large-picture');
  await page.keyboard.press('Escape');
  assert.ok(!(await large.isVisible()));
  assert.equal(new URL(page.url()).pathname, '/guides/rules/');

  // A phone has the pages behind a button.
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  await shot(page, 'phone');
  await page.getByRole('button', { name: 'Menu' }).click();
  await page.locator('nav.sidebar a[href="/guides/rules/"]').click();
  await page.waitForURL('**/guides/rules/');

  assert.deepEqual(errors, []);
  // Chrome reports this one as an error, so it comes last.
  const missing = await page.goto('/no-such-page/');
  assert.equal(missing.status(), 404);
  assert.match(await page.locator('main').innerText(), /This page isn.t here/);
  const plain = await context.request.get('/guides/rules', { maxRedirects: 0 });
  assert.equal(plain.status(), 307, 'an address without the last slash leads to the page');
  console.log('The search, the tabs, the pictures, the menu on a phone, both color schemes, and missing pages work.');
} finally {
  await browser?.close();
  server.kill();
}
