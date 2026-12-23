import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { TestHooks } from '../backend/mock';
import type { Account, GameId } from '../backend/types.gen';
import { accounts } from './accounts.svelte';
import { library } from './library.svelte';
import { prefs } from './prefs.svelte';
import { session } from './session.svelte';

const hooks = globalThis as TestHooks;
const settled = () => vi.waitFor(() => { if (library.pity === null) throw new Error('still loading'); });

/** Follows what a page would show, the way a page follows it. */
function watch<T>(read: () => T): { seen: T[]; stop: () => void } {
  const seen: T[] = [];
  const stop = $effect.root(() => { $effect(() => { seen.push(read()); }); });
  flushSync();
  return { seen, stop };
}

/** Opens an account nothing has been asked about yet, whatever ran before. */
let unseen = 0;
async function openUnseen(): Promise<void> {
  const account = { ...accounts.list[0], uid: `unseen-${++unseen}` };
  hooks.__wishtoryMock = { ...hooks.__wishtoryMock, list_accounts: () => [account] };
  await library.reload();
}

beforeEach(async () => {
  hooks.__wishtoryMock = {};
  hooks.__wishtoryCalls = [];
  prefs.accountOf = {};
  await accounts.load();
  await session.openPage('overview');
  await session.openGame('genshin');
  await library.reload();
});
afterEach(() => { hooks.__wishtoryMock = {}; });

