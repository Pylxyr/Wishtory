import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { TestHooks } from '../backend/mock';
import { artUrls } from '../domain/art';
import { closeness } from '../domain/pity';
import { accounts } from './accounts.svelte';
import { catalog } from './catalog.svelte';
import { library } from './library.svelte';
import { prefs } from './prefs.svelte';
import { scenery } from './scenery.svelte';
import { session } from './session.svelte';

const art = vi.hoisted(() => ({ answer: new Map<string, (found: unknown) => void>(), asked: [] as string[] }));
vi.mock('../scene/measure', () => ({
  measureArt: (url: string) => { art.asked.push(url); return new Promise((done) => art.answer.set(url, done)); }
}));

const hooks = globalThis as TestHooks;
const hue = (r: number) => [r, 0, 0] as [number, number, number];
let stop: () => void;
/** What a page with a stage does. */
const page = (ids: () => readonly string[]) => { stop = $effect.root(() => { $effect(() => scenery.stage(ids())); }); flushSync(); };

beforeEach(async () => {
  hooks.__wishtoryMock = {}; art.asked = []; art.answer.clear();
  prefs.accountOf = {}; prefs.poolOf = {};
  await accounts.load(); await catalog.load(); await session.openGame('star_rail');
});
afterEach(() => stop?.());

describe('the light of the scene', () => {
  const people = () => catalog.items.filter((i) => i.game === 'hkrpg' && i.kind === 'character' && i.rarity === 5);
  const answer = async (id: string, ...hues: [number, number, number][]) => {
    art.answer.get(artUrls(catalog.itemById(id))[0])!({ hues });
    await new Promise((done) => setTimeout(done));
  };

  it('has both colours of the one who is on stage, or the first of two', async () => {
    const [a, b] = people();
    let ids = $state([a.id]);
    page(() => ids);
    await answer(a.id, hue(0.1), hue(0.2));
    expect(scenery.hues).toEqual([hue(0.1), hue(0.2)]);
    ids = [a.id, b.id, people()[2].id];
    flushSync();
    expect(art.asked, 'nobody asks about a third').toHaveLength(3);
    await answer(a.id, hue(0.1), hue(0.2));
    await answer(b.id, hue(0.3), hue(0.4));
    expect(scenery.hues).toEqual([hue(0.1), hue(0.3)]);
    ids = [];
    flushSync();
    await new Promise((done) => setTimeout(done));
    expect(scenery.hues, 'the game’s own light').toBeNull();
  });

  it('takes no colour from somebody who has left the stage, or from another game', async () => {
    const [a, b] = people();
    let ids = $state([a.id]);
    page(() => ids);
    ids = [b.id];
    flushSync();
    await answer(b.id, hue(0.3), hue(0.4));
    await answer(a.id, hue(0.1), hue(0.2));
    expect(scenery.hues).toEqual([hue(0.3), hue(0.4)]);
    stop();
    await session.openGame('zenless');
    expect(scenery.hues).toBeNull();
  });

  it('is lent to a page for as long as it is open, and then has the colours again that it had before', async () => {
    const [a, b] = people();
    page(() => [a.id]);
    await answer(a.id, hue(0.1), hue(0.2));
    let ids = $state([b.id]);
    const close = $effect.root(() => { const lent = scenery.lend(); $effect(() => lent(ids)); });
    flushSync();
    expect(scenery.hues, 'until the new ones are known').toEqual([hue(0.1), hue(0.2)]);
    await answer(b.id, hue(0.3), hue(0.4));
    expect(scenery.hues).toEqual([hue(0.3), hue(0.4)]);
    ids = [people()[2].id];
    flushSync();
    expect(scenery.hues, 'the last ones stay until then').toEqual([hue(0.3), hue(0.4)]);
    close();
    expect(scenery.hues).toEqual([hue(0.1), hue(0.2)]);
    await answer(people()[2].id, hue(0.5), hue(0.6));
    expect(scenery.hues, 'a late answer changes nothing').toEqual([hue(0.1), hue(0.2)]);
  });

  it('is as warm as the pool that is looked at, not always the characters’', async () => {
    void library.pity;
    await vi.waitFor(() => expect(library.pity).not.toBeNull());
    const of = (key: string) => { const near = closeness(library.pity!.find((p) => p.pool === key)!); return near < 1 ? near / 2 : 1; };
    expect(of('weapon')).not.toBe(of('character'));
    expect(scenery.heat).toBe(of('character'));
    prefs.poolOf.star_rail = 'weapon';
    expect(library.pool!.pool).toBe('weapon');
    expect(scenery.heat).toBe(of('weapon'));
    prefs.poolOf.star_rail = 'chronicled'; // a pool this game does not have
    expect(library.pool!.pool).toBe('character');
    expect(scenery.heat).toBe(of('character'));
  });
});
