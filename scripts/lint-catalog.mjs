// Checks catalog/catalog.json and catalog/banners.json the way the released app does, plus the mistakes it
// cannot notice. Runs in CI and before anything is signed.
//
//   node scripts/lint-catalog.mjs [catalog-dir]
//
// The accepted values are those of crates/wishtory-core/src/catalog.rs at release 0.8.1 (commit 42f6d6c).
// Installed apps refuse a whole feed that holds anything else, so a new element, path or specialty needs an
// app release before it may be published: do not add it here before that release is out.
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';

export const ACCEPTED_TRAITS = {
  hk4e: { element: ['anemo', 'cryo', 'dendro', 'electro', 'geo', 'hydro', 'pyro'] },
  hkrpg: {
    element: ['physical', 'fire', 'ice', 'lightning', 'wind', 'quantum', 'imaginary'],
    path: ['destruction', 'hunt', 'erudition', 'harmony', 'nihility', 'preservation', 'abundance', 'remembrance', 'elation'],
  },
  nap: {
    element: ['physical', 'ice', 'fire', 'electric', 'ether', 'wind', 'lumen'],
    specialty: ['attack', 'stun', 'support', 'anomaly', 'defense', 'rupture', 'armorer'],
  },
};
export const CHARACTER_TRAITS = { hk4e: ['element'], hkrpg: ['element', 'path'], nap: ['element', 'specialty'] };
const KINDS = { hk4e: ['character', 'weapon'], hkrpg: ['character', 'light_cone'], nap: ['character', 'weapon', 'bangboo'] };
const POOLS = { hk4e: ['character', 'weapon'], hkrpg: ['character', 'weapon', 'collab', 'collab_weapon'], nap: ['character', 'weapon'] };
const POOL_KINDS = { character: ['character'], collab: ['character'], weapon: ['weapon', 'light_cone'], collab_weapon: ['light_cone'] };
const ITEM_KEYS = ['game', 'id', 'name', 'aliases', 'rarity', 'kind', 'traits', 'paimon_key'];
const BANNER_KEYS = ['id', 'game', 'pool', 'name', 'gacha_ids', 'start', 'end', 'featured_5', 'featured_4'];

// The app measures lengths in bytes.
const text = (value, max) => typeof value === 'string' && value.trim() !== '' && Buffer.byteLength(value) <= max;
const list = (value, max) => Array.isArray(value) && value.length <= max;

/** `YYYY-MM-DD HH:MM:SS` naming a date that exists. */
export function isClock(value) {
  if (typeof value !== 'string' || !/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/.test(value)) return false;
  const date = new Date(`${value.replace(' ', 'T')}Z`);
  return !Number.isNaN(date.getTime()) && date.toISOString().slice(0, 19).replace('T', ' ') === value;
}

function header(doc, name, versionKey, rows, max, errors) {
  for (const key of Object.keys(doc)) {
    if (!['schema_version', versionKey, 'generated_at', rows].includes(key)) errors.push(`${name}: unknown field "${key}" (released apps refuse the file)`);
  }
  if (doc.schema_version !== 1) errors.push(`${name}: schema_version must be 1`);
  if (!Number.isSafeInteger(doc[versionKey]) || doc[versionKey] < 1) errors.push(`${name}: ${versionKey} must be a positive integer`);
  if (!text(doc.generated_at, 100) || Number.isNaN(Date.parse(doc.generated_at))) errors.push(`${name}: generated_at is not a date`);
  if (!Array.isArray(doc[rows]) || doc[rows].length === 0 || doc[rows].length > max) {
    errors.push(`${name}: ${rows} must hold 1 to ${max} entries`);
    return [];
  }
  return doc[rows];
}

export function lintCatalog(doc) {
  const errors = [];
  const seen = new Set();
  for (const item of header(doc, 'catalog.json', 'catalog_version', 'items', 20_000, errors)) {
    const at = `catalog.json ${item.game}:${item.id}`;
    const bad = (message) => errors.push(`${at}: ${message}`);
    for (const key of Object.keys(item)) if (!ITEM_KEYS.includes(key)) bad(`unknown field "${key}"`);
    if (!Object.hasOwn(KINDS, item.game)) {
      bad('unknown game');
      continue;
    }
    if (!text(item.id, 80)) bad('the id is empty or too long');
    if (!text(item.name, 160)) bad('the name is empty or too long');
    if (!Number.isInteger(item.rarity) || item.rarity < 1 || item.rarity > 5) bad(`rarity ${item.rarity} is not 1 to 5`);
    if (!KINDS[item.game].includes(item.kind)) bad(`kind "${item.kind}" does not exist in this game`);
    if (seen.has(`${item.game}:${item.id}`)) bad('duplicate item id');
    seen.add(`${item.game}:${item.id}`);
    if (item.aliases !== undefined && !(list(item.aliases, 32) && item.aliases.every((a) => text(a, 160)))) bad('invalid aliases');
    const traits = item.traits ?? {};
    for (const [key, value] of Object.entries(traits)) {
      if (!ACCEPTED_TRAITS[item.game][key]?.includes(value)) bad(`released apps refuse ${key} "${value}" (it needs an app release first)`);
    }
    for (const key of item.kind === 'character' ? CHARACTER_TRAITS[item.game] : []) {
      if (!traits[key]) bad(`the character has no ${key}`);
    }
    if (item.paimon_key != null && (item.game !== 'hk4e' || !text(item.paimon_key, 100))) bad('invalid paimon_key');
  }
  return errors;
}

