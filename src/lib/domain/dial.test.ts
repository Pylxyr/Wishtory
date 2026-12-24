import { expect, test } from 'vitest';
import { chanceOf, counterOf, dialTicks, dialWords } from './dial';

/** Like Genshin's character wish: flat, then six points more on every pull from the 74th on, and certain on the 90th. */
const rates = Array.from({ length: 90 }, (_, i) => (i === 89 ? 1 : 0.006 + Math.max(0, i + 2 - 74) * 0.06));
const pool = { pity: 61, hard_pity: 90, total: 400, five_stars: 6, featured_odds: 50 as number | null, guaranteed: false as boolean | null, pool: 'character' as const };
const lit = (pity: number | null, fours: number[] = []) => dialTicks(rates, pity, fours).filter((t) => t.lit).length;

test('there is one tick for every pull, and it carries the chance of that pull', () => {
  const ticks = dialTicks(rates, 0);
  expect(ticks).toHaveLength(90);
  expect(ticks.map((t) => t.chance)).toEqual(rates);
  expect(dialTicks(rates.slice(0, 50), 0)).toHaveLength(50);
});

test('as many ticks are lit as pulls are spent', () => {
  expect(lit(0)).toBe(0);
  expect(lit(1)).toBe(1);
  expect(lit(74)).toBe(74);
  expect(lit(90)).toBe(90);
  expect(lit(null)).toBe(0);
});

test('soft pity begins where the chance does, whatever the pool', () => {
  expect(dialTicks(rates, 0).findIndex((t) => t.soft)).toBe(73);
  const flat = Array.from({ length: 50 }, (_, i) => (i === 49 ? 1 : 0.006));
  expect(dialTicks(flat, 0).filter((t) => t.soft)).toHaveLength(1); // only the pull that is certain
});

test('a 4★ marks its own pull, and never one that is not spent', () => {
  const ticks = dialTicks(rates, 12, [3, 12, 40]);
  expect(ticks.flatMap((t, i) => (t.four ? [i + 1] : []))).toEqual([3, 12]);
});

test('a counter says no more than the saved pulls prove', () => {
  expect(counterOf(pool)).toEqual({ pity: 61, atLeast: false });
  // The history begins in the middle of a run: whether the next one is guaranteed is not known either.
  expect(counterOf({ ...pool, pity: 12, total: 12, five_stars: 0, guaranteed: null })).toEqual({ pity: 12, atLeast: true });
  // It reaches back to the first pull.
  expect(counterOf({ ...pool, pity: 12, total: 12, five_stars: 0 })).toEqual({ pity: 12, atLeast: false });
  // Nothing pulled yet.
  expect(counterOf({ ...pool, pity: 0, total: 0, five_stars: 0, guaranteed: null })).toEqual({ pity: 0, atLeast: false });
  // More pulls than the guarantee allows: a 5★ is missing in between, so nobody knows where it stands.
  expect(counterOf({ ...pool, pity: 104, guaranteed: null })).toEqual({ pity: null, atLeast: false });
});

test('a pool without a featured item asks the other pools whether the history is whole', () => {
  const standard = { ...pool, pool: 'standard' as const, featured_odds: null, guaranteed: null, pity: 20, total: 20, five_stars: 0 };
  expect(counterOf(standard)).toEqual({ pity: 20, atLeast: true });
  expect(counterOf(standard, [standard, { ...pool, pity: 9, total: 9, five_stars: 0, guaranteed: false }])).toEqual({ pity: 20, atLeast: false });
  expect(counterOf(standard, [standard, { ...pool, pool: 'beginner' as const, featured_odds: null, total: 20 }])).toEqual({ pity: 20, atLeast: false });
});

test('the chance of the next pull is the one after those spent', () => {
  expect(chanceOf(rates, 0)).toBe(rates[0]);
  expect(chanceOf(rates, 78)).toBe(rates[78]);
  expect(chanceOf(rates, 95)).toBe(1);
});

test('the dial can be read out', () => {
  expect(dialWords(rates, 61, { fours: [4, 13] })).toBe('61 of 90 pulls. Soft pity from pull 74. 4★ on pulls 4 and 13.');
  expect(dialWords(rates, 61, { fours: [4], four: 'A-rank' })).toBe('61 of 90 pulls. Soft pity from pull 74. A-rank on pull 4.');
  expect(dialWords(rates, 78, {})).toBe('78 of 90 pulls. In soft pity since pull 74.');
  expect(dialWords(rates, 12, { atLeast: true })).toBe('At least 12 of 90 pulls. Soft pity from pull 74.');
  expect(dialWords(rates, null, {})).toBe('Not known how many of 90 pulls. Soft pity from pull 74.');
  expect(dialWords(Array.from({ length: 50 }, (_, i) => (i === 49 ? 1 : 0.006)), 3, {})).toBe('3 of 50 pulls.');
});
