import type { HistoryTable, ItemKind, OwnedItem, PoolKey, PullOutcome } from '../backend/types.gen';
import { fold, matcher } from './search';

export interface CollectionChoice {
  kind: ItemKind | 'all';
  rank: 5 | 4 | 'all';
  sort: 'newest' | 'copies' | 'name';
  query: string;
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
export function shelves(items: readonly OwnedItem[], { kind, rank, sort, query }: CollectionChoice): Shelf[] {
  const matches = matcher(query), found = query.trim() ? items.filter((i) => matches(fold(i.name))) : items;
  return ([5, 4] as const).filter((r) => rank === 'all' || r === rank).flatMap((r) => KINDS.filter((k) => kind === 'all' || k === kind)
    .map((k) => ({ rank: r, kind: k, items: found.filter((i) => i.rank === r && i.kind === k).sort(ORDER[sort]) })))
    .filter((shelf) => shelf.items.length > 0);
}

/**
 * Who stands on the stage, by `itemKey`: the last one for as long as it hangs on the wall, and also when nothing does. Otherwise the
 * newest of the highest rank there is, whatever its kind and wherever the wall has it. null when nobody ever stood there.
 */
export function standing(wall: readonly Shelf[], last: string | null): string | null {
  if (!wall.length || wall.some(({ items }) => items.some((i) => itemKey(i) === last))) return last;
  const [newest] = wall.filter(({ rank }) => rank === wall[0].rank).flatMap(({ items }) => items).sort(byDate);
  return itemKey(newest);
}

/** A face by its number, counted through all shelves, and the column that up and down keep to, as a share of the width; null for its own. */
export interface Place { at: number; goal: number | null }

/** Where an arrow key, Home or End leads from a face, on shelves of so many faces in so many columns; null for any other key. */
export function reached(wall: readonly { count: number; columns: number }[], { at, goal }: Place, key: string): Place | null {
  const all = wall.reduce((sum, { count }) => sum + count, 0);
  if (!all) return null;
  const aside = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: all - 1 }[key];
  if (aside !== undefined) return { at: Math.max(0, Math.min(aside, all - 1)), goal: null };
  if (key !== 'ArrowUp' && key !== 'ArrowDown') return null;
  let begins = 0;
  const rows = wall.flatMap(({ count, columns }) => {
    const first = begins;
    begins += count;
    return Array.from({ length: Math.ceil(count / columns) }, (_, r) => ({ from: first + r * columns, count: Math.min(columns, count - r * columns), columns }));
  });
  const here = rows.findLastIndex(({ from }) => from <= at), { from, columns } = rows[here];
  const middle = goal ?? (at - from + 0.5) / columns, to = rows[here + (key === 'ArrowUp' ? -1 : 1)];
  return to ? { at: to.from + Math.min(Math.floor(middle * to.columns), to.count - 1), goal: middle } : { at, goal };
}

/** One time an item was pulled. `pity` is null where nobody can know how many pulls it took. */
export interface Arrival { time: string; pool: PoolKey | null; poolLabel: string; banner: string | null; pity: number | null; atLeast: boolean; outcome: PullOutcome | null }

/**
 * Every time an item was pulled, newest first, by its `itemKey`. The table is gone through once: a key that is held down asks about
 * thirty items a second, and there can be 50,000 pulls. A pull that may be there twice is in no number, so it is not here either.
 */
export function arrivalsIn(table: HistoryTable): (key: string) => Arrival[] {
  const rows = new Map<string, number[]>(), minimum = new Set(table.pity_at_least), twice = new Set(table.maybe_twice);
  const listOf = table.items.map((item) => {
    if (item.rank < 4) return null;
    const list = rows.get(itemKey(item)) ?? [];
    rows.set(itemKey(item), list);
    return list;
  });
  for (let i = 0; i < table.item.length; i++) if (!twice.has(i)) listOf[table.item[i]]?.push(i);
  return (key) => (rows.get(key) ?? []).map((i) => {
    const { pool, pool_label: poolLabel, name: banner } = table.banners[table.banner[i]];
    return { time: table.time[i], pool, poolLabel, banner, pity: table.pity[i], atLeast: minimum.has(i), outcome: table.outcome[i] };
  });
}

/** What all copies took together. `minimum` is said of an only copy; of several nothing is added up when one is not known, and `which` are those. */
export type Cost = { kind: 'known'; pulls: number } | { kind: 'minimum'; pulls: number } | { kind: 'unknown'; which: number[] };

export function costOf(came: readonly Pick<Arrival, 'pity' | 'atLeast'>[]): Cost {
  if (came.length === 1 && came[0].atLeast && came[0].pity !== null) return { kind: 'minimum', pulls: came[0].pity };
  const which = came.flatMap(({ pity, atLeast }, i) => (pity === null || atLeast ? [i] : []));
  return which.length ? { kind: 'unknown', which } : { kind: 'known', pulls: came.reduce((sum, { pity }) => sum + (pity ?? 0), 0) };
}
