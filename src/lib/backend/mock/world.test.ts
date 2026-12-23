import { describe, expect, test } from 'vitest';
import type { PoolPity } from '../types.gen';
import { runningAt, schedule } from '../../domain/banners';
import { pools } from './game-data';
import { readOptions } from './options';
import { World } from './world';

const world = (search = '') => new World(readOptions(search));
/** Every number anywhere in an answer. */
function numbers(value: unknown): number[] {
  if (typeof value === 'number') return [value];
  return value && typeof value === 'object' ? Object.values(value).flatMap(numbers) : [];
}

test('the mock covers the cases a page has to handle', () => {
  const all: PoolPity[] = world().accounts.flatMap((a) => a.analysis.pity());
  expect(all.some((p) => p.soft_pity != null && p.pity >= p.soft_pity), 'a pool in soft pity').toBe(true);
  expect(all.some((p) => p.guaranteed), 'a guaranteed featured 5★').toBe(true);
  expect(all.some((p) => p.featured_odds != null && p.guaranteed === null), 'nobody knows whether it is guaranteed').toBe(true);
  expect(all.some((p) => p.featured_odds != null && p.recent_fives.some((f) => f.outcome === null)), 'a 5★ nobody can judge').toBe(true);
  expect(all.some((p) => p.incomplete), 'a pool with a gap').toBe(true);
  expect(world().accounts.some((a) => a.summary.pull_count === 0), 'an account without pulls').toBe(true);
});

test('two character banners run in Genshin and Star Rail and one in Zenless, whatever the day', () => {
  const w = world();
  const running = (game: 'genshin' | 'star_rail' | 'zenless') => runningAt(schedule(w.banners, game, 8), w.now).filter((b) => b.pool === 'character').length;
  expect([running('genshin'), running('star_rail'), running('zenless')]).toEqual([2, 2, 1]);
});

test('the counters are the ones the approved look shows', () => {
  const pity = (game: string) => world().accounts.find((a) => a.game === game)!.analysis.pity().map((p) => p.pity);
  expect(pity('genshin').slice(0, 2)).toEqual([61, 33]);
  expect(pity('star_rail')).toEqual([78, 29, 7]);
  expect(pity('zenless')).toEqual([12, 51, 30, 8]);
});

test('a pool has a counter while it is open, before the first pull too, and none after it', () => {
  const shown = (search: string, game: string) => world(search).accounts.filter((a) => a.game === game).map((a) => a.analysis.pity().map((p) => p.pool));
  const usual = ['character', 'weapon', 'standard'];
  expect(shown('', 'star_rail')).toEqual([usual, usual]);
  const warps = shown('?day=2026-09-01', 'star_rail');
  expect(warps[1], 'an account without pulls').toEqual(expect.arrayContaining([...usual, 'collab', 'collab_weapon']));
  expect(shown('?day=2026-09-01', 'zenless')[0]).toEqual(expect.arrayContaining(['rescreening', 'reverberation']));
  expect(shown('?day=2026-09-05', 'star_rail')).toEqual([usual, usual]);
  const empty = world('?day=2026-09-01').accounts.find((a) => a.summary.pull_count === 0)!.analysis.pity().find((p) => p.pool === 'collab')!;
  expect(empty).toMatchObject({ pity: 0, total: 0, soft_pity: 74, featured_odds: 50, guaranteed: false, avg_five_pity: null, recent_fives: [] });
});

test('the same seed gives the same pulls and another seed gives others', () => {
  const names = (search: string) => world(search).accounts[0].pulls.map((p) => p.item.name).join();
  expect(names('')).toBe(names(''));
  expect(names('?seed=8')).not.toBe(names(''));
});

test('the soft-pity curve reproduces the published overall rate', () => {
  for (const list of Object.values(pools)) for (const p of list) {
    expect(p.rates).toHaveLength(p.hard);
    expect(p.rates.at(-1)).toBe(1);
    if (p.soft == null) continue;
    let pulls = 0, still = 1;
    for (const r of p.rates) { pulls += still; still *= 1 - r; }
    expect(1 / pulls).toBeCloseTo(p.overall, 6);
  }
});

describe.each([0, 1, 220, 50_000])('with %i pulls', (count) => {
  const accounts = world(`?pulls=${count}`).accounts;

  test('every answer keeps the promises of the contract', () => {
    for (const { analysis, summary } of accounts) {
      const pity = analysis.pity(), history = analysis.history(), insights = analysis.insights();
      expect(numbers([pity, insights]).every(Number.isFinite)).toBe(true);
      expect(pity.reduce((n, p) => n + p.total, 0)).toBe(summary.pull_count);
      expect(insights.total).toBe(summary.pull_count);
      expect(insights.months.reduce((n, m) => n + m.pulls, 0)).toBe(summary.pull_count);
      for (const column of ['id', 'time', 'item', 'banner', 'pity', 'outcome'] as const) expect(history[column]).toHaveLength(summary.pull_count);
      expect(history.time).toEqual([...history.time].sort().reverse());
      for (const p of pity) {
        expect(p.rates).toHaveLength(p.hard_pity);
        expect(p.recent_fives.length).toBeLessThanOrEqual(50);
        const plan = analysis.plan(p.pool, 2);
        expect(plan.cdf[0]).toBe(0);
        expect(plan.cdf.at(-1)).toBe(1);
        expect(plan.cdf.every((v, i) => i === 0 || v >= plan.cdf[i - 1])).toBe(true);
      }
    }
  });
});

test('a refresh adds a 5★ and says so', () => {
  const account = world().accounts[0];
  const before = account.analysis.pity()[0];
  const { highlights, added } = account.makeTenPull();
  const after = account.analysis.pity()[0];
  expect(added).toBe(10);
  expect(highlights).toMatchObject([{ rank: 5, pool: 'character', pity: before.pity + 7, outcome: 'guaranteed' }]);
  expect(after).toMatchObject({ five_stars: before.five_stars + 1, pity: 3, guaranteed: false });
  expect(after.recent_fives[0].name).toBe(highlights[0].name);
});
