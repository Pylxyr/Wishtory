import type { HistoryTable, ItemKind, OwnedItem, PoolKey, PullOutcome } from '../backend/types.gen';

export interface CollectionChoice {
  kind: ItemKind | 'all';
  rank: 5 | 4 | 'all';
  sort: 'newest' | 'copies' | 'name';
}

/** Items of one rank and kind, which hang together on the wall. */
export interface Shelf { rank: number; kind: ItemKind; items: OwnedItem[] }

/** What an item is known by: its catalog id, or its name while the catalog does not have it. */
export const itemKey = (item: { item_id: string; name: string }): string => item.item_id || item.name;

const KINDS: readonly ItemKind[] = ['character', 'weapon', 'bangboo'];
const byName = (a: OwnedItem, b: OwnedItem) => a.name.localeCompare(b.name);
const byDate = (a: OwnedItem, b: OwnedItem) => (a.last < b.last ? 1 : a.last > b.last ? -1 : byName(a, b));
const ORDER: Record<CollectionChoice['sort'], (a: OwnedItem, b: OwnedItem) => number> = { newest: byDate, copies: (a, b) => b.count - a.count || byDate(a, b), name: byName };

/** The wall: the highest rank first, characters before weapons, without the shelves that are empty. */
export function shelves(items: readonly OwnedItem[], { kind, rank, sort }: CollectionChoice): Shelf[] {
  return [5, 4].filter((r) => rank === 'all' || r === rank).flatMap((r) => KINDS.filter((k) => kind === 'all' || k === kind)
    .map((k) => ({ rank: r, kind: k, items: items.filter((i) => i.rank === r && i.kind === k).sort(ORDER[sort]) })))
    .filter((shelf) => shelf.items.length > 0);
}

/** One time an item was pulled. */
export interface Arrival { time: string; pool: PoolKey | null; poolLabel: string; banner: string | null; pity: number | null; atLeast: boolean; outcome: PullOutcome | null }

/** Every time an item was pulled, newest first, and the pulls all of them took together. */
export function arrivals(table: HistoryTable, item: { item_id: string; name: string }): { list: Arrival[]; pulls: number; atLeast: boolean } {
  const wanted = table.items.map((i) => itemKey(i) === itemKey(item)), minimum = new Set(table.pity_at_least), list: Arrival[] = [];
  let pulls = 0, atLeast = false;
  for (let i = 0; i < table.item.length; i++) {
    if (!wanted[table.item[i]]) continue;
    const { pool, pool_label: poolLabel, name: banner } = table.banners[table.banner[i]], pity = table.pity[i];
    list.push({ time: table.time[i], pool, poolLabel, banner, pity, atLeast: minimum.has(i), outcome: table.outcome[i] });
    pulls += pity ?? 0;
    atLeast ||= pity === null || minimum.has(i); // one that is not counted makes the sum a minimum too
  }
  return { list, pulls, atLeast };
}
