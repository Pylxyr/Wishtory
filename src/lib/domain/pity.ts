import type { PoolKey, PoolPity } from '../backend/types.gen';
import { plural } from './format';

/** The guaranteed 4★ comes by the tenth pull in every pool of every game. */
export const FOUR_STAR_PITY = 10;
/** Used only when a pull's pool is not known, so its bar still shows something sensible. */
const UNKNOWN_POOL = { hard_pity: 90, soft_pity: 74 };

/** "12 pulls", or "at least 12 pulls" where the counting began before the saved history does. */
export const pullsTaken = (pulls: number, atLeast = false): string => `${atLeast ? 'at least ' : ''}${plural(pulls, 'pull')}`;

export const inSoftPity = (p: Pick<PoolPity, 'pity' | 'soft_pity'>): boolean => p.soft_pity != null && p.pity >= p.soft_pity;

/** How close a counter is to soft pity (or to the guarantee, for a pool without one), 0 to 1. */
export const closeness = (p: Pick<PoolPity, 'pity' | 'soft_pity' | 'hard_pity'>): number => Math.min(1, p.pity / (p.soft_pity ?? p.hard_pity));

/**
 * How far along its pool's own pity a pull landed, as a percentage, and whether that was inside soft pity. A weapon
 * pool is full at 80, the Departure Warp at 50, the rest at 90. null for a pull without a pity figure or below 4★.
 */
export function pityBar(
  pull: { pity: number | null; rank: number; pool: PoolKey | null }, pools: readonly Pick<PoolPity, 'pool' | 'hard_pity' | 'soft_pity'>[]
): { percent: number; soft: boolean } | null {
  if (pull.pity == null || pull.rank < 4) return null;
  if (pull.rank === 4) return { percent: Math.min(100, (pull.pity / FOUR_STAR_PITY) * 100), soft: false };
  const pool = pools.find((p) => p.pool === pull.pool) ?? UNKNOWN_POOL;
  return { percent: Math.min(100, (pull.pity / pool.hard_pity) * 100), soft: pool.soft_pity != null && pull.pity >= pool.soft_pity };
}

/**
 * By when a 4★ is certain: "4★ within 7 pulls", with `star` for what the game calls one. A 5★ does not start this counter
 * again. null where the saved pulls do not show it: one of the missing ones can have been a 4★.
 */
export function fourWithin(star: string, p: Pick<PoolPity, 'four_pity' | 'four_at_least' | 'incomplete' | 'total'>): string | null {
  if (p.total === 0 || (p.four_at_least && p.incomplete)) return null;
  const left = Math.max(1, FOUR_STAR_PITY - p.four_pity);
  return `${star} ${left === 1 ? 'on the next pull' : `within ${left} pulls`}`;
}
