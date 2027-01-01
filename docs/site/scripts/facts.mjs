// What the program has, read from its sources, so that the pages cannot name
// a button or a command that is not there.

import { readdir, readFile } from 'node:fs/promises';

const root = new URL('../../../', import.meta.url);
const source = (path) => readFile(new URL(path, root), 'utf8');

/** The texts of the interface in English, each as an expression: a variable stands for any text. */
export async function labels() {
  const folder = 'crates/core/messages/en/';
  const found = [];
  for (const name of await readdir(new URL(folder, root))) {
    const text = await source(folder + name);
    for (const line of text.split('\n')) {
      // A message, or a variant of one, such as "*[other] Show { $count } Links".
      const [, value] = /^(?:[a-z][\w-]* =|\s+\*?\[[\w-]+\])\s*(.+)$/.exec(line) ?? [];
      if (!value || value.startsWith('{ $') && value.endsWith('->')) continue;
      const parts = value.split(/\{[^{}]*\}/).map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
      if (parts.join('').trim()) found.push(new RegExp(`^${parts.join('.+')}$`));
    }
  }
  return found;
}

/** The commands of viareto-cli. */
export async function commands() {
  const text = await source('apps/viareto-cli/src/main.rs');
  return [...text.matchAll(/Command \{\s+name: "([^"]+)"/g)].map((match) => match[1]);
}

/** The names of the policies. */
export async function policies() {
  const text = await source('docs/managed-settings.md');
  const table = text.slice(text.indexOf('<!-- policies:'), text.indexOf('<!-- /policies -->'));
  return [...table.matchAll(/^\| `(\w+)`/gm)].map((match) => match[1]);
}

const onEach = { macos: 'macOS', windows: 'Windows', linux: 'Linux' };

/** The browsers whose profiles or private windows Viareto can use, or has looked at. */
export async function browsers() {
  const { browsers: all } = JSON.parse(await source('crates/core/data/browsers.json'));
  return all.map((browser) => ({
    key: browser.key,
    profiles: browser.profiles ?? true,
    privateWindow: browser['private-window'] ?? true,
    systems: Object.keys(onEach).filter((system) => browser.verified?.[system]).map((system) => onEach[system]),
  })).filter(({ key, systems }) => key !== 'safari' && systems.length);
}

/** The services and the systems on which an app takes their links. */
export async function services() {
  const text = await source('crates/core/src/services/table.rs');
  const entry = /\bname: "([^"]+)",\s+app: (?:None|app\("[^"]+", (ALL|&\[([^\]]*)\])\))/g;
  return [...text.matchAll(entry)].map(([, name, on, some]) => ({
    name,
    systems: !on ? [] : Object.values(onEach).filter((system) => on === 'ALL' || some.toLowerCase().includes(system.toLowerCase())),
  }));
}

/** The pages with their text. */
export async function pages() {
  const folder = new URL('../src/content/docs/', import.meta.url);
  const names = (await readdir(folder, { recursive: true })).filter((name) => /\.mdx?$/.test(name));
  return Promise.all(names.map(async (name) => ({ name, text: await readFile(new URL(name, folder), 'utf8') })));
}
