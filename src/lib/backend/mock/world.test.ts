import { describe, expect, test } from 'vitest';
import type { PoolPity } from '../types.gen';
import { runningAt, schedule } from '../../domain/banners';
import { bannersFor, pools } from './game-data';
import { invoke } from '.';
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
  expect(world().accounts.some((a) => a.summary.pull_count === 0), 'an account without pulls').toBe(true);
});

test('each account shows the case the README names', () => {
  const { accounts } = world();
  const of = (nickname: string) => accounts.find((a) => a.nickname === nickname)!.analysis;
  const pool = (nickname: string, key: string) => of(nickname).pity().find((p) => p.pool === key)!;

  // A history from the first day on: nothing in it is "at least".
  expect(of('Lumine').pity().some((p) => p.at_least || p.incomplete)).toBe(false);
  expect(of('Lumine').history().pity_at_least).toEqual([]);
  expect(of('Lumine').pity().some((p) => p.recent_fives.some((f) => f.at_least))).toBe(false);

  // One that begins in the middle of a run: a counter that is a minimum, and a guarantee nobody knows.
  expect(pool('Aether', 'weapon')).toMatchObject({ pity: 14, total: 14, at_least: true, incomplete: false, guaranteed: null, avg_five_pity: null });
  expect(pool('Aether', 'character')).toMatchObject({ pity: 5, at_least: false });
  expect(pool('Aether', 'character').recent_fives.at(-1)).toMatchObject({ at_least: true });
  const { pity, pity_at_least } = of('Aether').history();
  expect(pity_at_least.length).toBeGreaterThan(0);
  expect([...pity_at_least].sort((a, b) => a - b)).toEqual(pity_at_least);
  expect(pity_at_least.every((i) => pity[i] !== null)).toBe(true);

  // Pulls that nobody saved, since the last 5★ and long ago.
  expect(pool('Wise', 'character')).toMatchObject({ pity: 12, at_least: true, incomplete: true, guaranteed: null });
  expect(of('Wise').plan('character', 1)).toMatchObject({ pity: 12, incomplete: true, at_least: true, guaranteed: null });
  const settled = pool('Wise', 'weapon');
  expect(settled).toMatchObject({ pity: 20, at_least: false, incomplete: true, guaranteed: false });
  expect(settled.recent_fives.filter((f) => f.at_least)).toHaveLength(1);
  const { luck, total } = of('Wise').insights().pools.find((p) => p.pool === 'weapon')!;
  expect(luck!.pulls, 'luck is measured on one side of the gap').toBeLessThan(total);

  // Each has its place in the history, between the two saved pulls of its pool where a counter begins again. No other account has one.
  const table = of('Wise').history();
  expect(table.holes.map((hole) => hole.pool)).toEqual(['character', 'weapon']);
  for (const { pool, pool_label, before, from, to } of table.holes) {
    const own = table.time.flatMap((time, i) => (table.banners[table.banner[i]].pool === pool ? [{ time, i }] : []));
    expect(table.banners.find((b) => b.pool === pool)!.pool_label).toBe(pool_label);
    expect(own.findLast(({ i }) => i < before)!.time).toBe(to);
    expect(own.find(({ i }) => i >= before)!.time).toBe(from);
  }
  expect(accounts.filter((a) => a.nickname !== 'Wise').flatMap((a) => a.analysis.history().holes)).toEqual([]);
  expect(table.starts_late).toEqual([]);
  expect(of('Aether').history().starts_late).toEqual(['character', 'weapon', 'standard']);

  // No pull at all: nobody knows what was before.
  expect(accounts.find((a) => a.summary.pull_count === 0)!.analysis.pity()[0]).toMatchObject({ total: 0, at_least: true, guaranteed: null });
});

