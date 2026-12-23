// Rebuilds catalog/catalog.json and the picture name table src/data/icons.json from upstream data.
//
//   node scripts/update-catalog.mjs [--report sources.json]
//
// Each game is built on its own: a source that is unreachable or has changed shape leaves that game as it
// was, and the others are still updated. --report writes what went wrong: `failures` (a source that could
// not be used) and `warnings` (items left out because released apps would refuse them).
import { readFile, writeFile } from 'node:fs/promises';
import { ACCEPTED_TRAITS, CHARACTER_TRAITS } from './lint-catalog.mjs';
import { plain } from './markdown.mjs';
import { fetchRetry } from './net.mjs';

const BASE = 'https://raw.githubusercontent.com/EnkaNetwork/API-docs/master/store';
const PAIMON = 'https://api.github.com/repos/MadeBaruna/paimon-moe/contents';
const MINIMUM_ITEMS_PER_GAME = { hk4e: 250, hkrpg: 100, nap: 60 };
const URLS = {
  giAvatars: `${BASE}/gi/avatars.json`, giWeapons: `${BASE}/gi/weapons.json`, giLocs: `${BASE}/gi/locs.json`,
  hsrAvatars: `${BASE}/hsr/avatars.json`, hsrWeapons: `${BASE}/hsr/weapons.json`, hsrLocs: `${BASE}/hsr/hsr.json`,
  zzzAvatars: `${BASE}/zzz/avatars.json`, zzzWeapons: `${BASE}/zzz/weapons.json`, zzzLocs: `${BASE}/zzz/locs.json`
};

const SOURCES = {
  hk4e: ['giAvatars', 'giWeapons', 'giLocs'],
  hkrpg: ['hsrAvatars', 'hsrWeapons', 'hsrLocs'],
  nap: ['zzzAvatars', 'zzzWeapons', 'zzzLocs']
};

