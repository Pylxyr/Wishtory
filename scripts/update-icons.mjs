// Builds src/data/icons.json: what Enka calls the pictures of every item in the catalog.
//
//   node scripts/update-icons.mjs [--catalog catalog/catalog.json] [--out src/data/icons.json]
//
// Enka publishes the names with the ids that the catalog has too. What it does not know is reported, never guessed: the app has
// a rule for items that are newer than the list (src/lib/domain/art.ts).
import { readFile, writeFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const STORE = 'https://raw.githubusercontent.com/EnkaNetwork/API-docs/master/store';
// Far larger than the real files (about 700 KB in all); a runaway download is refused, not parsed.
const MAX_SOURCE_BYTES = 4 * 1024 * 1024;

/** Which field names the picture, and what stands around its name there. */
const FIELDS = {
  hk4e: { character: ['SideIconName', '/ui/UI_AvatarIcon_Side_'], weapon: ['Icon', '/ui/UI_EquipIcon_'] },
  nap: { character: ['CircleIcon', '/ui/zzz/'], weapon: ['ImagePath', '/ui/zzz/'] }
};

/**
 * @param store { hk4e: { character, weapon }, nap: { character, weapon } }, each an object of Enka's entries by id
 * @returns { names, problems } the names by game and id, and which items of the catalog have none
 */
export function pictureNames(store, catalogItems) {
  const names = { hk4e: {}, nap: {} }, problems = [];
  for (const { game, kind, id, name } of catalogItems) {
    const field = FIELDS[game]?.[kind];
    if (!field || id.includes('-')) continue; // the Traveler's elements are no items of their own there
    const [key, before] = field, path = store[game][kind][id]?.[key];
    const found = typeof path === 'string' && path.startsWith(before) && path.endsWith('.png') ? path.slice(before.length, -4) : '';
    // It becomes part of an address, so only a plain name is one.
    if (/^[A-Za-z0-9_]+$/.test(found)) names[game][id] = found;
    else problems.push(`${name} (${id})`);
  }
  return { names, problems };
}

async function download(path) {
  const response = await fetch(`${STORE}/${path}`, { headers: { 'user-agent': 'Wishtory catalog maintenance' } });
  if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`);
  const text = await response.text();
  if (text.length > MAX_SOURCE_BYTES) throw new Error(`${path} is larger than it can be`);
  return JSON.parse(text);
}

async function main(argv) {
  const option = (name, otherwise) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : otherwise);
  const out = option('--out', 'src/data/icons.json');
  const { items } = JSON.parse(await readFile(option('--catalog', 'catalog/catalog.json'), 'utf8'));
  const old = JSON.parse(await readFile(out, 'utf8'));
  const [people, weapons, agents, engines] = await Promise.all(['gi/avatars.json', 'gi/weapons.json', 'zzz/avatars.json', 'zzz/weapons.json'].map(download));
  const { names, problems } = pictureNames({ hk4e: { character: people, weapon: weapons }, nap: { character: agents, weapon: engines } }, items);
  for (const [key, now] of [['genshin_icons', names.hk4e], ['zenless_icons', names.nap]]) {
    const before = Object.keys(old[key]).length, after = Object.keys(now).length;
    // A list that shrinks is a sign that the source changed its shape, not that pictures went away.
    if (after < before) throw new Error(`${key} would shrink from ${before} to ${after} names; nothing was written`);
    console.log(`${key}: ${after} names, ${after - before} more than before`);
  }
  if (problems.length) console.log(`Without a name: ${problems.join(', ')}`);
  await writeFile(out, `${JSON.stringify({ ...old, genshin_icons: names.hk4e, zenless_icons: names.nap }, null, 1)}\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main(process.argv.slice(2));
