import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { TestHooks } from '../backend/mock';
import { accounts } from './accounts.svelte';
import { catalog } from './catalog.svelte';
import { clock } from './clock.svelte';
import { pictures } from './pictures.svelte';
import { prefs } from './prefs.svelte';
import { session } from './session.svelte';
import { startup } from './startup.svelte';
import { toasts } from './toasts.svelte';

const hooks = globalThis as TestHooks;
beforeEach(() => { hooks.__wishtoryMock = {}; hooks.__wishtoryCalls = []; });
afterEach(() => { vi.useRealTimers(); for (const t of toasts.list) toasts.close(t.id); });

describe('clock', () => {
  it('moves on the minute, at a banner’s edge, and stops when told', () => {
    vi.useFakeTimers({ now: new Date('2026-12-23T10:00:30Z') });
    const start = Date.now(), edge = start + 95_000; // 10:02:05
    const stop = clock.run([start - 1000, edge]);
    expect(clock.now).toBe(start);
    vi.advanceTimersByTime(29_000);
    expect(clock.now).toBe(start);
    vi.advanceTimersByTime(1_100); // 10:01
    expect(clock.now - start).toBeCloseTo(30_000, -2);
    vi.advanceTimersByTime(65_000); // 10:02:05
    expect(clock.now).toBeGreaterThanOrEqual(edge);
    expect(clock.now).toBeLessThan(edge + 100);
    stop();
    const last = clock.now;
    vi.advanceTimersByTime(300_000);
    expect(clock.now).toBe(last);
  });
});

describe('toasts', () => {
  it('lets a success go and keeps an error', () => {
    vi.useFakeTimers();
    toasts.ok('Nickname saved.');
    toasts.error({ code: 'file', message: 'The file could not be read.' });
    expect(toasts.list.map((t) => t.kind)).toEqual(['ok', 'error']);
    vi.advanceTimersByTime(60_000);
    expect(toasts.list.map((t) => t.text)).toEqual(['The file could not be read.']);
  });

  it('stays while it is being read', () => {
    vi.useFakeTimers();
    toasts.info('One');
    toasts.hold();
    vi.advanceTimersByTime(60_000);
    expect(toasts.list).toHaveLength(1);
    toasts.release();
    vi.advanceTimersByTime(9_000);
    expect(toasts.list).toHaveLength(1);
    vi.advanceTimersByTime(1_000);
    expect(toasts.list).toHaveLength(0);
  });

  it('does not repeat itself and never piles up', () => {
    toasts.error('Same');
    toasts.error('Same');
    expect(toasts.list).toHaveLength(1);
    for (let i = 0; i < 9; i++) toasts.error(`Number ${i}`);
    expect(toasts.list.map((t) => t.text)).toEqual(['Number 5', 'Number 6', 'Number 7', 'Number 8']);
  });
});

describe('answers that overtake each other', () => {
  /** Answers when it is told to, in any order. */
  function held<T>() {
    const waiting: ((answer: T | Error) => void)[] = [];
    return { waiting, ask: () => new Promise<T>((done, fail) => waiting.push((a) => (a instanceof Error ? fail(a) : done(a)))) };
  }
  const account = (nickname: string) => [{ game: 'genshin', uid: '1', nickname, timezone: 8, pull_count: 1 }] as never;

  it('keeps the newest list of accounts, whichever arrives last', async () => {
    const { waiting, ask } = held<never>();
    hooks.__wishtoryMock = { list_accounts: ask };
    const loads = [accounts.load(), accounts.load()];
    await vi.waitFor(() => expect(waiting).toHaveLength(2));
    waiting[1](account('New'));
    await loads[1];
    waiting[0](account('Old'));
    await loads[0];
    expect(accounts.list[0].nickname).toBe('New');
  });

  it('lets an overtaken question end with the newest answer, not with its own failure', async () => {
    const { waiting, ask } = held<never>();
    hooks.__wishtoryMock = { list_accounts: ask };
    const older = accounts.load(), newer = accounts.load();
    await vi.waitFor(() => expect(waiting).toHaveLength(2));
    waiting[0](new Error('too late'));
    waiting[1](account('New'));
    await Promise.all([older, newer]);
    expect(accounts.list[0].nickname).toBe('New');
  });

  it('keeps the newest state of the catalog', async () => {
    await catalog.load();
    const { waiting, ask } = held<never>();
    hooks.__wishtoryMock = { get_catalog_status: ask };
    const status = (version: number) => ({ ...catalog.status!, version }) as never;
    const load = catalog.load(), check = catalog.reloadStatus();
    await vi.waitFor(() => expect(waiting).toHaveLength(2));
    waiting[1](status(9));
    waiting[0](status(8));
    await Promise.all([load, check]);
    expect(catalog.status!.version).toBe(9);
  });
});