const normalize = (s) => String(s ?? '').normalize('NFKD').replace(/[’']/g, '').replace(/[^a-z\d]+/gi, ' ').trim().toLowerCase();
const slug = (s) => normalize(s).replace(/\s+/g, '_');
const mapElement = (value, game) => {
  const values = Array.isArray(value) ? value : [value];
  if (!values.some(v => v && String(v).toLowerCase() !== 'none')) return undefined;
  const games = {
    hk4e: { Ice: 'cryo', Fire: 'pyro', Wind: 'anemo', Lightning: 'electro', Electric: 'electro', Electro: 'electro', Water: 'hydro', Rock: 'geo', Grass: 'dendro' },
    hkrpg: { Ice: 'ice', Fire: 'fire', Wind: 'wind', Lightning: 'lightning', Thunder: 'lightning', Physical: 'physical', Imaginary: 'imaginary', Quantum: 'quantum' },
    nap: { Ice: 'ice', Fire: 'fire', Elec: 'electric', Electric: 'electric', Thunder: 'electric', Ether: 'ether', Physical: 'physical', Physics: 'physical', Wind: 'wind', Lumen: 'lumen' }
  };
  const mappings = games[game] ?? {};
  const mapped = values.filter(v => v && String(v).toLowerCase() !== 'none').map(v => mappings[v] ?? String(v).toLowerCase());
  const accepted = new Set(Object.values(mappings));
  return mapped.find(v => accepted.has(v)) ?? mapped[0];
};
const mapPath = (value) => ({ Warrior: 'destruction', Rogue: 'hunt', Mage: 'erudition', Shaman: 'harmony', Warlock: 'nihility', Knight: 'preservation', Priest: 'abundance', Memory: 'remembrance', Elation: 'elation' }[value]);
const mapSpecialty = (value) => ({ Attack: 'attack', Stun: 'stun', Support: 'support', Anomaly: 'anomaly', Defense: 'defense', Rupture: 'rupture', Armorer: 'armorer' }[value]);

function genshinItems(source, add) {
  const giNames = source.giLocs.en;
  const charSlugs = new Set(source.paimonCharacters);
  const weaponMap = new Map(Object.values(source.paimonWeapons).map(w => [normalize(w.name), w.id]));
  for (const [id, row] of Object.entries(source.giAvatars)) {
    const rarity = row.QualityType === 'QUALITY_ORANGE' ? 5 : row.QualityType === 'QUALITY_PURPLE' ? 4 : 0;
    if (!rarity) continue;
    const baseName = giNames[String(row.NameTextMapHash)];
    if (!baseName) continue;
    const element = mapElement(row.Element, 'hk4e');
    if (!element) continue;
    const name = baseName === 'Traveler' && element ? `Traveler (${element[0].toUpperCase()}${element.slice(1)})` : baseName;
    const key = baseName === 'Traveler' ? `traveler_${element}` : slug(baseName);
    add({ game: 'hk4e', id, name, rarity, kind: 'character', traits: element ? { element } : {}, paimon_key: charSlugs.has(key) ? key : null });
  }
  for (const [id, row] of Object.entries(source.giWeapons)) {
    if (![3, 4, 5].includes(row.Rarity)) continue;
    const name = giNames[String(row.NameTextMapHash)];
    if (!name) continue;
    add({ game: 'hk4e', id, name, rarity: row.Rarity, kind: 'weapon', paimon_key: weaponMap.get(normalize(name)) ?? null });
  }
}

function starRailItems(source, add) {
  const hsrLocs = source.hsrLocs.en;
  for (const [id, row] of Object.entries(source.hsrAvatars)) {
    if (![4, 5].includes(row.Rarity)) continue;
    const name = hsrLocs[row.AvatarName?.Hash];
    if (!name) continue;
    const traits = { element: mapElement(row.Element, 'hkrpg') };
    const path = mapPath(row.AvatarBaseType); if (path) traits.path = path;
    add({ game: 'hkrpg', id, name, rarity: row.Rarity, kind: 'character', traits }, { path: row.AvatarBaseType });
  }
  for (const [id, row] of Object.entries(source.hsrWeapons)) {
    if (![3, 4, 5].includes(row.Rarity)) continue;
    const name = hsrLocs[row.EquipmentName?.Hash];
    if (!name) continue;
    add({ game: 'hkrpg', id, name, rarity: row.Rarity, kind: 'light_cone' });
  }
}

function zenlessItems(source, add, warn) {
  const zzzLocs = source.zzzLocs.en;
  for (const [id, row] of Object.entries(source.zzzAvatars)) {
    if (![3, 4].includes(row.Rarity)) continue;
    const name = zzzLocs[row.Name];
    if (!name) continue;
    const element = mapElement(row.ElementTypes, 'nap');
    const specialty = mapSpecialty(row.ProfessionType);
    add({ game: 'nap', id, name, rarity: row.Rarity + 1, kind: 'character', traits: { ...(element ? { element } : {}), ...(specialty ? { specialty } : {}) } }, { specialty: row.ProfessionType });
  }
  for (const [id, row] of Object.entries(source.zzzWeapons)) {
    if (![2, 3, 4].includes(row.Rarity)) continue;
    const name = zzzLocs[row.ItemName];
    if (!name) continue;
    const specialty = mapSpecialty(row.ProfessionType);
    // A W-Engine is valid without a specialty, so it is listed, but the new value must be noticed.
    if (!specialty && row.ProfessionType) warn(`Zenless Zone Zero W-Engine "${plain(name)}": unknown specialty "${plain(row.ProfessionType)}", listed without one. Released apps refuse new values, so adding it needs an app release.`);
    add({ game: 'nap', id, name, rarity: row.Rarity + 1, kind: 'weapon', traits: specialty ? { specialty } : {} });
  }
}

const BUILDERS = { hk4e: genshinItems, hkrpg: starRailItems, nap: zenlessItems };
const GAME_NAMES = { hk4e: 'Genshin Impact', hkrpg: 'Honkai: Star Rail', nap: 'Zenless Zone Zero' };

/** The trait released apps would refuse `item` for, or null. `raw` holds upstream spellings that mapped to nothing. */
function refusal(item, raw) {
  for (const [key, value] of Object.entries(item.traits ?? {})) {
    if (!ACCEPTED_TRAITS[item.game][key]?.includes(value)) return `${key} "${value ?? 'unknown'}"`;
  }
  const missing = item.kind === 'character' && CHARACTER_TRAITS[item.game].find(key => !item.traits[key]);
  return missing ? `${missing} "${raw[missing] ?? 'unknown'}"` : null;
}

/**
 * The new item list: what upstream has, plus every old item it no longer lists. A game whose data cannot be
 * used keeps its old items and is named in `report.failures`; an item released apps would refuse is left as
 * it was (or out) and named in `report.warnings`.
 */
export function buildItems(source, oldItems = [], minimumCounts = MINIMUM_ITEMS_PER_GAME, report = { failures: [], warnings: [] }) {
  const oldById = new Map(oldItems.map(item => [`${item.game}:${item.id}`, item]));
  const items = [];
  for (const [game, build] of Object.entries(BUILDERS)) {
    if (SOURCES[game].some(name => !source[name])) continue; // loadSources has already said why
    const built = new Map();
    const warnings = [];
    let count = 0;
    const warn = message => warnings.push(message);
    const add = (item, raw = {}) => {
      const key = `${item.game}:${item.id}`;
      const old = oldById.get(key);
      if (old?.paimon_key && !item.paimon_key) item.paimon_key = old.paimon_key;
      if (!item.name || !item.id || built.has(key)) throw new Error(`invalid or duplicate item ${key}`);
      count++;
      const reason = refusal(item, raw);
      if (reason) warn(`${GAME_NAMES[game]} "${plain(item.name)}": released apps would refuse ${plain(reason)}, so ${old ? 'its old entry is kept' : 'it is left out'}. A new value needs an app release first.`);
      else built.set(key, { aliases: [], traits: {}, paimon_key: null, ...item });
    };
    try {
      build(source, add, warn);
      if (count < minimumCounts[game]) throw new Error('the upstream data is incomplete');
    } catch (error) {
      report.failures.push(`${GAME_NAMES[game]} (${game}) was not updated: ${plain(error.message)}`);
      continue;
    }
    report.warnings.push(...warnings);
    items.push(...built.values());
  }
  const seen = new Set(items.map(item => `${item.game}:${item.id}`));
  for (const old of oldItems) if (!seen.has(`${old.game}:${old.id}`)) items.push(old);
  return items.sort((a, b) => a.game.localeCompare(b.game) || a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name) || a.id.localeCompare(b.id));
}

// Picture names end up in addresses the app loads, so only plain ones are taken.
const pictureName = (path, prefix) => new RegExp(`^/ui/${prefix}([A-Za-z0-9_]+)\\.png$`).exec(path ?? '')?.[1];

/**
 * src/data/icons.json: Genshin and Zenless picture names by item id, and Genshin elements by character name,
 * from the same Enka files as the items. Entries upstream no longer lists are kept.
 */
export function buildIcons(source, items, old = {}) {
  const found = { element_by_name: {}, genshin_icons: {}, zenless_icons: {} };
  for (const item of items) {
    const character = item.kind === 'character';
    if (item.game === 'hk4e') {
      if (character && item.traits.element) found.element_by_name[item.name.toLowerCase()] = item.traits.element;
      const name = character
        ? pictureName(source.giAvatars?.[item.id]?.SideIconName, 'UI_AvatarIcon_Side_')
        : pictureName(source.giWeapons?.[item.id]?.Icon, 'UI_EquipIcon_');
      if (name) found.genshin_icons[item.id] = name;
    } else if (item.game === 'nap') {
      const name = character
        ? pictureName(source.zzzAvatars?.[item.id]?.CircleIcon, 'zzz/')
        : pictureName(source.zzzWeapons?.[item.id]?.ImagePath, 'zzz/');
      if (name) found.zenless_icons[item.id] = name;
    }
  }
  return Object.fromEntries(Object.entries(found).map(([section, entries]) => {
    const merged = { ...old[section], ...entries };
    return [section, Object.fromEntries(Object.keys(merged).sort().map(key => [key, merged[key]]))];
  }));
}

// `fetchImpl` is a parameter so the test can stand in for the network.
export async function getJSON(url, { env = process.env, fetchImpl = fetch, delayMs } = {}) {
  // The directory listing comes from api.github.com, where anonymous requests share one small hourly
  // limit per IP address (a shared runner can hit it and get a 403). The workflow token raises it;
  // it is sent to api.github.com only, never to the raw file host. A token scoped to another
  // repository is answered with a 401 even for public data, so that one request is retried without it.
  const token = env.GITHUB_TOKEN || env.GH_TOKEN;
  const headers = { 'user-agent': 'Wishtory catalog maintenance' };
  const withToken = token && url.startsWith('https://api.github.com/');
  const options = { fetchImpl, delayMs, read: response => response.json() };
  let { response, body } = await fetchRetry(url, { headers: withToken ? { ...headers, authorization: `Bearer ${token}` } : headers }, options);
  if (withToken && response.status === 401) ({ response, body } = await fetchRetry(url, { headers }, options));
  if (!response.ok) throw new Error(`Upstream request failed (${response.status}): ${url}`);
  return body;
}

/** Every source that could be read; the others are named in `report.failures` and left out. */
export async function loadSources(report = { failures: [] }, get = getJSON) {
  const paimon = {
    paimonCharacters: [`${PAIMON}/src/data/characterData`, list => list.filter(x => x.type === 'file' && x.name.endsWith('.json')).map(x => x.name.slice(0, -5)), []],
    paimonWeapons: ['https://raw.githubusercontent.com/MadeBaruna/paimon-moe/main/src/data/weapons/en.json', weapons => weapons, {}]
  };
  const out = {};
  await Promise.all([
    ...Object.entries(URLS).map(async ([name, url]) => {
      try {
        out[name] = await get(url);
      } catch (error) {
        report.failures.push(`Could not read ${name} from EnkaNetwork: ${plain(error.message)}`);
      }
    }),
    // Without Paimon.moe only the keys of new Genshin items are missing; the old ones are kept.
    ...Object.entries(paimon).map(async ([name, [url, shape, empty]]) => {
      try {
        out[name] = shape(await get(url));
      } catch (error) {
        out[name] = empty;
        report.failures.push(`Could not read ${name} from Paimon.moe, so new Genshin items have no key: ${plain(error.message)}`);
      }
    })
  ]);
  return out;
}

export async function updateCatalog(path = 'catalog/catalog.json', sources = null, { iconsPath = 'src/data/icons.json', report = { failures: [], warnings: [] } } = {}) {
  const old = JSON.parse(await readFile(path, 'utf8'));
  const source = sources ?? await loadSources(report);
  const items = buildItems(source, old.items, undefined, report);
  const oldIcons = JSON.parse(await readFile(iconsPath, 'utf8'));
  const icons = buildIcons(source, items, oldIcons);
  // Compared with the keys in one order, so a table that only lists them differently is left alone.
  const iconsChanged = JSON.stringify(buildIcons({}, [], oldIcons)) !== JSON.stringify(icons);
  if (iconsChanged) await writeFile(iconsPath, `${JSON.stringify(icons)}\n`);
  const itemsChanged = JSON.stringify(old.items) !== JSON.stringify(items);
  if (itemsChanged) {
    const next = { schema_version: 1, catalog_version: old.catalog_version + 1, generated_at: new Date().toISOString(), items };
    await writeFile(path, `${JSON.stringify(next)}\n`);
  }
  return itemsChanged || iconsChanged;
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  const reportPath = args.includes('--report') ? args[args.indexOf('--report') + 1] : null;
  const report = { failures: [], warnings: [] };
  const changed = await updateCatalog(undefined, null, { report });
  for (const line of [...report.failures, ...report.warnings]) console.log(`::warning::${line}`);
  if (reportPath) await writeFile(reportPath, `${JSON.stringify(report)}\n`);
  console.log(changed ? 'Catalog data changed.' : 'Catalog is current.');
}
