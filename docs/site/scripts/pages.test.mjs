import assert from 'node:assert/strict';
import { test } from 'node:test';
import { commands, labels, pages, policies } from './facts.mjs';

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