describe('catalog', () => {
  beforeEach(async () => { prefs.accountOf = {}; await accounts.load(); await catalog.load(); await session.openGame('genshin'); });

  it('finds an item by id, name and older name, in the right game', async () => {
    hooks.__wishtoryMock = {
      get_catalog: async (_, real) => {
        const all = await real();
        return { ...all, items: all.items.map((i) => (i.game === 'hk4e' && i.name === "Amos' Bow" ? { ...i, aliases: ['Bow of Amos'] } : i)) };
      }
    };
    await catalog.load();
    const item = catalog.items.find((i) => i.aliases.length)!;
    expect(catalog.itemById(item.id)).toBe(item);
    expect(catalog.itemById(item.id, 'zenless')).not.toBe(item);
    expect(catalog.itemByName(` ${item.name.toUpperCase()} `)).toBe(item);
    expect(catalog.itemByName('Amos’ Bow')).toBe(item);
    expect(catalog.itemByName('bow of amos')).toBe(item);
    expect(catalog.itemByName('Nobody')).toBeUndefined();
  });

  it('shows the banners of the open game that run now, and closes one by the clock', async () => {
    await session.openGame('star_rail');
    expect(catalog.running, 'not known yet, which is not the same as none').toBeNull();
    await vi.waitFor(() => expect(catalog.running).not.toBeNull());
    const running = catalog.running!.filter((b) => b.pool === 'character');
    expect(running).toHaveLength(2);
    vi.useFakeTimers({ now: Math.max(...running.map((b) => b.end)) + 1 });
    clock.run([])();
    expect(catalog.running!.filter((b) => running.includes(b))).toHaveLength(0);
  });

  it('asks about the banners once for each game and server, and says when it cannot have them', async () => {
    hooks.__wishtoryMock = { get_banners: () => { throw { code: 'other', message: 'No banners.' }; } };
    await session.openGame('zenless');
    await session.pickAccount(session.gameAccounts[1].uid);
    hooks.__wishtoryCalls = [];
    const asked = () => hooks.__wishtoryCalls!.filter((c) => c.cmd === 'get_banners').map((c) => c.args);
    expect([catalog.running, catalog.upcoming, catalog.edges]).toEqual([null, null, []]);
    await vi.waitFor(() => expect(catalog.error?.message).toBe('No banners.'));
    expect([catalog.running, asked()]).toEqual([null, [{ game: 'zenless', timezone: 1 }]]);
    hooks.__wishtoryMock = {};
    const stop = $effect.root(() => { $effect(() => { void catalog.running; }); });
    await catalog.reload();
    expect([catalog.error, catalog.running?.length]).toEqual([null, expect.any(Number)]);
    stop();
  });

  it('opens without the state of the catalog, but not without its items', async () => {
    const broken = () => { throw { code: 'other', message: 'Not there.' }; };
    hooks.__wishtoryMock = { get_catalog_status: broken };
    await catalog.load();
    expect(catalog.error?.message).toBe('Not there.');
    hooks.__wishtoryMock = { get_catalog: broken };
    await expect(catalog.load()).rejects.toMatchObject({ message: 'Not there.' });
    hooks.__wishtoryMock = {};
    await catalog.reload();
    expect(catalog.error).toBeNull();
  });
});

describe('pictures', () => {
  it('goes on to the next address and tries a failed one again later', () => {
    vi.useFakeTimers();
    expect(pictures.best(['a', 'b'])).toBe('a');
    pictures.failed('a');
    expect(pictures.best(['a', 'b'])).toBe('b');
    pictures.failed('b');
    expect(pictures.best(['a', 'b'])).toBeNull();
    vi.advanceTimersByTime(11 * 60_000);
    expect(pictures.best(['a', 'b'])).toBe('a');
  });
});

describe('startup', () => {
  it('says why nothing can be shown', async () => {
    hooks.__wishtoryMock = { startup_error: () => ({ code: 'database', message: 'The data folder cannot be opened.' }) };
    await startup.run();
    expect([startup.phase, startup.error?.message]).toEqual(['failed', 'The data folder cannot be opened.']);
  });

  it('moves old nicknames once, before the backup, and never over a newer one', async () => {
    await accounts.load();
    const [taken, free] = [accounts.list.find((a) => a.nickname)!, accounts.list.find((a) => !a.nickname)!];
    prefs.aliases = { [`${taken.game}|${taken.uid}`]: 'Older', [`${free.game}|${free.uid}`]: '  Stelle two ', 'genshin|555': 'Not here yet' };
    await startup.run();
    expect(startup.phase).toBe('ready');
    expect(accounts.list.find((a) => a.uid === taken.uid)!.nickname).toBe(taken.nickname);
    expect(accounts.list.find((a) => a.uid === free.uid)!.nickname).toBe('Stelle two');
    expect(prefs.aliases).toEqual({ 'genshin|555': 'Not here yet' });
    const order = hooks.__wishtoryCalls!.map((c) => c.cmd);
    expect(order.indexOf('set_account_nickname')).toBeLessThan(order.indexOf('cloud_backup_if_due'));
  });

  it('asks for a newer Wishtory once a day, or at once after an update', async () => {
    const asked = () => hooks.__wishtoryCalls!.filter((c) => c.cmd === 'check_app_update').length;
    prefs.appUpdateCheckedAt = 0;
    await startup.run();
    expect(asked()).toBe(1);
    await startup.run();
    expect(asked()).toBe(1);
    prefs.appUpdate = { ...prefs.appUpdate!, current: '0.8.0' };
    await startup.run();
    expect(asked()).toBe(2);
  });

  it('tells about a waiting catalog update once', async () => {
    hooks.__wishtoryMock = { check_catalog: () => ({ status: 'needs_review', message: null }) };
    prefs.reviewNoticeFor = 0;
    await startup.run();
    flushSync();
    expect(toasts.list.map((t) => t.kind)).toEqual(['info']);
    toasts.close(toasts.list[0].id);
    await startup.run();
    expect(toasts.list).toHaveLength(0);
  });
});
