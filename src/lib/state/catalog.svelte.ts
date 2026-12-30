import { asError, backend } from '../backend/client';
import type { ApiError, CatalogItem, CatalogStatus, GameId, GameMeta, ItemKind, PoolInfo } from '../backend/types.gen';
import { edges, runningAt, schedule, upcomingAt } from '../domain/banners';
import { INFO } from '../domain/games';
import { Answers } from './answers.svelte';
import { clock } from './clock.svelte';
import { library } from './library.svelte';
import { newest } from './newest';
import { session } from './session.svelte';

/** Lower case with a straight apostrophe, so "Amos’ Bow" and "Amos' Bow" are the same item. */
const nameKey = (game: string, name: string) => `${game}|${name.trim().replaceAll('’', "'").toLowerCase()}`;

/** What of the catalog could not be read: the banners of the open game, or items newer than the ones in use. */
export interface CatalogTrouble { what: 'items' | 'banners'; error: ApiError }

/** The game catalog: every item, every banner, and how fresh they are. */
class Catalog {
  items = $state.raw<readonly CatalogItem[]>([]);
  status = $state.raw<CatalogStatus | null>(null);
  #meta = $state.raw<readonly GameMeta[]>([]);
  /** Why the items could not be read again; those from before are still there. */
  #itemsError = $state.raw<ApiError | null>(null);
  /** Why the status could not be read the last time. Only Settings shows the status, so only Settings has to say so. */
  statusError = $state.raw<ApiError | null>(null);
  /** The banners of each game and server zone that was looked at: in which hours they open depends on the server. */
  #answers = new Answers();

  #index = $derived.by(() => {
    const byId = new Map<string, CatalogItem>(), byName = new Map<string, CatalogItem[]>();
    const named = (game: string, name: string, item: CatalogItem) => {
      const key = nameKey(game, name), found = byName.get(key);
      if (found) found.push(item);
      else byName.set(key, [item]);
    };
    for (const item of this.items) byId.set(`${item.game}|${item.id}`, item);
    // An item's own name wins over another item's alias.
    for (const item of this.items) named(item.game, item.name, item);
    for (const item of this.items) for (const alias of item.aliases) named(item.game, alias, item);
    return { byId, byName };
  });

  /** The banners of the open game, for the server of its account. */
  #open = $derived(`${session.game}|${session.timezone}`);
  #banners = $derived(this.#answers.read(this.#open, () => backend.getBanners(session.game, session.timezone)));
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
  /** Two items can have one name, as the agent Robin and the Bangboo Robin, so say the kind where it is known. */
  itemByName(name: string, game: GameId = session.game, kind?: ItemKind): CatalogItem | undefined {
    const found = this.#index.byName.get(nameKey(INFO[game].key, name));
    const fits = (item: CatalogItem) => (item.kind === 'bangboo' ? kind === 'bangboo' : !kind || (item.kind === 'character') === (kind === 'character'));
    return found?.find(fits) ?? found?.[0];
  }

  #loadItems = newest(() => Promise.all([backend.gameMeta(), backend.getCatalog()]), ([meta, { items }]) => { this.#meta = meta; this.items = items; });
  #loadStatus = newest(backend.getCatalogStatus, (status) => { this.status = status; this.statusError = null; });
  /** Asks for a game's banners before its page is drawn, as `library.ahead` does for an account's figures. */
  ahead(game: GameId, timezone: number): Promise<void> {
    return this.#answers.ahead(`${game}|${timezone}`, () => backend.getBanners(game, timezone));
  }
  /** Only the status: after a check, or a change of its settings. */
  async reloadStatus(): Promise<void> {
    try { await this.#loadStatus(); } catch (e) { this.statusError = asError(e); throw e; }
  }

  /** Which part could not be read, and why, or null. The shell says so; `reload()` tries again. */
  trouble = $derived.by((): CatalogTrouble | null => {
    if (this.#itemsError) return { what: 'items', error: this.#itemsError };
    const banners = this.#answers.trouble((key) => key === this.#open); // not those asked for ahead
    return banners && { what: 'banners', error: banners.error };
  });
  /** Whether the banners of the open game are still on their way to this page: neither there nor known to be missing. */
  asking = $derived(!this.#answers.settled(this.#open));
  /** Why the banners or the newest items are missing, or null. */
  error = $derived(this.trouble?.error ?? null);

  /** For opening the app. It only fails without the items: nobody is kept from their history by anything else. */
  async load(): Promise<void> {
    const [items] = await Promise.allSettled([this.#loadItems(), this.reloadStatus()]);
    if (items.status === 'rejected') throw items.reason;
    this.#itemsError = null;
  }
  /**
   * After a catalog update was applied: outcomes can read differently, so what is saved about accounts is read again too.
   * It does not reject: what could not be read is in `trouble` and `statusError`.
   */
  async reload(): Promise<void> {
    const [items] = await Promise.allSettled([this.#loadItems(), this.reloadStatus(), this.#answers.renew(), library.reload()]);
    this.#itemsError = items.status === 'rejected' ? asError(items.reason) : null;
  }
}
export const catalog = new Catalog();