// Zenless's rerun channels share a pool name but are channels of their own, told apart by the id's ending.
const channel = (banner) => `${banner.game} ${banner.pool}${/-(rescreening|reverberation)$/.exec(banner.id)?.[0] ?? ''}`;

export function lintBanners(doc, items) {
  const errors = [];
  const byId = new Map(items.map((i) => [`${i.game}:${i.id}`, i]));
  const ids = new Set();
  const windows = new Map(); // channel and featured item -> banners
  for (const banner of header(doc, 'banners.json', 'banners_version', 'banners', 5_000, errors)) {
    const at = `banners.json ${banner.id}`;
    const bad = (message) => errors.push(`${at}: ${message}`);
    for (const key of Object.keys(banner)) if (!BANNER_KEYS.includes(key)) bad(`unknown field "${key}"`);
    if (!text(banner.id, 80)) bad('the id is empty or too long');
    if (ids.has(banner.id)) bad('duplicate banner id');
    ids.add(banner.id);
    if (!text(banner.name, 160)) bad('the name is empty or too long');
    if (!Object.hasOwn(POOLS, banner.game) || !POOLS[banner.game].includes(banner.pool)) {
      bad(`unknown game or pool "${banner.game} ${banner.pool}"`);
      continue;
    }
    for (const key of ['start', 'end']) if (!isClock(banner[key])) bad(`${key} "${banner[key]}" is not a real YYYY-MM-DD HH:MM:SS time`);
    if (isClock(banner.start) && isClock(banner.end) && banner.start >= banner.end) bad('it starts after it ends');
    if (banner.gacha_ids !== undefined && !(list(banner.gacha_ids, 8) && banner.gacha_ids.every((v) => text(v, 80)))) bad('invalid gacha_ids');
    if (!list(banner.featured_5, 8) || banner.featured_5.length === 0) bad('featured_5 must list 1 to 8 items');
    if (banner.featured_4 !== undefined && !list(banner.featured_4, 16)) bad('featured_4 must list at most 16 items');
    for (const [key, rarity] of [['featured_5', 5], ['featured_4', 4]]) {
      const featured = Array.isArray(banner[key]) ? banner[key] : [];
      if (new Set(featured).size !== featured.length) bad(`${key} lists an item twice`);
      for (const id of new Set(featured)) {
        const item = byId.get(`${banner.game}:${id}`);
        if (!item) {
          bad(`${key} item ${id} is not in the catalog`);
          continue;
        }
        if (item.rarity !== rarity) bad(`${key} item ${id} (${item.name}) has rarity ${item.rarity}, not ${rarity}`);
        if (!POOL_KINDS[banner.pool].includes(item.kind)) bad(`${key} item ${id} (${item.name}) is a ${item.kind}, not for a ${banner.pool} banner`);
        const slot = `${channel(banner)} ${id}`;
        for (const other of windows.get(slot) ?? []) {
          if (banner.start <= other.end && other.start <= banner.end) bad(`overlaps ${other.id}, which features the same item ${id} (${item.name})`);
        }
        windows.set(slot, [...(windows.get(slot) ?? []), banner]);
      }
    }
  }
  return errors;
}

export async function lintDirectory(dir = 'catalog') {
  const read = async (name) => JSON.parse(await readFile(join(dir, `${name}.json`), 'utf8'));
  const catalog = await read('catalog');
  return [...lintCatalog(catalog), ...lintBanners(await read('banners'), Array.isArray(catalog.items) ? catalog.items : [])];
}

if (import.meta.main) {
  const errors = await lintDirectory(process.argv[2]);
  for (const error of errors) console.error(error);
  console.log(errors.length ? `${errors.length} problem(s) in the catalog.` : 'Catalog and banner list are fine.');
  if (errors.length) process.exitCode = 1;
}
