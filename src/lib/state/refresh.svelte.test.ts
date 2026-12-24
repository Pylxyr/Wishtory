import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { TestHooks } from '../backend/mock';
import type { RefreshEvent } from '../backend/types.gen';
import { refreshHelp } from '../domain/refresh-help';
import { accounts } from './accounts.svelte';
import { library } from './library.svelte';
import { accountKey, prefs } from './prefs.svelte';
import { refresh } from './refresh.svelte';
import { session } from './session.svelte';
import { toasts } from './toasts.svelte';

const hooks = globalThis as TestHooks;
const ended = () => vi.waitFor(() => expect(refresh.running).toBe(false), { timeout: 3000 });

beforeEach(async () => {
  hooks.__wishtoryMock = {};
  hooks.__wishtoryCalls = [];
  prefs.accountOf = {};
  await accounts.load();
  await session.openGame('genshin');
  refresh.dismiss();
});

describe('refresh', () => {
  it('ends with the new 5★ and remembers when it was', async () => {
    const before = session.account!.pull_count;
    void refresh.start();
    expect(refresh.state).toMatchObject({ phase: 'running', game: 'genshin' });
    await ended();
    expect(refresh.state).toMatchObject({ phase: 'done', game: 'genshin', summary: { added: 10 } });
    expect(refresh.highlights.length).toBeGreaterThan(0);
    expect(session.account!.pull_count).toBe(before + 10);
    expect(Date.now() - prefs.lastRefresh[accountKey(session.account!)]).toBeLessThan(5000);
  });

  it('starts once, however often it is asked', async () => {
    void refresh.start();
    void refresh.start();
    void refresh.start({ full: true });
    await ended();
    expect(hooks.__wishtoryCalls!.filter((c) => c.cmd === 'refresh_from_game')).toHaveLength(1);
  });

  it('can be stopped', async () => {
    void refresh.start();
    await vi.waitFor(() => expect(refresh.state).toMatchObject({ progress: { pool_index: 0 } }), { interval: 5 });
    await refresh.cancel();
    await ended();
    expect(refresh.state).toEqual({ phase: 'idle' });
    expect(toasts.list.at(-1)?.text).toBe('Refresh stopped. Everything saved before is still there.');
  });

  it('names the game that was refreshed, also after another one was opened', async () => {
    let send!: (event: RefreshEvent) => void;
    hooks.__wishtoryMock = { refresh_from_game: ({ onEvent }) => { send = (e) => onEvent.onmessage(e); } };
    void refresh.start();
    await vi.waitFor(() => expect(send).toBeDefined());
    await session.openGame('star_rail');
    send({ kind: 'failed', error: { code: 'auth_expired', message: 'The sign-in ended.' } });
    expect(refresh.state).toMatchObject({ phase: 'failed', game: 'genshin' });
    expect(refreshHelp('auth_expired', 'genshin')).toContain('Genshin');
  });

  it('opens the account that was refreshed, also a new one', async () => {
    await session.pickAccount(session.gameAccounts[1].uid);
    void refresh.start();
    await ended();
    expect(session.account!.uid).toBe(session.gameAccounts[0].uid);
  });

  it('ends as failed when the command itself refuses', async () => {
    hooks.__wishtoryMock = { refresh_from_game: () => { throw { code: 'other', message: 'Another refresh is still running.' }; } };
    await refresh.start();
    expect(refresh.state).toMatchObject({ phase: 'failed', error: { code: 'other' } });
  });

  it('reads a link for the game it was asked for, whichever is open', async () => {
    refresh.openLink('genshin');
    await session.openGame('star_rail');
    expect(refresh.linkGame).toBe('genshin');
    void refresh.start({ game: refresh.linkGame!, link: 'https://example.com/log?authkey=1' });
    await vi.waitFor(() => expect(hooks.__wishtoryCalls!.find((c) => c.cmd === 'fetch_history')).toMatchObject({ args: { game: 'genshin' } }));
    await ended();
    refresh.closeLink();
    refresh.openLink();
    expect(refresh.linkGame).toBe('star_rail');
    refresh.closeLink();
    expect(refresh.linkGame).toBeNull();
  });

  it('does not hide that the figures are old when the accounts cannot be read after it', async () => {
    let broken = false;
    hooks.__wishtoryMock = { list_accounts: async (_, real) => { if (broken) throw { code: 'database', message: 'No list.' }; return real(); } };
    void refresh.start();
    await vi.waitFor(() => expect(refresh.state).toMatchObject({ progress: { pool_index: 0 } }), { interval: 5 });
    broken = true;
    await ended();
    expect([refresh.state.phase, library.outdated, library.error?.message]).toEqual(['done', true, 'No list.']);
    broken = false;
    await library.reload();
    expect(library.outdated).toBe(false);
  });

  it('keeps a pasted link out of its state', async () => {
    void refresh.start({ link: 'https://example.com/log?authkey=SECRET' });
    await vi.waitFor(() => expect(hooks.__wishtoryCalls!.some((c) => c.cmd === 'fetch_history')).toBe(true));
    expect(JSON.stringify(refresh.state)).not.toContain('SECRET');
    await ended();
    expect(JSON.stringify(refresh.state)).not.toContain('SECRET');
  });
});
