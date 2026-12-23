import { expect, test } from 'vitest';
import bannerFile from '../../../catalog/banners.json';
import catalogFile from '../../../catalog/catalog.json';
import { artUrls, iconUrls, type Pictured } from './art';

const items = new Map((catalogFile.items as (Pictured & { name: string })[]).map((i) => [`${i.game}|${i.id}`, i]));
const zenless = (id: string, kind: string, rarity: number): Pictured => ({ game: 'nap', id, kind, rarity, paimon_key: null });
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

test('an odd id or name never becomes part of an address', () => {
  const odd: Pictured = { game: 'hk4e', id: '10000002/../x', kind: 'character', rarity: 5, paimon_key: 'a/b' };
  expect(iconUrls(odd)).toEqual([]);
  expect(iconUrls({ ...odd, id: '99999999' })).toEqual([]);
  expect(iconUrls(undefined)).toEqual([]);
});
