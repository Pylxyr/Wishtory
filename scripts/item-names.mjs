// Writes crates/wishtory-core/src/identity/genshin_names.tsv: what every Genshin item is called in the 14 game
// languages other than English. Genshin's history server sends a translated name and no item id, so this table is
// the only way to tell which item an old record made in another language is. New downloads ask for English names,
// which the catalog knows, so the table does not have to follow every game version.
//
//   node scripts/item-names.mjs [folder with locs.json, avatars.json and weapons.json]
//
// One line per item: its id, then its names, separated by tabs. A name that two items of the same rarity share says
// nothing and is left out (the Traveler, who is never pulled); one that a 4★ and a 5★ share is kept, because the
// record's own rarity settles it.
import { readFile, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const BASE = 'https://raw.githubusercontent.com/EnkaNetwork/API-docs/master/store/gi';
const root = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const folder = process.argv[2];

async function load(name) {
  if (folder) return JSON.parse(await readFile(path.join(folder, name), 'utf8'));
  const response = await fetch(`${BASE}/${name}`, { signal: AbortSignal.timeout(30_000) });
  if (!response.ok) throw new Error(`${name}: HTTP ${response.status}`);
  return response.json();
}

const [languages, avatars, weapons, catalog] = await Promise.all([
  load('locs.json'), load('avatars.json'), load('weapons.json'),
  readFile(path.join(root, 'catalog/catalog.json'), 'utf8').then(JSON.parse)
]);
const items = catalog.items.filter((i) => i.game === 'hk4e');
const fold = (name) => [...name.toLowerCase()].filter((c) => /[\p{L}\p{N}]/u.test(c)).join('');

// A name made of digits alone is a text the source has not translated yet.
const named = items.map((item) => {
  const hash = String((avatars[item.id] ?? weapons[item.id])?.NameTextMapHash ?? '');
  const names = Object.entries(languages).filter(([lang]) => lang !== 'en').map(([, names]) => names[hash]?.trim());
  return { item, names: [...new Set(names.filter((n) => n && !/[\t\r\n]|^\d+$/.test(n) && fold(n) !== fold(item.name)))] };
});
const owners = new Map();
for (const { item, names } of named)
  for (const name of new Set(names.map(fold))) owners.set(`${name}|${item.rarity}`, (owners.get(`${name}|${item.rarity}`) ?? 0) + 1);

const lines = named
  .map(({ item, names }) => [item.id, ...names.filter((n) => owners.get(`${fold(n)}|${item.rarity}`) === 1)])
  .filter((line) => line.length > 1)
  .sort((a, b) => a[0].localeCompare(b[0], 'en', { numeric: true }));
const missing = named.filter(({ names }) => names.length === 0).map(({ item }) => item.name);
if (missing.length) console.warn(`No translated name for: ${missing.join(', ')}`);
await writeFile(path.join(root, 'crates/wishtory-core/src/identity/genshin_names.tsv'), lines.map((l) => l.join('\t') + '\n').join(''));
console.log(`${lines.length} items, ${lines.reduce((n, l) => n + l.length - 1, 0)} names`);