describe('library', () => {
  it('answers null until the first answer is there, and asks once for two readers', async () => {
    hooks.__wishtoryMock = { get_pity: () => [{ pool: 'character' }] as never };
    await openUnseen();
    const one = watch(() => library.pity), two = watch(() => library.pity);
    expect(one.seen).toEqual([null]);
    await settled();
    flushSync();
    expect(one.seen.at(-1)?.[0].pool).toBe('character');
    expect(hooks.__wishtoryCalls!.filter((c) => c.cmd === 'get_pity')).toHaveLength(1);
    one.stop(); two.stop();
  });

  it('never shows another account, however late the answers come', async () => {
    // Every answer says whose it is and arrives after a random wait, so they overtake each other.
    let wait = 0;
    hooks.__wishtoryMock = {
      get_pity: async (args) => {
        await new Promise((done) => setTimeout(done, [40, 5, 25, 1, 60][wait++ % 5]));
        return [{ pool: 'character', label: `${args.game}|${args.uid}` }] as never;
      }
    };
    await library.reload();
    const { seen, stop } = watch(() => ({ open: session.account, label: library.pity?.[0].label }));
    const games: GameId[] = ['star_rail', 'zenless', 'genshin', 'zenless', 'star_rail', 'genshin', 'star_rail', 'zenless', 'star_rail', 'genshin'];
    const visits = { genshin: 0, star_rail: 0, zenless: 0 };
    for (const [i, game] of games.entries()) {
      await session.openGame(game);
      flushSync();
      if (game !== 'zenless') await session.pickAccount(session.gameAccounts[visits[game]++ % 2].uid);
      if (i === 3 || i === 8) void library.reload();
      await new Promise((done) => setTimeout(done, 8));
      flushSync();
    }
    await settled();
    flushSync();
    expect(seen.length).toBeGreaterThan(10);
    for (const { open, label } of seen) if (label) expect(label).toBe(`${open!.game}|${open!.uid}`);
    expect(seen.at(-1)!.label).toBe('genshin|812345678');
    stop();
  });

  it('keeps the old figures on screen while new ones load, then shows the new ones', async () => {
    let pity = 1;
    hooks.__wishtoryMock = { get_pity: () => [{ pity }] as never };
    await openUnseen();
    const { seen, stop } = watch(() => library.pity?.[0].pity ?? null);
    await vi.waitFor(() => { flushSync(); expect(seen.at(-1)).toBe(1); });
    pity = 2;
    await library.reload();
    flushSync();
    expect(seen).toEqual([null, 1, 2]);
    stop();
  });

  it('drops an answer that was asked for before the history changed', async () => {
    const answers: ((pity: number) => void)[] = [];
    hooks.__wishtoryMock = { get_pity: () => new Promise((done) => answers.push((pity) => done([{ pity }] as never))) };
    await openUnseen();
    const { seen, stop } = watch(() => library.pity?.[0].pity ?? null);
    await vi.waitFor(() => expect(answers).toHaveLength(1));
    const reload = library.reload();
    await vi.waitFor(() => { flushSync(); expect(answers).toHaveLength(2); });
    answers[1](2);
    await reload;
    answers[0](1); // the old question is answered last
    await new Promise((done) => setTimeout(done, 5));
    flushSync();
    expect(seen).toEqual([null, 2]);
    stop();
  });

  it('says what went wrong and gets over it', async () => {
    hooks.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history could not be read.' }; } };
    await library.reload();
    const { stop } = watch(() => library.pity);
    await vi.waitFor(() => expect(library.error?.message).toBe('The history could not be read.'));
    expect(hooks.__wishtoryCalls!.filter((c) => c.cmd === 'get_pity').length).toBeLessThan(3); // a failure is not asked for again and again
    hooks.__wishtoryMock = {};
    await library.reload();
    expect(library.error).toBeNull();
    expect(library.pity).not.toBeNull();
    stop();
  });

  it('tells about a failed answer only where it was wanted, and asks again when somebody comes back', async () => {
    const failing = { get_insights: () => { throw { code: 'database', message: 'Insights failed.' }; } };
    hooks.__wishtoryMock = failing;
    await openUnseen();
    hooks.__wishtoryMock = { ...hooks.__wishtoryMock, ...failing };
    await session.openPage('insights');
    const page = watch(() => library.insights);
    await vi.waitFor(() => expect(library.error?.message).toBe('Insights failed.'));
    page.stop();
    await session.openPage('overview');
    expect(library.error, 'another page does not read insights').toBeNull();
    hooks.__wishtoryMock = { ...hooks.__wishtoryMock, get_insights: () => ({ total: 5 }) as never };
    await session.openPage('insights');
    const again = watch(() => library.insights);
    await vi.waitFor(() => { flushSync(); expect(again.seen.at(-1)?.total).toBe(5); });
    expect(library.error).toBeNull();
    again.stop();
  });

  it('forgets a failure of something that is not on screen any more when it is tried again', async () => {
    hooks.__wishtoryMock = { get_pool_stars: () => { throw { code: 'database', message: 'Stars failed.' }; } };
    await openUnseen();
    const stars = watch(() => library.poolStars('weapon', 5));
    await vi.waitFor(() => expect(library.error?.message).toBe('Stars failed.'));
    stars.stop();
    await library.reload();
    expect(library.error).toBeNull();
  });

  it('says that the old figures are old when the new ones cannot be read', async () => {
    let broken = false;
    hooks.__wishtoryMock = { get_pity: () => { if (broken) throw { code: 'database', message: 'No.' }; return [{ pity: 1 }] as never; } };
    await openUnseen();
    const { stop } = watch(() => library.pity);
    await settled();
    expect(library.outdated).toBe(false);
    broken = true;
    await library.reload();
    expect([library.pity?.[0].pity, library.error?.message, library.outdated]).toEqual([1, 'No.', true]);
    broken = false;
    await library.reload();
    expect([library.error, library.outdated]).toEqual([null, false]);
    stop();
  });

  it('is out of date when the list of accounts cannot be read', async () => {
    const { stop } = watch(() => library.pity);
    await settled();
    hooks.__wishtoryMock = { list_accounts: () => { throw { code: 'database', message: 'No list.' }; } };
    await library.reload();
    expect([library.error?.message, library.outdated, session.account?.uid]).toEqual(['No list.', true, '812345678']);
    hooks.__wishtoryMock = {};
    await library.reload();
    expect(library.outdated).toBe(false);
    stop();
  });

  it('has nothing for a game without an account, and asks nothing', async () => {
    hooks.__wishtoryMock = { list_accounts: () => [] as Account[] };
    await library.reload();
    hooks.__wishtoryCalls = [];
    expect([session.account, library.pity, library.history, library.insights, library.error]).toEqual([null, null, null, null, null]);
    expect(hooks.__wishtoryCalls).toEqual([]);
  });

  it('keeps stars and plans per question', async () => {
    const { seen, stop } = watch(() => [library.poolStars('character', 5)?.fives.length, library.plan('character', 2)?.copies]);
    await vi.waitFor(() => { flushSync(); expect(seen.at(-1)![0]).toBeGreaterThan(5); expect(seen.at(-1)![1]).toBe(2); });
    stop();
  });
});
