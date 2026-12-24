import { flushSync } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { FetchSummary } from '../lib/backend/types.gen';
import type { TestHooks } from '../lib/backend/mock';
import { catalog, library, refresh, session, startup, toasts } from '../lib/state';
import { messages } from './messages.svelte';

vi.mock('../lib/state/rem', () => ({ rem: { px: 16 } })); // the only store that needs a window to look at

const hooks = globalThis as TestHooks;
const ids = () => messages.list.map((s) => s.id);
const summary: FetchSummary = { game: 'genshin', uid: '812345678', fetched: 40, added: 10, repeats_removed: 0, warning: null, highlights: [] };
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
    startup.upgrade = { pulls_saved_twice: 120, safety_copy_id: 'x' };
    refresh.state = { phase: 'done', game: 'genshin', summary: { ...summary, repeats_removed: 12 } };
    expect(ids()).toEqual(['refreshed', 'upgrade']);
    vi.spyOn(catalog, 'error', 'get').mockReturnValue(broken);
    refresh.state = { phase: 'running', game: 'genshin', message: 'Reading', progress: null, cancelling: false };
    expect(ids()).toEqual(['running', 'catalog', 'upgrade']);
    vi.spyOn(library, 'error', 'get').mockReturnValue(broken);
    refresh.state = { ...refresh.state };
    expect(ids(), 'wrong figures on the page come before everything else').toEqual(['figures', 'running', 'catalog', 'upgrade']);
    refresh.state = { phase: 'failed', game: 'genshin', error: { code: 'network', message: 'No answer.' } };
    expect(ids()).toEqual(['figures', 'failed', 'catalog', 'upgrade']);
  });

  it('name the game only when it is not the one on screen, and offer the way out for it', async () => {
    refresh.state = { phase: 'running', game: 'genshin', message: 'Reading Weapon wish…', progress: { pool_label: 'Weapon wish', pool_index: 1, pool_count: 4, pulls: 60 }, cancelling: false };
    expect(messages.list[0]).toMatchObject({ text: 'Reading Weapon wish…', count: 'Pool 2 of 4, 60 pulls read' });
    await session.openGame('star_rail');
    expect(messages.list[0].text).toBe('Genshin: Reading Weapon wish…');
    refresh.state = { phase: 'failed', game: 'genshin', error: { code: 'auth_expired', message: 'The sign-in has ended.' } };
    expect(messages.list[0]).toMatchObject({ kind: 'error', title: 'Genshin could not be refreshed' });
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
    expect(messages.list[0]).toMatchObject({ id: 'refreshed', text: 'One banner could not be read.' });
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
    const failed = (code: 'api' | 'auth_expired') => { refresh.state = { phase: 'failed', game: 'genshin', error: { code, message: 'No.' } }; };
    failed('api');
    expect(messages.list[0].problem).toEqual({ code: 'api', message: 'No.' });
    failed('auth_expired');
    expect(messages.list[0].problem).toBeUndefined();
  });

  it('show which of them are being tried again, each until its own try has ended', async () => {
    const answers: (() => void)[] = [];
    const waiting = () => new Promise<void>((done) => { answers.push(done); });
    vi.spyOn(library, 'error', 'get').mockReturnValue(broken);
    vi.spyOn(library, 'reload').mockImplementation(waiting);
    vi.spyOn(catalog, 'error', 'get').mockReturnValue(broken);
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
