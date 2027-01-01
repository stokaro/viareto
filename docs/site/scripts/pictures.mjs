// Makes the pictures of the pages from the screenshots of the repository, so
// that a page shows a window as the last capture shows it.
//
//   npm run pictures
//
// src/pictures.json names the files. A star stands for light and dark, and @2x
// at the end marks a capture from a display with two pixels for each point. The
// Linux captures show a whole desktop: this cuts them to the window and leaves
// a little of the wallpaper around it.

import { mkdir, readdir, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const site = new URL('../', import.meta.url);
const shots = new URL('../../screenshots/', site);
const target = new URL('src/assets/pictures/', site);
const around = 22;

const modified = (url) => stat(url).then((file) => file.mtimeMs, () => 0);

/** The place of the window on a desktop, whose wallpaper has one color. */
export function windowOn({ data, info: { width, height, channels } }) {
  // The bar of GNOME is at the top and the panel of Plasma at the bottom.
  const top = 36, bottom = height - 56;
  const at = (x, y) => (y * width + x) * channels;
  const paper = at(4, Math.round(height / 2));
  const isPaper = (x, y) => {
    const here = at(x, y);
    return [0, 1, 2].every((part) => Math.abs(data[here + part] - data[paper + part]) < 26);
  };
  let [left, right, first, last] = [width, -1, height, -1];
  for (let y = top; y < bottom; y += 1) {
    for (let x = 0; x < width; x += 1) {
      if (isPaper(x, y)) continue;
      left = Math.min(left, x);
      right = Math.max(right, x);
      first = Math.min(first, y);
      last = Math.max(last, y);
    }
  }
  if (right < 0) return { left: 0, top: 0, width, height };
  const x = Math.max(0, left - around), y = Math.max(0, first - around);
  // A window that reaches the bar begins directly below it.
  const begin = first <= top + 2 ? 32 : y;
  return {
    left: x,
    top: begin,
    width: Math.min(width, right + around + 1) - x,
    height: Math.min(height, last + around + 1) - begin,
  };
}

async function make(source, place, isDesktop) {
  let picture = sharp(fileURLToPath(source));
  if (isDesktop) picture = picture.extract(windowOn(await sharp(fileURLToPath(source)).ensureAlpha().raw().toBuffer({ resolveWithObject: true })));
  await picture.webp({ lossless: true, effort: 4 }).toFile(fileURLToPath(place));
}

const names = JSON.parse(await readFile(new URL('src/pictures.json', site), 'utf8'));
await mkdir(target, { recursive: true });
const wanted = new Map();
for (const [name, systems] of Object.entries(names)) {
  for (const [system, named] of Object.entries(systems)) {
    const path = named.replace(/@2x$/, '');
    const themes = path.includes('*') ? ['light', 'dark'] : ['light'];
    for (const theme of themes) {
      const source = new URL(path.replaceAll('*', theme), shots);
      const exists = await modified(source);
      // Some captures exist in one appearance only.
      if (!exists && theme === 'dark') continue;
      if (!exists) throw new Error(`src/pictures.json: screenshots/${path.replaceAll('*', theme)} does not exist`);
      wanted.set(`${name}.${system}.${theme}.webp`, { source, isDesktop: system === 'gnome' || system === 'plasma' });
    }
  }
}

// What each picture was made from, so that the next build makes only what has changed.
const list = new URL('made.json', target);
const before = JSON.parse(await readFile(list, 'utf8').catch(() => '{}'));
const script = await modified(new URL(import.meta.url));
const now = {};
for (const [name, { source }] of wanted) now[name] = `${source.pathname} ${await modified(source)} ${script}`;
for (const name of await readdir(target)) if (name.endsWith('.webp') && !wanted.has(name)) await rm(new URL(name, target));
const all = [];
for (const entry of wanted) if (now[entry[0]] !== before[entry[0]] || !(await modified(new URL(entry[0], target)))) all.push(entry);
const made = all.length;
await Promise.all(Array.from({ length: 4 }, async () => {
  for (let next = all.pop(); next; next = all.pop()) {
    const [name, { source, isDesktop }] = next;
    await make(source, new URL(name, target), isDesktop);
  }
}));
await writeFile(list, JSON.stringify(now));
console.log(`${wanted.size} pictures, ${made} of them new.`);