test('only the person knows whether pulls are missing before the first saved one', () => {
  const account = world().accounts.find((a) => a.nickname === 'Aether')!;
  const weapon = () => account.analysis.pity().find((p) => p.pool === 'weapon')!;
  const [gap] = weapon().gaps;
  expect(gap.from).toBeNull();
  expect(gap.missing).toBeNull();
  expect(gap.to < account.pulls[0].time).toBe(true);
  // "I made no pulls in that time": the first run begins with the first saved pull, in every pool.
  expect(account.answerGap(gap, 'nothing')).toBe(true);
  expect(weapon()).toMatchObject({ pity: 14, at_least: false, guaranteed: false, gaps: [{ ...gap, missing: 'nothing' }] });
  expect(account.analysis.pity().some((p) => p.at_least)).toBe(false);
  expect(account.answerGap(gap, null), 'taken back').toBe(true);
  expect(weapon()).toMatchObject({ at_least: true, guaranteed: null, gaps: [gap] });
  expect(account.answerGap({ ...gap, to: '2020-01-01 00:00:00' }, 'nothing'), 'nobody asked about this').toBe(false);
  expect(world().accounts.filter((a) => !['Aether', 'Caelus'].includes(a.nickname)).flatMap((a) => a.analysis.pity()).flatMap((p) => p.gaps)).toEqual([]);
});

test('only the person knows whether pulls are missing between two files', () => {
  const account = world().accounts.find((a) => a.nickname === 'Caelus')!;
  const character = () => account.analysis.pity().find((p) => p.pool === 'character')!;
  const before = character(), [gap] = before.gaps;
  expect(gap.missing).toBeNull();
  expect(Date.parse(gap.to) - Date.parse(gap.from!)).toBeGreaterThan(100 * 86_400_000);
  expect(account.pulls.some((p) => p.time >= gap.from! && p.time <= gap.to)).toBe(false);
  // It lies in the open run, so the counter begins again behind it.
  expect(before.recent_fives[0].time < gap.from!).toBe(true);
  expect(before).toMatchObject({ at_least: true, incomplete: true, guaranteed: null });
  expect(before.pity).toBeGreaterThan(5);
  expect(before.pity).toBeLessThan(36);
  expect(account.answerGap(gap, 'nothing')).toBe(true);
  expect(character()).toMatchObject({ pity: 41, at_least: false, incomplete: false, guaranteed: true, gaps: [{ ...gap, missing: 'nothing' }] });
  expect(account.answerGap(gap, 'something')).toBe(true);
  expect(character()).toMatchObject({ pity: before.pity, at_least: true, incomplete: true, guaranteed: null, gaps: [{ ...gap, missing: 'something' }] });
  expect(account.answerGap(gap, null)).toBe(true);
  expect(character()).toEqual(before);
});

test('an import can be undone until something else is saved', async () => {
  const summary = (await invoke('import_file', undefined))!;
  const last = await invoke('get_last_import', undefined);
  expect(last).toMatchObject({ safety_copy_id: summary.safety_copy_id, added: summary.added });
  await invoke('undo_import', { id: last!.safety_copy_id });
  expect(await invoke('get_last_import', undefined)).toBeNull();
  const again = (await invoke('import_file', undefined))!;
  await invoke('refresh_from_game', { game: 'genshin', full: false, onEvent: { onmessage: () => {} } });
  await expect(invoke('undo_import', { id: again.safety_copy_id! })).rejects.toMatchObject({ code: 'other' });
});

test('a banner opens in the hours of the server, and a version of Star Rail everywhere at once', () => {
  const w = world();
  const starts = (game: 'genshin' | 'star_rail', timezone: number) => new Map(bannersFor(w.banners, game, timezone).map((b) => [b.id, Date.parse(b.start)]));
  const later = (game: 'genshin' | 'star_rail') => {
    const asia = starts(game, 8), america = starts(game, -5);
    return new Set([...asia].map(([id, at]) => (america.get(id)! - at) / 3_600_000));
  };
  expect(later('genshin')).toEqual(new Set([13]));
  expect(later('star_rail')).toEqual(new Set([0, 13]));
  expect(bannersFor(w.banners, 'genshin', 8).every((b) => b.game === 'genshin' && /^\d{4}-\d\d-\d\dT[\d:]{8}Z$/.test(b.end ?? '') && !('atOnce' in b))).toBe(true);
});

