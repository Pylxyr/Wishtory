import type { BannerEntry, GameId, PoolKey } from '../backend/types.gen';
import { toMoment } from './time';

/** A banner with its window as moments. It runs while `start <= now < end`. */
export interface TimedBanner { id: string; pool: PoolKey; name: string; start: number; end: number; featured5: string[]; featured4: string[] }

/** Character banners first, then weapons, then the rest; the same order everywhere. */
const poolOrder = (pool: PoolKey): number => (pool === 'character' ? 0 : pool === 'weapon' ? 1 : 2);

/** Zenless rerun periods are published under the character and weapon pools and told apart by their id only. */
export function poolOf(banner: Pick<BannerEntry, 'id' | 'pool'>): PoolKey {
  if (banner.id.endsWith('-rescreening')) return 'rescreening';
  if (banner.id.endsWith('-reverberation')) return 'reverberation';
  return banner.pool;
}

/** Every banner of a game on the clock of a server in `timezone`. */
export function schedule(banners: readonly BannerEntry[], game: GameId, timezone: number): TimedBanner[] {
  return banners.filter((b) => b.game === game).map((b) => ({
    id: b.id, pool: poolOf(b), name: b.name, featured5: b.featured_5, featured4: b.featured_4,
    // The published end is the last second a banner is open.
    start: toMoment(b.start, timezone), end: toMoment(b.end, timezone) + 1000
  }));
}

/** The banners open at `now`: characters first, and within a pool the one that ends soonest first. */
export const runningAt = (list: readonly TimedBanner[], now: number): TimedBanner[] =>
  list.filter((b) => b.start <= now && now < b.end).sort((a, b) => poolOrder(a.pool) - poolOrder(b.pool) || a.end - b.end || a.start - b.start);

/** The banners announced but not open yet, nearest first. */
export const upcomingAt = (list: readonly TimedBanner[], now: number): TimedBanner[] =>
  list.filter((b) => b.start > now).sort((a, b) => a.start - b.start || poolOrder(a.pool) - poolOrder(b.pool));

/** Every moment at which a banner opens or closes, earliest first: when the lists above change. */
export const edges = (list: readonly TimedBanner[]): number[] => [...new Set(list.flatMap((b) => [b.start, b.end]))].sort((a, b) => a - b);
