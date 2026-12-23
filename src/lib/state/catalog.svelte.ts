import { backend } from '../backend/client';
import type { BannerEntry, CatalogItem, CatalogStatus, GameId, GameMeta, PoolInfo } from '../backend/types.gen';
import { edges, runningAt, schedule, upcomingAt } from '../domain/banners';
import { INFO } from '../domain/games';
import { clock } from './clock.svelte';
import { library } from './library.svelte';
import { session } from './session.svelte';

/** Lower case with a straight apostrophe, so "Amos’ Bow" and "Amos' Bow" are the same item. */
const nameKey = (game: string, name: string) => `${game}|${name.trim().replaceAll('’', "'").toLowerCase()}`;

/** The game catalog: every item, every banner, and how fresh they are. */
class Catalog {
  items = $state.raw<readonly CatalogItem[]>([]);
  banners = $state.raw<readonly BannerEntry[]>([]);
  status = $state.raw<CatalogStatus | null>(null);
  #meta = $state.raw<readonly GameMeta[]>([]);

  #index = $derived.by(() => {
    const byId = new Map<string, CatalogItem>(), byName = new Map<string, CatalogItem>();
    for (const item of this.items) byId.set(`${item.game}|${item.id}`, item);
    // An item's own name wins over another item's alias.
    for (const item of this.items) byName.set(nameKey(item.game, item.name), item);
    for (const item of this.items) for (const alias of item.aliases) {
      const key = nameKey(item.game, alias);
      if (!byName.has(key)) byName.set(key, item);
    }
    return { byId, byName };
  });

  #schedule = $derived(schedule(this.banners, session.game, session.timezone));
  /** The open game's banners that run now, characters first; it changes by itself when one opens or closes. */
  running = $derived(runningAt(this.#schedule, clock.now));
  /** The ones announced but not open yet, nearest first. */
  upcoming = $derived(upcomingAt(this.#schedule, clock.now));
  /** The moments the two lists above change, for the clock. */
  edges = $derived(edges(this.#schedule));

  /** Every pool of the open game with its name, in the game's order. */
  pools = $derived<readonly PoolInfo[]>(this.#meta.find((m) => m.game === session.game)?.pools ?? []);

  /** Two games can use the same id for different items, so the open game is meant unless another is named. */
  itemById(id: string, game: GameId = session.game): CatalogItem | undefined { return this.#index.byId.get(`${INFO[game].key}|${id}`); }
  itemByName(name: string, game: GameId = session.game): CatalogItem | undefined { return this.#index.byName.get(nameKey(INFO[game].key, name)); }

  async load(): Promise<void> {
    const [meta, catalog, banners, status] = await Promise.all([backend.gameMeta(), backend.getCatalog(), backend.getBanners(), backend.getCatalogStatus()]);
    this.#meta = meta; this.items = catalog.items; this.banners = banners.banners; this.status = status;
  }
  /** After a catalog update was applied: outcomes can read differently, so what is saved about accounts is read again too. */
  async reload(): Promise<void> { await Promise.all([this.load(), library.reload()]); }
  /** Only the status: after a check, or a change of its settings. */
  async reloadStatus(): Promise<void> { this.status = await backend.getCatalogStatus(); }
}
export const catalog = new Catalog();
