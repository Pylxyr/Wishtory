import { expect, test } from 'vitest';
import type { PoolKey } from '../backend/types.gen';
import { closeness, inSoftPity, pityBar, fourWithin } from './pity';

const pools = [
  { pool: 'character', hard_pity: 90, soft_pity: 74 }, { pool: 'weapon', hard_pity: 80, soft_pity: 63 }, { pool: 'beginner', hard_pity: 50, soft_pity: null }
] as const;
const bar = (rank: number, pity: number | null, pool: PoolKey | null) => pityBar({ rank, pity, pool }, pools);

test('a pull is measured against its own pool', () => {
  expect(bar(5, 72, 'weapon')).toEqual({ percent: 90, soft: true });
  expect(bar(5, 62, 'weapon')?.soft).toBe(false);
  expect(bar(5, 73, 'character')?.soft).toBe(false);
  expect(bar(5, 45, 'beginner')).toEqual({ percent: 90, soft: false });
});

test('a 4★ is out of ten in every pool and never soft', () => {
  expect(bar(4, 5, 'weapon')).toEqual({ percent: 50, soft: false });
});

test('an unknown pool counts to 90, and the bar never runs past full', () => {
  expect(bar(5, 74, null)).toEqual({ percent: (74 / 90) * 100, soft: true });
  expect(bar(5, 104, 'character')?.percent).toBe(100);
});

test('no bar without a pity figure or below 4★', () => {
  expect([bar(5, null, 'weapon'), bar(3, 4, 'weapon')]).toEqual([null, null]);
});

test('closeness to soft pity, or to the guarantee where there is none', () => {
  expect(closeness({ pity: 37, soft_pity: 74, hard_pity: 90 })).toBe(0.5);
  expect(closeness({ pity: 80, soft_pity: 74, hard_pity: 90 })).toBe(1);
  expect(closeness({ pity: 25, soft_pity: null, hard_pity: 50 })).toBe(0.5);
  expect(inSoftPity({ pity: 74, soft_pity: 74 })).toBe(true);
});

test('says by when a 4★ is certain, and nothing where missing pulls can have had one', () => {
  const pool = { four_pity: 3, four_at_least: false, incomplete: false, total: 40 };
  expect(fourWithin('4★', pool)).toBe('4★ within 7 pulls');
  expect(fourWithin('A-Rank', { ...pool, four_pity: 9 })).toBe('A-Rank on the next pull');
  expect(fourWithin('4★', { ...pool, four_pity: 12 })).toBe('4★ on the next pull'); // a 5★ took the place of the tenth
  expect(fourWithin('4★', { ...pool, four_at_least: true })).toBe('4★ within 7 pulls'); // the history begins in the middle: at most
  expect(fourWithin('4★', { ...pool, four_at_least: true, incomplete: true })).toBeNull();
  expect(fourWithin('4★', { ...pool, total: 0 })).toBeNull();
});
