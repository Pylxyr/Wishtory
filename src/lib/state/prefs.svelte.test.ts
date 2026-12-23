import { flushSync } from 'svelte';
import { describe, expect, it } from 'vitest';
import { forgetAccounts, parsePrefs, prefs } from './prefs.svelte';

describe('saved preferences', () => {
  it('start with the defaults when nothing was saved', () => {
    expect(parsePrefs(null)).toMatchObject({ mode: 'system', themeId: 'game', motion: true, historyRank: 'four', newestFirst: true, accountOf: {} });
  });

  it('keep every choice made in 0.8, whose file has the same name and shape', () => {
    const old = {
      mode: 'light', themeId: 'ocean', comfortable: true, historyRank: 'all', groupByDay: true, pullView: 'icons', newestFirst: false, motion: false,
      aliases: { 'genshin|812345678': 'Lumine' }, lastRefresh: { 'genshin|812345678': 1766000000000 }, appUpdateCheckedAt: 5, reviewNoticeFor: 6
    };
    expect(parsePrefs(JSON.stringify(old))).toMatchObject(old);
  });

  it('replace only what is damaged or unknown', () => {
    const got = parsePrefs(JSON.stringify({ mode: 'purple', themeId: 7, motion: 'yes', lastRefresh: [1], historyRank: 'five', somethingNew: 1 }));
    expect(got).toMatchObject({ mode: 'system', themeId: 'game', motion: true, lastRefresh: {}, historyRank: 'five' });
    expect(got).not.toHaveProperty('somethingNew');
  });

  it.each(['', 'not json', '[]', 'null', '3'])('survive %j in the storage', (saved) => {
    expect(parsePrefs(saved)).toEqual(parsePrefs(null));
  });

  it('are saved on every change', () => {
    prefs.mode = 'dark';
    prefs.lastRefresh['genshin|1'] = 42;
    flushSync();
    expect(JSON.parse(localStorage.getItem('wishtory.prefs.v1')!)).toMatchObject({ mode: 'dark', lastRefresh: { 'genshin|1': 42 } });
  });

  it('forget a deleted account and nobody else', () => {
    prefs.lastRefresh = { 'genshin|1': 1, 'genshin|2': 2 };
    prefs.aliases = { 'genshin|1': 'One' };
    forgetAccounts(['genshin|1']);
    expect(prefs.lastRefresh).toEqual({ 'genshin|2': 2 });
    expect(prefs.aliases).toEqual({});
    forgetAccounts('all');
    expect(prefs.lastRefresh).toEqual({});
  });
});
