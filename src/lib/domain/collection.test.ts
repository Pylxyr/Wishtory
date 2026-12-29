import { describe, expect, test } from 'vitest';
import type { HistoryTable, ItemKind, OwnedItem } from '../backend/types.gen';
import { arrivalsIn, costOf, itemKey, reached, shelves, standing, type CollectionChoice } from './collection';

const owned = (name: string, rank: number, kind: ItemKind, count: number, last: string): OwnedItem => ({ item_id: name === 'New one' ? '' : name, name, kind, rank, count, first: '2025-01-01 00:00:00', last });
const ITEMS = [
  owned('Furina', 5, 'character', 1, '2026-12-15 12:00:00'), owned('Mona', 5, 'character', 4, '2025-02-01 12:00:00'), owned('Albedo', 5, 'character', 4, '2026-01-01 12:00:00'),
  owned('Amos’ Bow', 5, 'weapon', 2, '2026-03-01 12:00:00'), owned('Bennett', 4, 'character', 9, '2026-12-14 12:00:00')
];
const wall = (choice: Partial<CollectionChoice> = {}) =>
  shelves(ITEMS, { kind: 'all', rank: 'all', sort: 'newest', query: '', ...choice }).map(({ rank, kind, items }) => `${rank} ${kind}: ${items.map((i) => i.name).join(', ')}`);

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

test('finds a name as History does, together with the other filters', () => {
  expect(wall({ query: 'amos bow' })).toEqual(['5 weapon: Amos’ Bow']);
  expect(wall({ query: 'MO' })).toEqual(['5 character: Mona', '5 weapon: Amos’ Bow']);
  expect(wall({ query: 'mo', kind: 'character' })).toEqual(['5 character: Mona']);
  expect(wall({ query: 'mo', rank: 4 })).toEqual([]);
  expect(wall({ query: '  ' })).toEqual(wall());
});

describe('who stands on the stage', () => {
  const on = (choice: Partial<CollectionChoice>, last: string | null = null) =>
    standing(shelves(ITEMS, { kind: 'all', rank: 'all', sort: 'newest', query: '', ...choice }), last);

  test('the newest of the highest rank at first, whatever its kind and however the wall is sorted', () => {
    expect(on({})).toBe('Furina');
    expect(on({ sort: 'name' })).toBe('Furina');
    expect(on({ rank: 4 })).toBe('Bennett');
    const later = [...ITEMS, owned('Homa', 5, 'weapon', 1, '2026-12-16 12:00:00')];
    expect(standing(shelves(later, { kind: 'all', rank: 'all', sort: 'newest', query: '' }), null)).toBe('Homa');
  });
  test('stays for as long as it hangs on the wall, and also when nothing does', () => {
    expect(on({ sort: 'copies' }, 'Mona')).toBe('Mona');
    expect(on({ kind: 'weapon' }, 'Mona')).toBe('Amos’ Bow');
    expect(on({ query: 'nobody' }, 'Mona')).toBe('Mona');
    expect(on({ query: 'nobody' })).toBeNull();
  });
  test('somebody whom this account does not have gives way to its newest', () => {
    expect(on({}, 'Zhongli')).toBe('Furina');
  });
});

describe('the face an arrow key reaches', () => {
  // Rows of 4: 0-3, 4-7, 8-9; then a shelf of 3 in one row: 10-12; then small faces, 6 in a row: 13-18, 19-20.
  const WALL = [{ count: 10, columns: 4 }, { count: 3, columns: 4 }, { count: 8, columns: 6 }];
  const walk = (from: number, ...keys: string[]) => {
    let now = { at: from, goal: null as number | null };
    return keys.map((key) => (now = reached(WALL, now, key) ?? now).at);
  };

  test('goes on to the next row and the next shelf, and stops at both ends', () => {
    expect(walk(2, 'ArrowRight', 'ArrowRight')).toEqual([3, 4]);
    expect(walk(9, 'ArrowRight', 'ArrowLeft', 'ArrowLeft')).toEqual([10, 9, 8]);
    expect(walk(0, 'ArrowLeft', 'ArrowUp')).toEqual([0, 0]);
    expect(walk(20, 'ArrowRight', 'ArrowDown')).toEqual([20, 20]);
    expect(walk(7, 'Home', 'End')).toEqual([0, 20]);
  });
  test('up and down keep to their column, through short rows and into shelves with other columns', () => {
    expect(walk(1, 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown')).toEqual([5, 9, 11, 15]);
    // The last column: a short row gives the last it has, and the row after it the last column again.
    expect(walk(7, 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown')).toEqual([9, 12, 18, 20]);
    expect(walk(7, 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowUp', 'ArrowUp', 'ArrowUp', 'ArrowUp')).toEqual([9, 12, 18, 20, 18, 12, 9, 7]);
  });
  test('a step to the side begins a new column', () => {
    expect(walk(7, 'ArrowDown', 'ArrowLeft', 'ArrowUp')).toEqual([9, 8, 4]);
  });
  test('other keys are not its own, and an empty wall has nothing to reach', () => {
    expect(reached(WALL, { at: 3, goal: null }, 'a')).toBeNull();
    expect(reached([], { at: 0, goal: null }, 'ArrowDown')).toBeNull();
  });
});

const TABLE: HistoryTable = {
  items: [
    { item_id: 'Mona', name: 'Mona', kind: 'character', rank: 5, rank_is_known: true },
    { item_id: '', name: 'New one', kind: 'bangboo', rank: 5, rank_is_known: true }],
  banners: [{ pool: 'standard', pool_label: 'Standard', name: null }],
  id: ['4', '3', '2', '1'], time: ['2026-12-15 12:00:00', '2026-12-14 12:00:00', '2026-12-13 12:00:00', '2026-12-13 12:00:00'], item: [0, 1, 0, 0], banner: [0, 0, 0, 0],
  pity: [70, 10, 14, null], maybe_twice: [3], pity_at_least: [2], outcome: [null, null, null, null], holes: [], starts_late: []
};

test('knows every time an item came, without a pull that may be there twice', () => {
  const came = arrivalsIn(TABLE);
  expect(came(itemKey({ item_id: 'Mona', name: 'Mona' })).map((a) => [a.time.slice(0, 10), a.pity, a.atLeast])).toEqual([['2026-12-15', 70, false], ['2026-12-13', 14, true]]);
  expect(came(itemKey({ item_id: '', name: 'New one' })).map((a) => a.pity)).toEqual([10]);
  expect(came('Zhongli')).toEqual([]);
});

test('adds up what all copies took only where that is known of every one', () => {
  const came = (pity: number | null, atLeast = false) => ({ pity, atLeast });
  expect(costOf([came(70), came(14)])).toEqual({ kind: 'known', pulls: 84 });
  expect(costOf([came(14, true)])).toEqual({ kind: 'minimum', pulls: 14 });
  expect(costOf([came(null)])).toEqual({ kind: 'unknown', which: [0] });
  expect(costOf([came(70), came(14, true)])).toEqual({ kind: 'unknown', which: [1] });
  expect(costOf([came(null), came(70), came(14, true)])).toEqual({ kind: 'unknown', which: [0, 2] });
});