test('a banner for which the catalog names no end has none', () => {
  const collabs = bannersFor(world().banners, 'star_rail', 8).filter((b) => b.pool === 'collab');
  expect(collabs.map((b) => b.end)).toEqual([null, null]);
});

test('Zenless rerun periods belong to their own pools', () => {
  const pools = new Set(bannersFor(world().banners, 'zenless', 8).map((b) => b.pool));
  expect(pools).toEqual(new Set(['character', 'weapon', 'rescreening', 'reverberation']));
});

test('a pool gives what the real one gives', () => {
  const kinds = (key: string) => new Set(world('?day=2026-09-01&pulls=3000').accounts.flatMap((a) => a.pulls).filter((p) => p.pool === key && p.item.rarity === 5).map((p) => p.item.kind));
  expect(kinds('bangboo')).toEqual(new Set(['bangboo']));
  expect(kinds('character')).toEqual(new Set(['character']));
  expect(kinds('weapon').has('character')).toBe(false);
});

test('two character banners run in Genshin and Star Rail and one in Zenless, whatever the day', () => {
  const w = world();
  const running = (game: 'genshin' | 'star_rail' | 'zenless') => runningAt(schedule(bannersFor(w.banners, game, 8)), w.now).filter((b) => b.pool === 'character').length;
  expect([running('genshin'), running('star_rail'), running('zenless')]).toEqual([2, 2, 1]);
});

test('the counters are the ones the approved look shows', () => {
  const pity = (game: string) => world().accounts.find((a) => a.game === game)!.analysis.pity().map((p) => p.pity);
  expect(pity('genshin').slice(0, 2)).toEqual([61, 33]);
  expect(pity('star_rail')).toEqual([78, 29, 7, 0, 0]);
  expect(pity('zenless')).toEqual([12, 51, 30, 8]);
});

test('a pool has a counter while it is open, before the first pull too, and none after it', () => {
  const shown = (search: string, game: string) => world(search).accounts.filter((a) => a.game === game).map((a) => a.analysis.pity().map((p) => p.pool));
  const usual = ['character', 'weapon', 'standard'];
  // Nobody has named an end for the collaborations of Star Rail, so they are open whatever the day.
  const warps = [...usual, 'collab', 'collab_weapon'];
  expect(shown('', 'star_rail'), 'the second one has no pulls').toEqual([warps, warps, warps]);
  expect(shown('?day=2026-09-01', 'zenless')[0]).toEqual(expect.arrayContaining(['rescreening', 'reverberation']));
  expect(shown('', 'zenless')[0]).toEqual([...usual, 'bangboo']);
  const empty = world().accounts.find((a) => a.summary.pull_count === 0)!.analysis.pity().find((p) => p.pool === 'collab')!;
  expect(empty).toMatchObject({ pity: 0, total: 0, soft_pity: 74, featured_odds: 50, guaranteed: null, avg_five_pity: null, recent_fives: [] });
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

test('a refresh takes the pulls away that a file had added twice', () => {
  const w = world('?repeats=12'), account = w.accounts[0], before = account.summary.pull_count;
  expect(account.makeTenPull()).toMatchObject({ added: 10, repeats_removed: 12 });
  expect(account.summary.pull_count).toBe(before - 2);
  expect(account.makeTenPull().repeats_removed).toBe(0);
});

test('a plan for one Epitomized weapon takes longer than one for either', () => {
  const { accounts } = world(), next = pools.genshin.find((p) => p.key === 'weapon')!.rates[33];
  const { cdf } = accounts[0].analysis.plan('weapon', 1);
  expect(cdf[1]).toBeCloseTo(next * 0.375, 9);
  expect(cdf).toHaveLength(80 - 33 + 80 + 1); // the second one is certain to be it
  const guaranteed = accounts[2].analysis.plan('weapon', 1);
  expect(guaranteed.guaranteed).toBe(true);
  expect(guaranteed.cdf).toHaveLength(80 - 29 + 1);
});
