import { asError, backend } from '../backend/client';
import type { ApiError, CatalogItem, CatalogStatus, GameId, GameMeta, PoolInfo } from '../backend/types.gen';
import { edges, runningAt, schedule, upcomingAt } from '../domain/banners';
import { INFO } from '../domain/games';
import { Answers } from './answers.svelte';
import { clock } from './clock.svelte';
import { library } from './library.svelte';
import { newest } from './newest';
import { session } from './session.svelte';

/** Lower case with a straight apostrophe, so "Amos’ Bow" and "Amos' Bow" are the same item. */
const nameKey = (game: string, name: string) => `${game}|${name.trim().replaceAll('’', "'").toLowerCase()}`;

/** The game catalog: every item, every banner, and how fresh they are. */
class Catalog {
  items = $state.raw<readonly CatalogItem[]>([]);
  status = $state.raw<CatalogStatus | null>(null);
  #meta = $state.raw<readonly GameMeta[]>([]);
  /** Why the items or the status could not be read the last time. */
  #loadError = $state.raw<ApiError | null>(null);
  /** The banners of each game and server zone that was looked at: in which hours they open depends on the server. */
  #answers = new Answers();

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

  #banners = $derived(this.#answers.read(`${session.game}|${session.timezone}`, () => backend.getBanners(session.game, session.timezone)));
  #schedule = $derived(this.#banners && schedule(this.#banners.banners));
  /**
   * The open game's banners that run now, characters first; it changes by itself when one opens or closes. null until they
   * are there, which is not the same as an empty list.
   */
  running = $derived(this.#schedule && runningAt(this.#schedule, clock.now));
  /** The ones announced but not open yet, nearest first; null as above. */
  upcoming = $derived(this.#schedule && upcomingAt(this.#schedule, clock.now));
  /** The moments the two lists above change, for the clock. */
  edges = $derived(edges(this.#schedule ?? []));

  /** Every pool of the open game with its name, in the game's order. */
  pools = $derived<readonly PoolInfo[]>(this.#meta.find((m) => m.game === session.game)?.pools ?? []);

  /** Two games can use the same id for different items, so the open game is meant unless another is named. */
  itemById(id: string, game: GameId = session.game): CatalogItem | undefined { return this.#index.byId.get(`${INFO[game].key}|${id}`); }
  itemByName(name: string, game: GameId = session.game): CatalogItem | undefined { return this.#index.byName.get(nameKey(INFO[game].key, name)); }

  #loadItems = newest(() => Promise.all([backend.gameMeta(), backend.getCatalog()]), ([meta, { items }]) => { this.#meta = meta; this.items = items; });
  /** Only the status: after a check, or a change of its settings. */
  reloadStatus = newest(backend.getCatalogStatus, (status) => { this.status = status; });

  /** Why something of the catalog could not be read, or null. The shell says so; `reload()` tries again. */
  error = $derived(this.#loadError ?? this.#answers.trouble(() => true)?.error ?? null);

  /** For opening the app. It only fails without the items: nobody is kept from their history by anything else. */
  async load(): Promise<void> {
    const [items, status] = await Promise.allSettled([this.#loadItems(), this.reloadStatus()]);
    if (items.status === 'rejected') throw items.reason;
    this.#loadError = status.status === 'rejected' ? asError(status.reason) : null;
  }
  /**
   * After a catalog update was applied: outcomes can read differently, so what is saved about accounts is read again too.
   * It does not reject: what could not be read is in `error`.
   */
  async reload(): Promise<void> {
    const all = await Promise.allSettled([this.#loadItems(), this.reloadStatus(), this.#answers.renew(), library.reload()]);
    const failed = all.find((one) => one.status === 'rejected');
    this.#loadError = failed ? asError(failed.reason) : null;
  }
}
export const catalog = new Catalog();
