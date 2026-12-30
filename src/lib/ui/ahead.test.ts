import { expect, it, vi } from 'vitest';
import type { CatalogItem } from '../backend/types.gen';
import { iconUrls } from '../domain/art';
import { pictures } from '../state/pictures.svelte';
import { fetchAhead } from './ahead';

const made = vi.hoisted(() => new Map<string, object>());
vi.mock('./small-copy', () => ({ copyOf: (url: string) => made.get(url), makeCopy: async (url: string) => { made.set(url, {}); } }));

it('fetches a small copy for whoever does not stand large, and does not call the file seen', async () => {
  const item: CatalogItem = { game: 'hk4e', id: '10000002', name: 'Kamisato Ayaka', aliases: [], kind: 'character', rarity: 5, paimon_key: null };
  const [url] = iconUrls(item);
  fetchAhead([{ item, large: false }]);
  await vi.waitFor(() => expect(made.has(url)).toBe(true));
  await new Promise((done) => setTimeout(done));
  // Whoever asks `seen` shows the file at once, and would show an empty place.
  expect(pictures.seen(url)).toBe(false);
});
