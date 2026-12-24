// What this page says in words. Each of them says no more than the saved pulls prove.
import type { GameId, PoolPity, PullPlan } from '../../lib/backend/types.gen';
import type { TimedBanner } from '../../lib/domain/banners';
import { counterOf } from '../../lib/domain/dial';
import { percent } from '../../lib/domain/format';
import { INFO } from '../../lib/domain/games';
import { FOUR_STAR_PITY, inSoftPity } from '../../lib/domain/pity';

/** "Character Event Wish" as "Character": every pool of a game is a wish, a warp or a channel. The rerun pools of Zenless have a word of their own. */
export const shortPool = (label: string): string => label.replace(/(?<=.) (Event )?(Wish|Warp|Channel)$/, '').replace(/^.* (?=(Rescreening|Reverberation)$)/, '');

const MINUTE = 60_000, HOUR = 60 * MINUTE, DAY = 24 * HOUR;

/** "13 d", "1 d 5 h", "5 h", "24 m": as exact as it is urgent, and never more than it is. */
function roughly(ms: number): string {
  const days = Math.floor(ms / DAY), hours = Math.floor((ms % DAY) / HOUR);
  if (days >= 2) return `${days} d`;
  if (days === 1) return hours ? `1 d ${hours} h` : '1 d';
  return hours > 0 ? `${hours} h` : ms >= MINUTE ? `${Math.floor(ms / MINUTE)} m` : 'under a minute';
}
export const timeLeft = (ms: number): string => `${roughly(ms)} left`;

/** null for a pool without soft pity. */
export function softPityWords(pool: PoolPity): string | null {
  if (pool.soft_pity === null) return null;
  if (inSoftPity(pool)) return 'In soft pity';
  const { pity, atLeast } = counterOf(pool);
  if (pity === null || (pool.total === 0 && pool.at_least)) return `Soft pity from pull ${pool.soft_pity}`;
  return `Soft pity in ${pool.soft_pity - pity}${atLeast ? ' at most' : ''}`;
}

/** Why a counter is only a minimum, and null where it is right. */
export function missingWords(pool: PoolPity): string | null {
  if (!pool.at_least || pool.total === 0) return null;
  return pool.incomplete ? 'Some of your pulls here are missing. Only the ones after them are counted.' : 'Your saved pulls begin in the middle of this run, so you may be further.';
}

const list = (names: string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`);

/** Who comes next in a pool, from its banners that open together. `nameOf` knows the items of the catalog. */
export function nextWords(next: readonly TimedBanner[], now: number, nameOf: (id: string) => string | undefined): string | null {
  if (!next.length) return null;
  const names = [...new Set(next.flatMap((b) => {
    const known = b.featured5.map(nameOf).filter((n) => n !== undefined);
    return known.length && known.length === b.featured5.length ? known : [b.name];
  }))];
  return `Next ${names.length === 1 ? 'comes' : 'come'} ${list(names)}, in ${roughly(next[0].start - now)}`;
}

const an = (rank: string) => (/^[AS]-/.test(rank) ? `an ${rank}` : `a ${rank}`);

/** By when a 4★ is certain; null where the saved pulls do not show it. */
export function fourWords(game: GameId, pool: PoolPity): string | null {
  // One of the missing pulls can have been a 4★, and then the next one is further away than it looks.
  if (pool.total === 0 || (pool.four_at_least && pool.incomplete)) return null;
  const left = Math.max(1, FOUR_STAR_PITY - pool.four_pity), four = an(INFO[game].r4);
  return `${four[0].toUpperCase()}${four.slice(1)} ${left === 1 ? 'on the next pull' : `within ${left} pulls`}`;
}

/** The chance to have what the pool is pulled for, with so many pulls: "64% chance" and "of the featured 5★". */
export function chanceWords(game: GameId, plan: PullPlan, pulls: number): { chance: string; of: string } {
  const star = INFO[game].r5;
  const what = !plan.featured ? an(star) : game === 'genshin' && plan.pool === 'weapon' ? `the ${star} you chose` : `the featured ${star}`;
  return { chance: `${percent(plan.cdf[Math.min(pulls, plan.cdf.length - 1)] ?? 0)} chance`, of: `of ${what}` };
}
