import { expect, test } from 'vitest';
import type { PoolKey } from '../backend/types.gen';
import { upcomingAt, type TimedBanner } from './banners';
import { beside, roomOf, stagesOf, type Stage } from './stage';

const banner = (id: string, pool: PoolKey, featured5: string[], start = 0, end = 100, featured4: string[] = []): TimedBanner =>
  ({ id, pool, name: id, start, end, featured5, featured4 });
const pools: { pool: PoolKey }[] = [{ pool: 'character' }, { pool: 'weapon' }, { pool: 'chronicled' }, { pool: 'standard' }];
const faces = (stage: Stage) => stage.featured.map((f) => f.id);

test('every pool has a stage, in the order of the game, with or without a banner', () => {
  const stages = stagesOf(pools, [banner('w', 'weapon', ['5']), banner('c', 'character', ['1', '2'])], []);
  expect(stages.map((s) => s.pool)).toEqual(['character', 'weapon', 'chronicled', 'standard']);
  expect(stages.map((s) => s.featured.length)).toEqual([2, 1, 0, 0]);
});

test('two banners of one pool share its stage, and each face keeps its own banner and end', () => {
  const [stage] = stagesOf(pools, [banner('soon', 'character', ['1'], 0, 50), banner('late', 'character', ['2'], 0, 90)], []);
  expect(faces(stage)).toEqual(['1', '2']);
  expect(stage.featured.map((f) => [f.banner.name, f.banner.end])).toEqual([['soon', 50], ['late', 90]]);
  expect(stage.ends).toBe(50);
  expect(stage.sameEnd).toBe(false);
});

test('none, one, two and four faces, and an item on two banners stands there once', () => {
  const count = (...lists: string[][]) => stagesOf(pools, lists.map((l, i) => banner(String(i), 'character', l)), [])[0].featured.length;
  expect([count(), count(['1']), count(['1', '2']), count(['1', '2', '3', '4'])]).toEqual([0, 1, 2, 4]);
  expect(count(['1', '2'], ['2', '3'])).toBe(3);
  const both = [banner('a', 'character', ['1'], 0, 50, ['7', '8']), banner('b', 'character', ['2'], 0, 50, ['8', '9'])];
  expect(stagesOf(pools, both, [])[0].fours).toEqual(['7', '8', '9']);
});

test('what comes next are the nearest banners of that pool, all that open together', () => {
  const list = [
    banner('far', 'weapon', ['8'], 400, 500), banner('near', 'weapon', ['9'], 200, 300),
    banner('with it', 'weapon', ['7'], 200, 250), banner('other', 'standard', [], 100, 300)
  ];
  const stages = stagesOf(pools, [], upcomingAt(list, 0));
  expect(stages[1].next.map((b) => b.name)).toEqual(['near', 'with it']);
  expect(stages[0].next).toEqual([]);
});

test('a pool whose banner has just ended keeps its stage and its dial', () => {
  expect(stagesOf(pools, [], [])[0]).toMatchObject({ pool: 'character', featured: [], ends: null });
});

// ---- How many fit. Sizes are in rem, as the page has them. ----

const room = (faces: number, kind: 'character' | 'weapon' | 'cutout' = 'character') => ({ faces, kind });
const genshin = [room(2), room(2, 'weapon'), room(0), room(0)];
const starRail = [room(1), room(1, 'weapon'), room(0)];
const zenless = [room(2, 'cutout'), room(2, 'weapon'), room(0), room(0)];
/** The space of the stage in a window, in rem. */
const space = ([w, h]: readonly [number, number]) => {
  const rem = Math.min(25.6, Math.max(16, 6.4 + Math.min(w * 0.005, h * 0.008889)));
  return { width: w / rem - 10, height: h / rem - 11 };
};

test('the chosen stage is always there, however small the window', () => {
  for (const size of [[640, 480], [960, 504], [960, 1008], [1080, 1920]] as const) expect(beside(genshin, 0, space(size))).toEqual([0]);
  expect(beside([room(5)], 0, { width: 20, height: 40 })).toEqual([0]);
  expect(beside(genshin, 0, { width: 0, height: 0 })).toEqual([0]); // a window that is not shown yet
});

test('a common screen shows one stage, large', () => {
  for (const size of [[1280, 720], [1366, 768], [1920, 1080], [2560, 1440], [3840, 2160]] as const) {
    expect(beside(genshin, 0, space(size))).toEqual([0]);
    expect(beside(starRail, 0, space(size))).toEqual([0]);
  }
});

test('an ultrawide one is filled with the next pools', () => {
  expect(beside(genshin, 0, space([5120, 1440])).slice(0, 2)).toEqual([0, 1]);
  expect(beside(zenless, 0, space([5120, 1440])).slice(0, 2)).toEqual([0, 1]);
  expect(beside(starRail, 0, space([3440, 1440])).slice(0, 2)).toEqual([0, 1]);
  expect(beside(genshin, 0, space([3440, 1440]))).toEqual([0]); // two paintings and a dial fill it by themselves
});

test('after the last pool it goes on with the first, and no pool stands there twice', () => {
  const all = beside(zenless, 2, { width: 900, height: 60 });
  expect(all).toEqual([2, 3, 0, 1]);
});

test('a stage needs more room for more faces, and less for a weapon than for a painting', () => {
  expect(roomOf(room(2), 50)).toBeGreaterThan(roomOf(room(1), 50));
  expect(roomOf(room(1), 50)).toBeGreaterThan(roomOf(room(1, 'weapon'), 50));
  expect(roomOf(room(0), 50)).toBeGreaterThan(0);
});
