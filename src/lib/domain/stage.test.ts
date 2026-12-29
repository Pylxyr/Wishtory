import { expect, test } from 'vitest';
import type { PoolKey } from '../backend/types.gen';
import { upcomingAt, type TimedBanner } from './banners';
import { alwaysOpen, below, beside, castOf, groupsOf, inLines, openPools, roomOf, stagesOf, type Cast, type Stage } from './stage';

const banner = (id: string, pool: PoolKey, featured5: string[], start = 0, end: number | null = 100, featured4: string[] = []): TimedBanner =>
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

test('a banner without a named end says nothing about one, and is not the same as no banner', () => {
  const forever = banner('forever', 'collab', ['2'], 0, null);
  const [alone] = stagesOf([{ pool: 'collab' }], [forever], []);
  expect(alone).toMatchObject({ runs: true, ends: null, sameEnd: true });
  const [mixed] = stagesOf([{ pool: 'collab' }], [banner('soon', 'collab', ['1'], 0, 50), forever], []);
  expect(mixed).toMatchObject({ runs: true, ends: 50, sameEnd: false });
  expect(stagesOf([{ pool: 'collab' }], [], [])[0]).toMatchObject({ runs: false, ends: null });
  expect(stagesOf([{ pool: 'collab_weapon' }], [forever], [])[0], 'it is on, but nobody says who').toMatchObject({ runs: true, featured: [], ends: null });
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

test('faces of one banner stand together under its name', () => {
  const [stage] = stagesOf(pools, [banner('main', 'character', ['1'], 0, 50), banner('phase', 'character', ['2', '3', '4'], 0, 50)], []);
  expect(groupsOf(stage.featured).map((g) => [g.banner.name, g.from, g.count])).toEqual([['main', 0, 1], ['phase', 1, 3]]);
  expect(groupsOf([])).toEqual([]);
});

test('a pool that never closes is told from one that has no banner now', () => {
  expect((['standard', 'bangboo', 'chronicled', 'collab', 'character'] as const).map(alwaysOpen)).toEqual([true, true, false, false, false]);
});

test('without an account the strip has the pools that are open to everybody now', () => {
  const all = (['character', 'weapon', 'standard', 'collab', 'collab_weapon', 'beginner'] as const).map((key) => ({ key }));
  expect(openPools(all, []).map((p) => p.key)).toEqual(['character', 'weapon', 'standard']);
  // The Light Cone warp of a collaboration has no banner of its own in the catalog. It opens with that of the characters.
  expect(openPools(all, [banner('c', 'collab', ['1'])]).map((p) => p.key)).toEqual(['character', 'weapon', 'standard', 'collab', 'collab_weapon']);
  expect(openPools(all, null), 'not known yet: nobody has named an end for the collaborations').toEqual(openPools(all, [banner('c', 'collab', ['1'])]));
});

test('what stands on a stage: a painting, a cutout or a thing, and one face where no banner runs', () => {
  const [characters, weapons, chronicled] = stagesOf(pools, [banner('c', 'character', ['1', '2']), banner('w', 'weapon', ['5'])], []);
  expect(castOf('genshin', characters)).toEqual({ kind: 'character', banners: [2], bare: false });
  expect(castOf('zenless', characters)).toEqual({ kind: 'cutout', banners: [2], bare: false });
  expect(castOf('genshin', weapons)).toEqual({ kind: 'weapon', banners: [1], bare: false });
  expect(castOf('star_rail', weapons).kind).toBe('framed');
  expect(castOf('zenless', weapons, false)).toEqual({ kind: 'print', banners: [1], bare: false });
  expect(castOf('genshin', chronicled)).toEqual({ kind: 'character', banners: [1], bare: false });
  expect(castOf('genshin', chronicled, false).bare).toBe(true); // no banner, and never a 5★ either
  const [two] = stagesOf(pools, [banner('main', 'character', ['1'], 0, 50), banner('phase', 'character', ['2', '3', '4'], 0, 50)], []);
  expect(castOf('star_rail', two).banners).toEqual([1, 3]);
});

// ---- How many fit. Sizes are in rem, as the page has them. ----

/** A stage with so many faces, or with so many for each of its banners. */
const room = (faces: number | number[], kind: Cast['kind'] = 'character'): Cast => ({ kind, banners: [faces].flat(), bare: false });
const genshin = [room(2), room(2, 'weapon'), room(1), room(1)];
const zenless = [room(2, 'cutout'), room(2, 'print'), room(1, 'cutout'), room(1, 'print')];
/** The space of the stages in a window, in rem. */
const space = ([w, h]: readonly [number, number]) => {
  const rem = Math.min(25.6, Math.max(16, 6.4 + Math.min(w * 0.005, h * 0.008889)));
  return { width: w / rem - 10, height: h / rem - 11 };
};

test('the chosen stage is always there, however small the window', () => {
  for (const size of [[640, 480], [960, 504], [960, 1008], [1080, 1920]] as const) expect(beside(genshin, 0, space(size))).toEqual([0]);
  expect(beside([room(5)], 0, { width: 20, height: 40 })).toEqual([0]);
  expect(beside(genshin, 0, { width: 0, height: 0 })).toEqual([0]); // a window that is not shown yet
});

test('on a common screen two paintings and the dial have it to themselves', () => {
  for (const size of [[1280, 720], [1366, 768], [1920, 1080], [2560, 1440], [3840, 2160]] as const) expect(beside(genshin, 0, space(size))).toEqual([0]);
});

test('a wider one takes the next pools in as well, an ultrawide one all of them', () => {
  const alone = [room(1), room(1, 'weapon'), room(1)]; // one character leaves room that two would need
  for (const size of [[2560, 1080], [3440, 1440], [3840, 1600]] as const) expect(beside(alone, 0, space(size)).slice(0, 2)).toEqual([0, 1]);
  expect(beside(genshin, 0, space([5120, 1440]))).toEqual([0, 1, 2, 3]);
  expect(beside(zenless, 0, space([5120, 1440]))).toEqual([0, 1, 2, 3]);
});

test('after the last pool it goes on with the first, and no pool stands there twice', () => {
  expect(beside(zenless, 2, { width: 900, height: 60 })).toEqual([2, 3, 0, 1]);
});

test('a pool with nothing to show stands beside no other, and only on the stage where it was chosen', () => {
  const pools = [room(1), { ...room(1), bare: true }, room(1, 'weapon')];
  expect(beside(pools, 0, { width: 900, height: 60 })).toEqual([0, 2]);
  expect(beside(pools, 1, { width: 900, height: 60 })).toEqual([1, 2, 0]);
  expect(below([room(1, 'weapon'), { ...room(1), bare: true }, room(1, 'weapon')], 0, { width: 100, height: 300 })).toEqual([0, 2]);
});

test('a low window has no room for a second stage, however wide it is', () => {
  expect(beside(genshin, 0, { width: 400, height: 25 })).toEqual([0]);
});

test('a stage needs more room for more faces, less for a weapon than for a painting, and less where it stands aside', () => {
  expect(roomOf(room(2), { height: 50 })).toBeGreaterThan(roomOf(room(1), { height: 50 }));
  expect(roomOf(room(1), { height: 50 })).toBeGreaterThan(roomOf(room(1, 'weapon'), { height: 50 }));
  expect(roomOf(room(2), { height: 50, aside: true })).toBeLessThan(roomOf(room(2), { height: 50 }));
  // A blade is slender and a print is square: in the same room it would stay low, under an empty half.
  expect(roomOf(room(2, 'print'), { height: 60, aside: true })).toBeGreaterThan(1.3 * roomOf(room(2, 'weapon'), { height: 60, aside: true }));
});

test('the chosen stage keeps its dial beside the art, whoever stands next to it', () => {
  // A stage less wide than 1.2 times its height puts the dial under the art, and would be the smaller-looking one of two.
  const pools = zenless;
  for (const size of [[1920, 1080], [2560, 1080], [2560, 1440], [3440, 1440], [3840, 1600], [3840, 2160], [5120, 1440]] as const) {
    const { width, height } = space(size);
    for (let chosen = 0; chosen < pools.length; chosen++) {
      const row = beside(pools, chosen, { width, height });
      const share = roomOf(pools[chosen], { height }) / row.reduce((all, i, n) => all + roomOf(pools[i], { height, aside: n > 0 }), 0);
      if (row.length > 1) expect(share * (width - 2 * (row.length - 1)), `${size}, pool ${chosen}`).toBeGreaterThanOrEqual(1.2 * height);
    }
  }
});

// ---- An upright window has its room above and below. ----

test('two paintings of two banners stand one over the other in an upright window, and two figures beside each other', () => {
  expect(inLines(room([1, 1]))).toBe(true); // they are wider than high
  expect(inLines(room([1, 1], 'cutout'))).toBe(false); // people who stand are not
  expect(inLines(room([1, 1], 'weapon'))).toBe(false);
  expect(inLines(room([1, 3], 'weapon'))).toBe(true); // four in one row would be small
  expect(inLines(room([2]))).toBe(false); // one banner is one line
  expect(inLines(room([4], 'cutout'))).toBe(false);
});

const upright = [[1080, 1920], [1440, 2560], [2160, 3840]] as const;

test('an upright window shows the next pool under a stage that does not fill it', () => {
  const pools = zenless;
  for (const size of upright) {
    expect(below(pools, 0, space(size)).slice(0, 2), String(size)).toEqual([0, 1]);
    expect(below(pools, 1, space(size)).slice(0, 2), String(size)).toEqual([1, 2]);
    expect(below(pools, 3, space(size)).slice(0, 2), String(size)).toEqual([3, 0]); // after the last comes the first
    expect(below(pools, 2, space(size)), String(size)).toEqual([2]); // one person alone fills it
  }
});

test('a stage that fills an upright window has it to itself', () => {
  const pools = [room([1, 1]), room([1, 3]), room(1)];
  for (const size of upright) for (let i = 0; i < pools.length; i++) expect(below(pools, i, space(size)), `${size}, pool ${i}`).toEqual([i]);
  expect(below([room([1, 3], 'weapon'), room(1)], 0, space([1080, 1920]))).toEqual([0]);
});

test('a window that is not much higher than wide shows one stage', () => {
  expect(below([room(2, 'cutout'), room(2, 'weapon')], 0, space([960, 1008]))).toEqual([0]);
  expect(below([room(2, 'weapon'), room(1)], 0, { width: 0, height: 0 })).toEqual([0]); // a window that is not shown yet
});
