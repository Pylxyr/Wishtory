import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/domain/art.ts', [
["export type Pictured = Pick<CatalogItem, 'game' | 'id' | 'kind' | 'rarity' | 'paimon_key'>;", "export type Pictured = Pick<CatalogItem, 'game' | 'id' | 'name' | 'kind' | 'rarity' | 'paimon_key'>;"],
["/**\n * Enka's picture name for a Zenless item.", `/**
 * Enka's picture names for a Genshin item, the likeliest first. The bundled table (\`scripts/update-icons.mjs\`) is a snapshot of
 * Enka's store. For a character that came after it the English name is tried, whole and only its last word: that is right for
 * five in six, and without it the newest ones would only have a small, soft picture until the next version of the app.
 */
function genshinNames(item: Pictured): string[] {
  const known = genshinIcons[item.id];
  if (known || item.kind !== 'character') return known ? [known] : [];
  const words = item.name.normalize('NFD').replace(/[^A-Za-z ]/g, '').split(' ').filter(Boolean).map((word) => word[0].toUpperCase() + word.slice(1));
  return [...new Set([words.join(''), words.at(-1) ?? ''])].filter(Boolean);
}

/**
 * Enka's picture name for a Zenless item.`],
["  const name = genshinIcons[item.id], paimon = paimonName(item);\n  return character\n    ? some(name && `${ENKA}/UI_AvatarIcon_${name}.png`, name && `${ENKA}/UI_AvatarIcon_Side_${name}.png`, paimon && `${PAIMON}/characters/${paimon}.png`)\n    : some(name && `${ENKA}/UI_EquipIcon_${name}.png`, paimon && `${PAIMON}/weapons/${paimon}.png`);",
 "  const names = genshinNames(item), paimon = paimonName(item);\n  return character\n    ? some(...names.map((name) => `${ENKA}/UI_AvatarIcon_${name}.png`), paimon && `${PAIMON}/characters/${paimon}.png`)\n    : some(...names.map((name) => `${ENKA}/UI_EquipIcon_${name}.png`), paimon && `${PAIMON}/weapons/${paimon}.png`);"],
["  const name = genshinIcons[item.id], paimon = paimonName(item);\n  return character\n    ? some(name && `${ENKA}/UI_Gacha_AvatarImg_${name}.png`, paimon && `${PAIMON}/characters/full/${paimon}.png`,\n        name && `${ENKA}/UI_AvatarIcon_${name}.png`, paimon && `${PAIMON}/characters/${paimon}.png`)\n    : some(name && `${ENKA}/UI_Gacha_EquipIcon_${name}.png`, ...iconUrls(item));",
 "  const names = genshinNames(item), paimon = paimonName(item);\n  return character\n    ? some(...names.map((name) => `${ENKA}/UI_Gacha_AvatarImg_${name}.png`), paimon && `${PAIMON}/characters/full/${paimon}.png`, ...iconUrls(item))\n    : some(...names.map((name) => `${ENKA}/UI_Gacha_EquipIcon_${name}.png`), ...iconUrls(item));"]
]);
edit('src/lib/domain/art.test.ts', [
["=> ({ game: 'nap', id, kind, rarity, paimon_key: null });", "=> ({ game: 'nap', id, name: '', kind, rarity, paimon_key: null });"],
["test('an odd id or name never becomes part of an address', () => {\n  const odd: Pictured = { game: 'hk4e', id: '10000002/../x', kind: 'character', rarity: 5, paimon_key: 'a/b' };\n  expect(iconUrls(odd)).toEqual([]);\n  expect(iconUrls({ ...odd, id: '99999999' })).toEqual([]);",
 `test('every featured 5★ of Genshin has its large picture, which stays sharp on a large screen', () => {
  const soft = bannerFile.banners.filter((b) => b.game === 'hk4e').flatMap((b) => b.featured_5).map((id) => items.get(\`hk4e|\${id}\`)!)
    .filter((i) => !/\\/ui\\/UI_Gacha_(AvatarImg|EquipIcon)_/.test(artUrls(i)[0])).map((i) => i.name);
  expect(soft).toEqual([]);
});

test('a Genshin character that is newer than the list is looked for under the English name, and its small picture comes last', () => {
  const newer: Pictured = { game: 'hk4e', id: '10009999', name: 'Sangonomiya Kōkomi', kind: 'character', rarity: 5, paimon_key: 'sangonomiya_kokomi' };
  expect(path(artUrls(newer))).toEqual([
    '/ui/UI_Gacha_AvatarImg_SangonomiyaKokomi.png', '/ui/UI_Gacha_AvatarImg_Kokomi.png',
    '/MadeBaruna/paimon-moe/main/static/images/characters/full/sangonomiya_kokomi.png', '/ui/UI_AvatarIcon_SangonomiyaKokomi.png',
    '/ui/UI_AvatarIcon_Kokomi.png', '/MadeBaruna/paimon-moe/main/static/images/characters/sangonomiya_kokomi.png'
  ]);
  // What a weapon is called there has nothing to do with its name.
  expect(artUrls({ ...newer, kind: 'weapon', paimon_key: null })).toEqual([]);
});

test('an odd id or name never becomes part of an address', () => {
  const odd: Pictured = { game: 'hk4e', id: '10000002/../x', name: '../ä?', kind: 'character', rarity: 5, paimon_key: 'a/b' };
  expect(iconUrls(odd)).toEqual([]);
  expect(path(iconUrls({ ...odd, id: '99999999' }))).toEqual(['/ui/UI_AvatarIcon_A.png']);`]]);
edit('package.json', [["scripts/update-materials.test.mjs\"", "scripts/update-materials.test.mjs scripts/update-icons.test.mjs\""], ["    \"materials:update\"", "    \"icons:update\": \"node scripts/update-icons.mjs\",\n    \"materials:update\""]]);
