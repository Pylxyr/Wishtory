import { beforeEach, describe, expect, it, vi } from 'vitest';
import { accounts } from './accounts.svelte';
import { prefs } from './prefs.svelte';
import { session } from './session.svelte';

beforeEach(async () => {
  prefs.accountOf = {};
  await accounts.load();
  await session.openGame('genshin');
  await session.openPage('overview');
});

describe('session', () => {
  it('comes back to the page a game was left on', async () => {
    await session.openPage('history');
    await session.openApp();
    expect(session.page).toBe('settings');
    await session.openPage('accounts');
    await session.openGame('genshin');
    expect(session.page).toBe('history');
    await session.openApp();
    expect(session.page).toBe('accounts');
  });

  it('keeps the page when the game changes', async () => {
    await session.openPage('insights');
    await session.openGame('zenless');
    expect([session.game, session.page, session.info.name]).toEqual(['zenless', 'insights', 'Zenless Zone Zero']);
  });

  it('remembers the picked account of each game', async () => {
    const second = session.gameAccounts[1].uid;
    await session.pickAccount(second);
    await session.openGame('star_rail');
    expect(session.account?.game).toBe('star_rail');
    await session.openGame('genshin');
    expect(session.account?.uid).toBe(second);
  });

  it('falls back to the first account when the picked one is gone', () => {
    prefs.accountOf.genshin = '999';
    expect(session.account?.uid).toBe(session.gameAccounts[0].uid);
  });

  it('counts banners in the hours of the account that is open', async () => {
    expect(session.timezone).toBe(session.gameAccounts[0].timezone);
    await session.pickAccount(session.gameAccounts[1].uid);
    expect(session.timezone).toBe(1);
  });

  it('keeps History filters per game', async () => {
    session.historyFilter.query = 'furina';
    await session.openGame('star_rail');
    expect(session.historyFilter.query).toBe('');
    await session.openGame('genshin');
    expect(session.historyFilter.query).toBe('furina');
  });

  it('opens where it was left, also under the names used in 0.8', async () => {
    localStorage.setItem('wishtory.game', 'hkrpg');
    localStorage.setItem('wishtory.page', 'import');
    vi.resetModules();
    const again = (await import('./session.svelte')).session;
    expect([again.game, again.page]).toEqual(['star_rail', 'transfer']);
  });
});
