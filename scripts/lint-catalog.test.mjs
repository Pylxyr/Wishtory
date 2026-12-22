import test from 'node:test';
import assert from 'node:assert/strict';
import { isClock, lintBanners, lintCatalog, lintDirectory } from './lint-catalog.mjs';

const items = [
  { game: 'hk4e', id: '1', name: 'Venti', aliases: [], rarity: 5, kind: 'character', traits: { element: 'anemo' }, paimon_key: 'venti' },
  { game: 'hk4e', id: '2', name: 'Barbara', rarity: 4, kind: 'character', traits: { element: 'hydro' } },
  { game: 'hk4e', id: '3', name: 'Bow', rarity: 5, kind: 'weapon' },
];
const catalog = (list) => ({ schema_version: 1, catalog_version: 1, generated_at: '2026-01-01T00:00:00Z', items: list });
const banner = { id: 'a', game: 'hk4e', pool: 'character', name: 'A', start: '2026-01-01 18:00:00', end: '2026-01-21 17:59:59', featured_5: ['1'], featured_4: ['2'] };
const banners = (...list) => ({ schema_version: 1, banners_version: 1, generated_at: '2026-01-01T00:00:00Z', banners: list });
const only = (errors, pattern) => {
  assert.equal(errors.length, 1, errors.join('\n'));
  assert.match(errors[0], pattern);
};

test('the checked-in feeds pass', async () => {
  assert.deepEqual(await lintDirectory('catalog'), []);
});

test('a good catalog and banner list have no problems', () => {
  assert.deepEqual(lintCatalog(catalog(items)), []);
  assert.deepEqual(lintBanners(banners(banner), items), []);
});

test('items released apps refuse are named', () => {
  const withItem = (change) => lintCatalog(catalog([{ ...items[0], ...change }]));
  only(withItem({ traits: { element: 'void' } }), /released apps refuse element "void"/);
  only(withItem({ traits: {} }), /no element/);
  only(withItem({ rarity: 6 }), /rarity 6/);
  only(withItem({ kind: 'light_cone', traits: {} }), /does not exist in this game/);
  only(withItem({ extra: 1 }), /unknown field/);
  only(lintCatalog(catalog([items[0], items[0]])), /duplicate item id/);
});

test('banner mistakes are named', () => {
  const withBanner = (change) => lintBanners(banners({ ...banner, ...change }), items);
  only(withBanner({ featured_5: ['9'] }), /not in the catalog/);
  only(withBanner({ featured_5: ['2'], featured_4: [] }), /has rarity 4, not 5/);
  only(withBanner({ featured_5: ['3'] }), /not for a character banner/);
  only(withBanner({ start: '2026-02-01 00:00:00' }), /starts after it ends/);
  only(withBanner({ end: '2026-02-30 00:00:00' }), /not a real/);
  only(withBanner({ pool: 'collab' }), /unknown game or pool/);
  only(lintBanners(banners(banner, { ...banner, featured_5: ['1'], featured_4: [], start: '2027-01-01 00:00:00', end: '2027-01-02 00:00:00' }), items), /duplicate banner id/);
});

test('overlapping banners of one channel may not feature the same item', () => {
  const second = { ...banner, id: 'b', featured_4: [], start: '2026-01-21 17:59:59', end: '2026-02-01 00:00:00' };
  only(lintBanners(banners(banner, second), items), /overlaps a/);
  assert.deepEqual(lintBanners(banners(banner, { ...second, start: '2026-01-21 18:00:00' }), items), []);
  assert.deepEqual(lintBanners(banners(banner, { ...second, id: 'b-rescreening' }), items), []);
});

test('isClock refuses dates that do not exist', () => {
  assert.ok(isClock('2028-02-29 23:59:59'));
  for (const bad of ['2026-02-29 00:00:00', '2026-13-01 00:00:00', '2026-01-01 24:00:00', '2026-01-01', 7]) assert.ok(!isClock(bad), String(bad));
});
