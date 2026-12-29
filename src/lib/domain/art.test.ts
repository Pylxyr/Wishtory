import { expect, test } from 'vitest';
import bannerFile from '../../../catalog/banners.json';
import catalogFile from '../../../catalog/catalog.json';
import { artUrls, iconUrls, type Pictured } from './art';

const items = new Map((catalogFile.items as (Pictured & { name: string })[]).map((i) => [`${i.game}|${i.id}`, i]));
const zenless = (id: string, kind: string, rarity: number): Pictured => ({ game: 'nap', id, name: '', kind, rarity, paimon_key: null });
const path = (urls: string[]) => urls.map((u) => new URL(u).pathname);

test('every featured 5★ of every banner has a portrait and an artwork address', () => {
  // The bundled picture table is a snapshot, so an item that came after it must be covered by the naming rule.
  const without = bannerFile.banners.flatMap((b) => b.featured_5.map((id) => items.get(`${b.game}|${id}`) ?? { id, name: 'not in the catalog' }))
    .filter((i) => !('game' in i) || !iconUrls(i).length || !artUrls(i).length).map((i) => `${i.name} (${i.id})`);
  expect(without).toEqual([]);
});

test('a new Zenless item gets the address its naming rule gives, and nothing is guessed without one', () => {
  expect(path(artUrls(zenless('1701', 'character', 5)))).toEqual(['/ui/zzz/IconRole1701.png', '/ui/zzz/IconRoleCircle1701.png']);
  expect(path(iconUrls(zenless('14170', 'weapon', 5)))).toEqual(['/ui/zzz/Weapon_S_1701.png']);
  expect([iconUrls(zenless('13999', 'weapon', 4)), artUrls(zenless('1099', 'character', 4))]).toEqual([[], []]);
});

test('every featured 5★ of Genshin has its large picture, which stays sharp on a large screen', () => {
  const soft = bannerFile.banners.filter((b) => b.game === 'hk4e').flatMap((b) => b.featured_5).map((id) => items.get(`hk4e|${id}`)!)
    .filter((i) => !/\/ui\/UI_Gacha_(AvatarImg|EquipIcon)_/.test(artUrls(i)[0])).map((i) => i.name);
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
  expect(path(iconUrls({ ...odd, id: '99999999' }))).toEqual(['/ui/UI_AvatarIcon_A.png']);
  expect(iconUrls(undefined)).toEqual([]);
});
