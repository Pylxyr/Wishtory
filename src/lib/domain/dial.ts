import type { PoolPity } from '../backend/types.gen';

/** One pull of a run, as the dial draws it. */
export interface Tick {
  /** Chance of a 5★ on this pull, 0 to 1: how far the tick reaches. */
  chance: number;
  /** Spent already. */
  lit: boolean;
  /** Gave a 4★. */
  four: boolean;
  /** From here on the chance is higher than at the start of a run. */
  soft: boolean;
}

/** The first pull, counted from 1, whose chance is higher than that of a fresh run: where soft pity begins. */
const risesAt = (rates: readonly number[]): number => rates.findIndex((r) => r > rates[0]) + 1;

/** One tick for every pull of a pool. `pity` is null when nobody can say how many are spent. */
export function dialTicks(rates: readonly number[], pity: number | null, fours: readonly number[] = []): Tick[] {
  const spent = pity ?? 0, rises = risesAt(rates);
  return rates.map((chance, i) => ({ chance, lit: i < spent, four: i < spent && fours.includes(i + 1), soft: rises > 0 && i + 1 >= rises }));
}

/** Chance of a 5★ on the next pull, after `pity` pulls without one. */
export const chanceOf = (rates: readonly number[], pity: number): number => rates[Math.min(pity, rates.length - 1)] ?? 0;

export interface Counter {
  /** Pulls since the last 5★; null when the saved pulls cannot say. */
  pity: number | null;
  /** The run began before the saved history, so the real number is this or more. */
  atLeast: boolean;
}

type Counted = Pick<PoolPity, 'pool' | 'pity' | 'hard_pity' | 'total' | 'five_stars' | 'featured_odds' | 'guaranteed'>;

/**
 * What the saved pulls prove about a counter. The games keep only the last months, so the first saved pull is often in the
 * middle of a run; `pools`, all of the account's, tell whether this history reaches back to its first day.
 */
export function counterOf(pool: Counted, pools: readonly Counted[] = [pool]): Counter {
  if (pool.pity > pool.hard_pity) return { pity: null, atLeast: false }; // a 5★ in between is missing
  return { pity: pool.pity, atLeast: pool.pity > 0 && pool.five_stars === 0 && !fromFirstDay(pools) };
}

/** Beginners' wishes are made first and never again. Where a 5★ was never won, only a whole history knows that none is owed. */
const fromFirstDay = (pools: readonly Counted[]): boolean => pools.some((p) => p.total > 0 && (
  p.pool === 'beginner' || (p.featured_odds !== null && p.five_stars === 0 && p.guaranteed === false)
));

const list = (numbers: readonly number[]) => (numbers.length < 2 ? numbers.join('') : `${numbers.slice(0, -1).join(', ')} and ${numbers.at(-1)}`);

/** Everything the dial shows, for somebody who cannot see it. `four` is what the game calls a 4★. */
export function dialWords(
  rates: readonly number[], pity: number | null, { fours = [], atLeast = false, four = '4★' }: { fours?: readonly number[]; atLeast?: boolean; four?: string }
): string {
  const hard = rates.length, rises = risesAt(rates);
  const count = pity === null ? `Not known how many of ${hard} pulls.` : `${atLeast ? 'At least ' : ''}${pity} of ${hard} pulls.`;
  // Where only the last pull differs there is no soft pity, just the guarantee.
  const soft = rises === 0 || rises === hard ? '' : pity !== null && pity >= rises ? ` In soft pity since pull ${rises}.` : ` Soft pity from pull ${rises}.`;
  const spent = fours.filter((n) => n <= (pity ?? 0));
  return `${count}${soft}${spent.length ? ` ${four} on ${spent.length === 1 ? 'pull' : 'pulls'} ${list(spent)}.` : ''}`;
}
