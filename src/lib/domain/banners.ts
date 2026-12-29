import type { BannerEntry, PoolKey } from '../backend/types.gen';

/** A banner with its window as moments. It runs while `start <= now < end`; `end` is null when nobody has named one. */
export interface TimedBanner { id: string; pool: PoolKey; name: string; start: number; end: number | null; featured5: string[]; featured4: string[] }

/** Character banners first, then weapons, then the rest; the same order everywhere. */
const poolOrder = (pool: PoolKey): number => (pool === 'character' ? 0 : pool === 'weapon' ? 1 : 2);

/** The banners of a game, whose times are right for the server they were asked for and in UTC. */
export const schedule = (banners: readonly BannerEntry[]): TimedBanner[] => banners.map((b) => ({
  id: b.id, pool: b.pool, name: b.name, featured5: b.featured_5, featured4: b.featured_4,
  start: Date.parse(b.start), end: b.end === null ? null : Date.parse(b.end) + 1000 // `end` names the last second it is open
}));

const byEnd = (a: TimedBanner, b: TimedBanner): number => (a.end === null || b.end === null ? Number(a.end === null) - Number(b.end === null) : a.end - b.end);

/** The banners open at `now`: characters first, and within a pool the one that ends soonest first, one without an end last. */
export const runningAt = (list: readonly TimedBanner[], now: number): TimedBanner[] =>
  list.filter((b) => b.start <= now && (b.end === null || now < b.end)).sort((a, b) => poolOrder(a.pool) - poolOrder(b.pool) || byEnd(a, b) || a.start - b.start);

/** The banners announced but not open yet, nearest first. */
export const upcomingAt = (list: readonly TimedBanner[], now: number): TimedBanner[] =>
  list.filter((b) => b.start > now).sort((a, b) => a.start - b.start || poolOrder(a.pool) - poolOrder(b.pool));

/** Every moment at which a banner opens or closes, earliest first: when the lists above change. */
export const edges = (list: readonly TimedBanner[]): number[] => [...new Set(list.flatMap((b) => (b.end === null ? [b.start] : [b.start, b.end])))].sort((a, b) => a - b);
