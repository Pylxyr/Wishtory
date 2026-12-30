// Builds src/data/icons.json: what Enka calls the pictures of every item in the catalog, and for Zenless the addresses of the
// larger ones in HoYoverse's wiki.
//
//   node scripts/update-icons.mjs [--catalog catalog/catalog.json] [--out src/data/icons.json]
//
// Enka publishes the names with the ids that the catalog has too. What it does not know is reported, never guessed: the app has
// a rule for items that are newer than the list (src/lib/domain/art.ts). The wiki knows no ids, so W-Engines and agents are found
// by name and Bangboo by the numbers of UIGF. What cannot be told for certain keeps the picture it had, and is reported.
import { readFile, writeFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
import { MENUS, fold, listEntries, loadBangboo } from './zenless-wiki.mjs';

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

/** The two folders of the wiki's pictures, as in `crates/wishtory-core/src/art.rs`, and what asks them for a smaller copy. */
const FOLDERS = /^https:\/\/(act-webstatic\.hoyoverse\.com\/event-static-hoyowiki-admin|act-upload\.hoyoverse\.com\/event-ugc-hoyowiki)(\/\w[\w.-]*)+\.(png|jpg|webp|gif)$/;
// The app shows no moving picture; the wiki's host hands out the first frame of one as a still PNG.
const STILL = '?x-oss-process=image/format,png';
// Some files are 5500 dots wide and 10 MB, more than the app takes. Smaller ones come back as they are.
const SMALLER = '?x-oss-process=image/resize,w_1024';
/** Some W-Engines the wiki has only as small as Enka does, 156 dots. */
const SHARP = 300;

/** Agents whose short name no rule finds in the full one, or could give to the wrong one of two. */
const BY_HAND = {
  'Nekomiya Mana': '1021', 'Alexandrina Sebastiane': '1211', 'Luciana de Montefio': '1151', 'Anby Demara': '1011', 'Billy Kid': '1081'
};

const words = (name) => String(name).normalize('NFKD').replace(/[\u0300-\u036f'’]/g, '').toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];

/**
 * Which of `items` each entry of the wiki is, as a map from id to entry. The ways are tried from the surest on; what one of
 * them has given away is not given again, and one that two entries claim goes to neither.
 */
function byName(entries, items, ways) {
  const found = new Map(), taken = new Set();
  for (const way of ways) {
    const claims = new Map();
    for (const entry of entries) {
      if (taken.has(entry)) continue;
      const fit = items.filter((item) => way(entry, item));
      if (fit.length === 1 && !found.has(fit[0].id)) claims.set(fit[0].id, [...claims.get(fit[0].id) ?? [], entry]);
    }
    for (const [id, claimed] of claims) if (claimed.length === 1) { found.set(id, claimed[0]); taken.add(claimed[0]); }
  }
  return { found, unknown: entries.filter((entry) => !taken.has(entry)) };
}

const sameName = (entry, item) => fold(entry.name) === fold(item.name);
const AGENT_WAYS = [
  (entry, item) => BY_HAND[entry.name] === item.id,
  sameName,
  // The short name is a part of the full one: "Von Lycaon" is Lycaon.
  (entry, item) => { const full = words(entry.name); return words(item.name).every((word) => full.includes(word)); }
];

/**
 * @param wiki `agents` and `engines` as `listEntries` reads them, `bangboo` as `loadBangboo` does
 * @param before the addresses of the last time, which stay for whoever gets none now
 * @returns { pictures, problems } addresses by kind and id, and in words what has none or could not be told
 */
export function wikiPictures({ agents, engines, bangboo }, catalogItems, before = {}) {
  const pictures = {}, problems = [];
  const kinds = [['agents', 'character', agents, AGENT_WAYS], ['engines', 'weapon', engines, [sameName]], ['bangboo', 'bangboo', bangboo, null]];
  for (const [key, kind, entries, ways] of kinds) {
    const items = catalogItems.filter((item) => item.game === 'nap' && item.kind === kind);
    // A Bangboo has its number already.
    const { found, unknown } = ways ? byName(entries, items, ways) : { found: new Map(entries.map((one) => [one.id, one])), unknown: entries.filter((one) => !one.id) };
    pictures[key] = { ...before[key] };
    for (const { id, name } of items) {
      const { picture, width } = found.get(id) ?? {}, address = picture?.trim();
      // Stretched over the stage it would be a blur, while Enka's small one is shown as what it is.
      if (width < SHARP) {
        delete pictures[key][id];
        problems.push(`${name} (${id}) is only ${width} dots wide in the wiki`);
        continue;
      }
      const ending = FOLDERS.exec(address ?? '')?.[3];
      if (ending) pictures[key][id] = address + (ending === 'gif' ? STILL : key === 'agents' ? '' : SMALLER);
      else if (!pictures[key][id]) problems.push(`${name} (${id}) has no picture of the wiki${address ? `: ${address.split('/').pop()} cannot be used` : ''}`);
    }
    for (const one of unknown) problems.push(`The wiki's ${one.name ?? one.called} fits no item of the catalog for certain`);
  }
  return { pictures, problems };
}

/** How wide the PNG at `url` is, from its first bytes alone; undefined when that cannot be told. */
async function widthOf(url) {
  try {
    const response = await fetch(url, { headers: { range: 'bytes=0-23' }, signal: AbortSignal.timeout(20_000) });
    const head = Buffer.from(await response.arrayBuffer());
    return response.ok && head.toString('latin1', 1, 4) === 'PNG' ? head.readUInt32BE(16) : undefined;
  } catch { return undefined; }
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
  // The wiki is promised to nobody: what it does not answer keeps the addresses of the last time.
  const listed = (menu) => listEntries(menu).catch((e) => (console.log(`A list of the wiki could not be read: ${e.message}`), []));
  const [fullAgents, fullEngines, { bangboo, problems: unread }] = await Promise.all([listed(MENUS.agents), listed(MENUS.engines), loadBangboo()]);
  for (let at = 0; at < fullEngines.length; at += 4) await Promise.all(fullEngines.slice(at, at + 4).map(async (engine) => {
    if (FOLDERS.test(engine.picture)) engine.width = await widthOf(engine.picture);
  }));
  const wiki = wikiPictures({ agents: fullAgents, engines: fullEngines, bangboo }, items, old.zenless_wiki);
  for (const [kind, urls] of Object.entries(wiki.pictures)) console.log(`${kind}: ${Object.keys(urls).length} pictures of the wiki`);
  for (const line of [...unread, ...wiki.problems]) console.log(line);
  for (const [key, now] of [['genshin_icons', names.hk4e], ['zenless_icons', names.nap]]) {
    const before = Object.keys(old[key]).length, after = Object.keys(now).length;
    // A list that shrinks is a sign that the source changed its shape, not that pictures went away.
    if (after < before) throw new Error(`${key} would shrink from ${before} to ${after} names; nothing was written`);
    console.log(`${key}: ${after} names, ${after - before} more than before`);
  }
  if (problems.length) console.log(`Without a name: ${problems.join(', ')}`);
  await writeFile(out, `${JSON.stringify({ ...old, genshin_icons: names.hk4e, zenless_icons: names.nap, zenless_wiki: wiki.pictures }, null, 1)}\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main(process.argv.slice(2));
