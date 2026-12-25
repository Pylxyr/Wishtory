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
  /** Not spent, but the saved pulls reach it. */
  near: boolean;
}

/** The first pull, counted from 1, whose chance is higher than that of a fresh run: where soft pity begins. */
const risesAt = (rates: readonly number[]): number => rates.findIndex((r) => r > rates[0]) + 1;

/** One tick for every pull of a pool. `pity` is null when nobody can say how many are spent; then nobody can say how far `saved` ones reach. */
export function dialTicks(
  rates: readonly number[], pity: number | null, { fours = [], saved = 0 }: { fours?: readonly number[]; saved?: number } = {}
): Tick[] {
  const spent = pity ?? 0, rises = risesAt(rates);
  return rates.map((chance, i) => ({
    chance, lit: i < spent, four: i < spent && fours.includes(i + 1), soft: rises > 0 && i + 1 >= rises,
    near: pity !== null && i >= spent && i < spent + saved
  }));
}

/** Chance of a 5★ on the next pull, after `pity` pulls without one. */
export const chanceOf = (rates: readonly number[], pity: number): number => rates[Math.min(pity, rates.length - 1)] ?? 0;

export interface Counter {
  /** Pulls since the last 5★; null when nobody can say. */
  pity: number | null;
  /** The run began before the saved pulls do, or some of it are missing: the real number is this or more. */
  atLeast: boolean;
}

/** What a dial may say about a pool: no more than its saved pulls prove. */
export function counterOf({ pity, total, at_least }: { pity: number; total: number; at_least: boolean }): Counter {
  if (total === 0) return { pity: 0, atLeast: false }; // nothing pulled, so there is nothing to be careful about
  // Pulls are missing right after the last saved one. "At least 0" would say nothing.
  return at_least && pity === 0 ? { pity: null, atLeast: false } : { pity, atLeast: at_least };
}

const list = (numbers: readonly number[]) =>
  (numbers.length < 2 ? numbers.join('') : `${numbers.slice(0, -1).join(', ')} and ${numbers.at(-1)}`);

/** Everything the dial shows, for somebody who cannot see it. `four` is what the game calls a 4★. */
export function dialWords(
  rates: readonly number[], pity: number | null,
  { fours = [], atLeast = false, four = '4★' }: { fours?: readonly number[]; atLeast?: boolean; four?: string } = {}
): string {
  const hard = rates.length, rises = risesAt(rates);
  const count = pity === null ? `Not known how many of ${hard} pulls.` : `${atLeast ? 'At least ' : ''}${pity} of ${hard} pulls.`;
  // Where only the last pull differs there is no soft pity, just the guarantee.
  const soft = rises === 0 || rises === hard ? ''
    : pity !== null && pity >= rises ? ` In soft pity since pull ${rises}.` : ` Soft pity from pull ${rises}.`;
  const spent = fours.filter((n) => n <= (pity ?? 0));
  if (!spent.length) return count + soft;
  // Counted from the first saved pull of the run, which need not be its first.
  return `${count}${soft} ${four} on ${atLeast ? 'saved ' : ''}${spent.length === 1 ? 'pull' : 'pulls'} ${list(spent)}.`;
}
