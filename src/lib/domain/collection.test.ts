import { expect, test } from 'vitest';
import type { HistoryTable, ItemKind, OwnedItem } from '../backend/types.gen';
import { arrivals, shelves, type CollectionChoice } from './collection';

const owned = (name: string, rank: number, kind: ItemKind, count: number, last: string): OwnedItem => ({ item_id: name === 'New one' ? '' : name, name, kind, rank, count, first: '2025-01-01 00:00:00', last });
const ITEMS = [
  owned('Furina', 5, 'character', 1, '2026-12-15 12:00:00'), owned('Mona', 5, 'character', 4, '2025-02-01 12:00:00'), owned('Albedo', 5, 'character', 4, '2026-01-01 12:00:00'),
  owned('Amos’ Bow', 5, 'weapon', 2, '2026-03-01 12:00:00'), owned('Bennett', 4, 'character', 9, '2026-12-14 12:00:00')
];
const wall = (choice: Partial<CollectionChoice> = {}) =>
  shelves(ITEMS, { kind: 'all', rank: 'all', sort: 'newest', ...choice }).map(({ rank, kind, items }) => `${rank} ${kind}: ${items.map((i) => i.name).join(', ')}`);

test('the wall has the highest rank first and no empty shelf', () => {
  expect(wall()).toEqual(['5 character: Furina, Albedo, Mona', '5 weapon: Amos’ Bow', '4 character: Bennett']);
  expect(wall({ rank: 4 })).toEqual(['4 character: Bennett']);
  expect(wall({ kind: 'weapon' })).toEqual(['5 weapon: Amos’ Bow']);
  expect(wall({ kind: 'weapon', rank: 4 })).toEqual([]);
});

test('sorts by newest, by most copies and by name', () => {
  expect(wall({ kind: 'character', rank: 5, sort: 'copies' })).toEqual(['5 character: Albedo, Mona, Furina']);
  expect(wall({ kind: 'character', rank: 5, sort: 'name' })).toEqual(['5 character: Albedo, Furina, Mona']);
});

const TABLE: HistoryTable = {
  items: [
  { item_id: 'Mona', name: 'Mona', kind: 'character', rank: 5, rank_is_known: true },
  { item_id: '', name: 'New one', kind: 'bangboo', rank: 5, rank_is_known: true }],
  banners: [{ pool: 'standard', pool_label: 'Standard', name: null }],
  id: ['3', '2', '1'], time: ['2026-12-15 12:00:00', '2026-12-14 12:00:00', '2026-12-13 12:00:00'], item: [0, 1, 0], banner: [0, 0, 0],
  pity: [70, 10, 14], maybe_twice: [], pity_at_least: [2], outcome: [null, null, null], holes: [], starts_late: []
};

test('knows every time an item came and what all of them took', () => {
  const mona = arrivals(TABLE, { item_id: 'Mona', name: 'Mona' });
  expect(mona.list.map((a) => [a.time.slice(0, 10), a.pity, a.atLeast])).toEqual([['2026-12-15', 70, false], ['2026-12-13', 14, true]]);
  expect([mona.pulls, mona.atLeast]).toEqual([84, true]);
  expect(arrivals(TABLE, { item_id: '', name: 'New one' })).toMatchObject({ pulls: 10, atLeast: false });
});
