import { flushSync } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { FetchSummary, UpgradeNotice } from '../lib/backend/types.gen';
import type { TestHooks } from '../lib/backend/mock';
import { catalog, library, refresh, session, startup, toasts } from '../lib/state';
import { messages } from './messages.svelte';

vi.mock('../lib/state/rem', () => ({ rem: { px: 16 } })); // the only store that needs a window to look at

const hooks = globalThis as TestHooks;
const ids = () => messages.list.map((s) => s.id);
const summary: FetchSummary = { game: 'genshin', uid: '812345678', fetched: 40, added: 10, repeats_removed: 0, warning: null, highlights: [], safety_copy_id: null };
const upgrade: UpgradeNotice = { pulls_saved_twice: 120, pulls_maybe_twice: 0, pulls_brought_back: 0, pulls_without_rarity: 0, safety_copy_id: 'x' };
const broken = { code: 'database', message: 'The file is damaged.' } as const;

beforeEach(async () => {
  hooks.__wishtoryMock = {};
  vi.restoreAllMocks();
  refresh.state = { phase: 'idle' };
  startup.upgrade = null;
  for (const t of toasts.list) toasts.close(t.id);
  await startup.run();
  await session.openGame('genshin');
  await session.openPage('overview');
});

describe('the strips above the page', () => {
  it('stand in the order of how much they matter now', () => {
    expect(ids()).toEqual([]);
    startup.upgrade = upgrade;
    refresh.state = { phase: 'done', game: 'genshin', summary: { ...summary, repeats_removed: 12 } };
    expect(ids()).toEqual(['refreshed', 'upgrade']);
    vi.spyOn(catalog, 'trouble', 'get').mockReturnValue({ what: 'banners', error: broken });
    refresh.state = { phase: 'running', game: 'genshin', message: 'Reading', progress: null, cancelling: false };
    expect(ids(), 'a refresh that runs says so in the place of its button').toEqual(['catalog', 'upgrade']);
    vi.spyOn(library, 'error', 'get').mockReturnValue(broken);
    refresh.state = { phase: 'failed', game: 'genshin', error: { code: 'network', message: 'No answer.' } };
    expect(ids()).toEqual(['figures', 'failed', 'catalog', 'upgrade']);
  });

  it('do not push the page with news nobody asked for: it comes with the next change of page or game', async () => {
    const stop = $effect.root(() => messages.arrive());
    const shown = () => { flushSync(); return messages.shown.map((s) => s.id); };
    const after = () => new Promise((done) => setTimeout(done, 150)); // the page that came is there
    await after();
    startup.upgrade = upgrade;
    refresh.state = { phase: 'failed', game: 'genshin', error: broken };
    expect([shown(), messages.held.map((s) => s.id)], 'what was asked for comes at once').toEqual([['failed'], ['upgrade']]);
    await session.openPage('history');
    expect([shown(), messages.held]).toEqual([['failed', 'upgrade'], []]);
    await after();
    expect(shown(), 'once it stands it stays').toEqual(['failed', 'upgrade']);
    startup.upgrade = null;
    shown();
    startup.upgrade = upgrade;
    expect(shown(), 'news that comes back is news').toEqual(['failed']);
    await session.openGame('zenless');
    expect(shown()).toEqual(['failed', 'upgrade']);
    stop();
  });

  it('speak of figures and banners only on the pages that show them', async () => {
    vi.spyOn(library, 'error', 'get').mockReturnValue(broken);
    const trouble = vi.spyOn(catalog, 'trouble', 'get').mockReturnValue({ what: 'banners', error: broken });
    for (const page of ['settings', 'about', 'transfer', 'accounts'] as const) {
      await session.openPage(page);
      expect(ids(), page).toEqual([]);
    }
    trouble.mockReturnValue({ what: 'items', error: broken });
    await session.openPage('settings');
    expect(messages.list, 'names and pictures are missing everywhere').toMatchObject([{ id: 'catalog', title: 'New names and pictures could not be loaded' }]);
    trouble.mockReturnValue({ what: 'banners', error: broken });
    await session.openPage('history');
    expect(messages.list.map((s) => s.title)).toEqual(['This account’s pulls could not be loaded', 'The banners could not be loaded']);
    await session.openPage('collection');
    expect(messages.list[0].title).toBe('The collection could not be loaded');
  });

  it('do not speak of a catalog whose state alone could not be read', async () => {
    const no = () => { throw broken; };
    const stop = $effect.root(() => { $effect(() => { void catalog.running; }); });
    await vi.waitFor(() => expect(catalog.running).not.toBeNull());
    hooks.__wishtoryMock = { get_catalog_status: no };
    await catalog.reload();
    expect([ids(), catalog.statusError?.message, catalog.running?.length]).toEqual([[], broken.message, expect.any(Number)]);
    hooks.__wishtoryMock = { get_banners: no };
    await catalog.reload();
    expect([messages.list.map((s) => s.title), catalog.statusError]).toEqual([['The banners could not be loaded'], null]);
    hooks.__wishtoryMock = {};
    await catalog.reload();
    expect(ids()).toEqual([]);
    stop();
  });

  it('name the game only when it is not the one on screen, and offer the way out for it', async () => {
    await session.openGame('star_rail');
    refresh.state = { phase: 'failed', game: 'genshin', error: { code: 'auth_expired', message: 'The sign-in has ended.' } };
    expect(messages.list[0]).toMatchObject({ kind: 'error', title: 'Genshin could not be refreshed: the sign-in has ended', text: 'In Genshin, open Wish, then History. Refresh once it loads.' });
    messages.list[0].action!.run();
    expect(refresh.linkGame).toBe('genshin');
    refresh.closeLink();
    messages.list[0].close!();
    expect(ids()).toEqual([]);
  });

  it('say only what has to be read after a refresh: the rest is a short message', async () => {
    hooks.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'finished', summary }) };
    await refresh.start();
    await vi.waitFor(() => expect(refresh.state.phase).toBe('done'));
    expect(ids()).toEqual([]);
    expect(toasts.list.map((t) => [t.kind, t.text])).toEqual([['ok', '10 new pulls saved.']]);

    hooks.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'finished', summary: { ...summary, added: 0, warning: 'One banner could not be read.' } }) };
    await refresh.start();
    await vi.waitFor(() => expect(refresh.state.phase).toBe('done'));
    expect(toasts.list.at(-1)!.text).toBe('No new pulls since the last refresh.');
    expect(messages.list[0]).toMatchObject({ id: 'refreshed', title: 'One banner could not be read', text: undefined });
  });

  it('name what has gone and what is kept, and what is missing before that', () => {
    const done = (now: Partial<FetchSummary>) => { refresh.state = { phase: 'done', game: 'genshin', summary: { ...summary, ...now } }; return messages.list[0]; };
    expect(done({ repeats_removed: 12 })).toMatchObject({ title: '12 doubled pulls from a file were removed', text: 'Totals and pity may have changed.' });
    expect(done({ repeats_removed: 1 }).title).toBe('1 doubled pull from a file was removed');
    expect(done({ repeats_removed: 12, warning: '3 pulls could not be read and were not saved.' }))
      .toMatchObject({ title: '3 pulls could not be read and were not saved', text: '12 doubled pulls from a file were removed. Totals and pity may have changed.' });
    refresh.dismiss();
    startup.upgrade = upgrade;
    expect(messages.list[0]).toMatchObject({ title: '120 doubled pulls from a Paimon.moe file were removed', text: 'Totals and pity may have changed. A safety copy is kept.' });
  });

  it('say of an upgrade only what it did', () => {
    const said = (done: Partial<UpgradeNotice>) => { startup.upgrade = { ...upgrade, pulls_saved_twice: 0, ...done }; return messages.list[0]; };
    expect(said({ pulls_maybe_twice: 4 })).toMatchObject({ title: '4 pulls may be saved twice', text: 'All were kept, and a refresh can settle it. A safety copy is kept.' });
    expect(said({ pulls_brought_back: 1 })).toMatchObject({ title: '1 pull that was missing is back', text: 'Totals and pity may have changed. A safety copy is kept.' });
    expect(said({ pulls_without_rarity: 2 })).toMatchObject({ title: 'Nobody knows yet how rare 2 pulls are', text: 'Pity is not counted across them until a refresh or a newer catalog tells. A safety copy is kept.' });
    expect(said({ pulls_saved_twice: 120, pulls_brought_back: 3, pulls_maybe_twice: 1 })).toMatchObject({
      title: '120 doubled pulls from a Paimon.moe file were removed',
      text: '3 pulls that were missing are back. 1 pull may be saved twice. All were kept, and a refresh can settle it. Totals and pity may have changed. A safety copy is kept.'
    });
  });

  it('names the game in that message when another one was opened meanwhile', async () => {
    let finish = () => {};
    hooks.__wishtoryMock = { refresh_from_game: ({ onEvent }) => { finish = () => onEvent.onmessage({ kind: 'finished', summary }); } };
    await refresh.start();
    await session.openGame('zenless');
    finish();
    await vi.waitFor(() => expect(toasts.list.map((t) => t.text)).toEqual(['Genshin: 10 new pulls saved.']));

    hooks.__wishtoryMock = { refresh_from_game: ({ onEvent }) => onEvent.onmessage({ kind: 'cancelled' }) };
    await refresh.start();
    expect(toasts.list.at(-1)!.text).toBe('Refresh stopped. Everything saved before is still there.');
    expect(ids()).toEqual([]);
  });

  it('offer the details of a problem inside Wishtory or a server, and not of one the person can put right', () => {
    const failed = (code: 'api' | 'network' | 'auth_expired') => { refresh.state = { phase: 'failed', game: 'genshin', error: { code, message: 'No.' } }; };
    failed('api');
    expect(messages.list[0].problem).toEqual({ code: 'api', message: 'No.' });
    failed('network');
    expect(messages.list[0].problem, 'the cause, which is not in our words').toEqual({ code: 'network', message: 'No.' });
    failed('auth_expired');
    expect(messages.list[0].problem).toBeUndefined();
  });

  it('show which of them are being tried again, each until its own try has ended', async () => {
    const answers: (() => void)[] = [];
    const waiting = () => new Promise<void>((done) => { answers.push(done); });
    vi.spyOn(library, 'error', 'get').mockReturnValue(broken);
    vi.spyOn(library, 'reload').mockImplementation(waiting);
    vi.spyOn(catalog, 'trouble', 'get').mockReturnValue({ what: 'banners', error: broken });
    vi.spyOn(catalog, 'reload').mockImplementation(waiting);
    const busy = () => { flushSync(); return messages.list.map((s) => s.action?.busy); };
    const tries = messages.list.map((s) => s.action!.run());
    expect(busy()).toEqual([true, true]);
    answers[0]();
    await tries[0];
    expect(busy()).toEqual([false, true]);
    answers[1]();
    await tries[1];
    expect(busy()).toEqual([false, false]);
  });
});
