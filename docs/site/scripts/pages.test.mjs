import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { browsers, commands, labels, pages, policies, services } from './facts.mjs';

const all = await pages();

test('bold text is a label of the program, or begins a paragraph', async () => {
  const known = await labels();
  assert.ok(known.length > 1000, 'the messages were not read');
  for (const { name, text } of all) {
    for (const [, bold] of text.matchAll(/\*\*([^*\n]+)\*\*/g)) {
      // "**On a Mac:** …" and "**One thing.** …" are the beginning of a paragraph.
      if (/[.:,?]$/.test(bold)) continue;
      assert.ok(known.some((label) => label.test(bold)), `${name}: the program has no "${bold}"`);
    }
  }
});

test('the commands on the pages exist, and the reference has all of them', async () => {
  const known = await commands();
  assert.ok(known.length > 30, 'the commands were not read');
  const first = new Set(known.map((command) => command.split(' ')[0]));
  for (const { name, text } of all) {
    for (const [, command] of text.matchAll(/viareto-cli ([a-z][a-z-]*)/g)) {
      assert.ok(first.has(command), `${name}: viareto-cli has no "${command}"`);
    }
  }
  const { text } = all.find(({ name }) => name.endsWith('command-line.md'));
  for (const command of known) {
    assert.ok(new RegExp(`\`viareto-cli ${command}[ \`]`).test(text), `the reference does not have "${command}"`);
  }
});

test('the page about policies has all of them and no other', async () => {
  const { text } = all.find(({ name }) => name.endsWith('policies.md'));
  const table = text.slice(text.indexOf('## The policies'), text.indexOf('Each "Allow"'));
  const named = [...table.matchAll(/^\| `(\w+)`/gm)].map((match) => match[1]);
  assert.deepEqual(named, await policies());
});

/** The cells of a table in Markdown, without its head. */
const rows = (text) => text.trim().split('\n').filter((line) => line.startsWith('|')).slice(2)
  .map((line) => line.split('|').slice(1, -1).map((cell) => cell.trim()));
const between = (text, first, last) => text.slice(text.indexOf(first), last ? text.indexOf(last) : undefined);

// The name of a row in the list of browsers, for each key of the program.
const browserNames = {
  'Google Chrome, with Beta, Dev, and Canary': ['chrome', 'chrome-beta', 'chrome-dev', 'chrome-canary'],
  Chromium: ['chromium'],
  'Microsoft Edge, with Beta, Dev, and Canary': ['edge', 'edge-beta', 'edge-dev', 'edge-canary'],
  'Brave, with Beta and Nightly': ['brave', 'brave-beta', 'brave-nightly'],
  'Brave Origin': ['brave-origin'],
  'Brave Origin Beta and Nightly': ['brave-origin-beta', 'brave-origin-nightly'],
  Vivaldi: ['vivaldi'],
  'Vivaldi Snapshot': ['vivaldi-snapshot'],
  'Firefox, with Developer Edition and Nightly': ['firefox', 'firefox-developer', 'firefox-nightly'],
  LibreWolf: ['librewolf'],
  Waterfox: ['waterfox'],
  Zen: ['zen'],
  Floorp: ['floorp'],
  'Yandex Browser': ['yandex'],
  Ulaa: ['ulaa'],
  Helium: ['helium'],
  Comet: ['comet'],
  Whale: ['whale'],
  Aloha: ['aloha'],
  'Cốc Cốc': ['coccoc'],
  Thorium: ['thorium'],
  Ecosia: ['ecosia'],
  FireDragon: ['firedragon'],
  'Pale Moon on the Mac': ['pale-moon'],
  'Pale Moon on Windows': ['pale-moon-windows'],
  'Opera, with GX, Beta, and Developer': ['opera', 'opera-gx', 'opera-beta', 'opera-developer'],
  Wavebox: ['wavebox'],
  Arc: ['arc'],
  Dia: ['dia'],
  'Mullvad Browser': ['mullvad'],
  'Tor Browser': ['tor'],
};

test('the list of browsers says what the program knows', async () => {
  const { text } = all.find(({ name }) => name.endsWith('reference/browsers.md'));
  const known = await browsers();
  const listed = new Set();
  for (const [name, profiles, privateWindow, systems] of rows(text)) {
    assert.ok(browserNames[name], `the test has no keys for "${name}"`);
    for (const key of browserNames[name]) {
      const browser = known.find((one) => one.key === key);
      assert.ok(browser, `the program does not know "${key}"`);
      listed.add(key);
      const words = [browser.profiles ? 'Yes' : 'No', browser.privateWindow ? 'Yes' : 'No', browser.systems.join(', ')];
      assert.deepEqual([profiles, privateWindow, systems], words, key);
    }
  }
  assert.deepEqual(known.filter(({ key }) => !listed.has(key)), [], 'the page leaves these out');
});

test('the lists of services say what the program knows', async () => {
  const { text } = all.find(({ name }) => name.endsWith('reference/services.md'));
  const known = await services();
  assert.ok(known.length > 25, 'the services were not read');
  const withApp = rows(between(text, '| Service | Links that open in the app', '## Services without an app'));
  const without = rows(between(text, '| Service | Links |', "## Your service isn't there?"));
  assert.deepEqual(withApp.map(([name, , systems]) => [name, systems]),
    known.filter(({ systems }) => systems.length).map(({ name, systems }) => [name, systems.join(', ')]));
  assert.deepEqual(without.map(([name]) => name), known.filter(({ systems }) => !systems.length).map(({ name }) => name));
});

test('every page is in the sidebar', async () => {
  const config = await readFile(new URL('../astro.config.mjs', import.meta.url), 'utf8');
  const slugs = [...config.matchAll(/slug: '([^']+)'/g)].map((match) => match[1]).sort();
  assert.deepEqual(slugs, all.map(({ name }) => name.replace(/\.mdx?$/, '')).filter((name) => name !== '404').sort());
});

test('every page has a title and a description of its own', () => {
  for (const field of ['title', 'description']) {
    const seen = new Map();
    for (const { name, text } of all) {
      const [, value] = new RegExp(`^---\\n[\\s\\S]*?^${field}: (.+)$`, 'm').exec(text) ?? [];
      assert.ok(value, `${name} has no ${field}`);
      assert.ok(!seen.has(value), `${name} has the ${field} of ${seen.get(value)}`);
      seen.set(value, name);
    }
  }
});

test('no page speaks about the state of a release', () => {
  const state = /not (?:yet )?(?:released|available yet|on sale)|(?:released|in the store|on sale) yet|coming soon|in development|under review|waiting for apple|pre-?launch|will be (?:available|free|released)/i;
  for (const { name, text } of all) assert.doesNotMatch(text, state, name);
});
