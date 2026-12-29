import { flushSync } from 'svelte';
import { describe, expect, it } from 'vitest';
import { forgetAccounts, parsePrefs, prefs } from './prefs.svelte';

describe('saved preferences', () => {
  it('start with the defaults when nothing was saved', () => {
    expect(parsePrefs(null)).toMatchObject({ mode: 'system', themeId: 'game', motion: true, historyRank: 'four', accountOf: {} });
  });

  it('keep every choice made in 0.8 that still means something, whose file has the same name and shape', () => {
    const old = {
      mode: 'light', themeId: 'ocean', historyRank: 'all', motion: false,
      aliases: { 'genshin|812345678': 'Lumine' }, lastRefresh: { 'genshin|812345678': 1766000000000 }, appUpdateCheckedAt: 5, reviewNoticeFor: 6
    };
    const got = parsePrefs(JSON.stringify({ ...old, comfortable: true, groupByDay: true, pullView: 'icons', newestFirst: false }));
    expect(got).toMatchObject(old);
    for (const gone of ['comfortable', 'groupByDay', 'pullView', 'newestFirst']) expect(got).not.toHaveProperty(gone);
  });

  it('replace only what is damaged or unknown', () => {
    const got = parsePrefs(JSON.stringify({ mode: 'purple', themeId: 7, motion: 'yes', lastRefresh: [1], historyRank: 'five', collectionSort: 'rank', somethingNew: 1 }));
    expect(got).toMatchObject({ mode: 'system', themeId: 'game', motion: true, lastRefresh: {}, historyRank: 'five', collectionSort: 'newest' });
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

  it('drop one damaged entry and keep the others', () => {
    const got = parsePrefs(JSON.stringify({ pullsToSpend: { 'genshin|1': 62, 'genshin|2': null, 'genshin|3': '9' }, poolOf: { genshin: 'weapon', zenless: 4 } }));
    expect(got).toMatchObject({ pullsToSpend: { 'genshin|1': 62 }, poolOf: { genshin: 'weapon' } });
    expect(Object.keys(got.pullsToSpend)).toHaveLength(1);
  });

  it('take a number of pulls only if it can be one', () => {
    const got = parsePrefs(JSON.stringify({ pullsToSpend: { a: 0, b: 62, c: -5.5, d: -1, e: 7.5, f: 1e12, g: 9999 }, lastRefresh: { a: 5, b: -1 } }));
    expect(got.pullsToSpend).toEqual({ a: 0, b: 62, g: 9999 });
    expect(got.lastRefresh).toEqual({ a: 5 });
  });

  it('take what is known about a newer version only if all of it is there', () => {
    const whole = { current: '0.8.1', latest: '0.9.0', available: true, url: 'https://example.com', prerelease: false, published_at: '2026-12-01T00:00:00Z' };
    const read = (appUpdate: unknown) => parsePrefs(JSON.stringify({ appUpdate })).appUpdate;
    expect(read(whole)).toEqual(whole);
    for (const damaged of [{ available: true }, { ...whole, latest: 9 }, { ...whole, available: 'yes' }, [], 'x', null]) expect(read(damaged)).toBeNull();
  });

  it('forget a deleted account and nobody else', () => {
    prefs.lastRefresh = { 'genshin|1': 1, 'genshin|2': 2 };
    prefs.pullsToSpend = { 'genshin|1': 62, 'genshin|2': 24 };
    prefs.aliases = { 'genshin|1': 'One' };
    forgetAccounts(['genshin|1']);
    expect(prefs.lastRefresh).toEqual({ 'genshin|2': 2 });
    expect(prefs.pullsToSpend).toEqual({ 'genshin|2': 24 });
    expect(prefs.aliases).toEqual({});
    forgetAccounts('all');
    expect(prefs.lastRefresh).toEqual({});
  });
});
