import type { GameId, PoolPity, PullOutcome } from '../backend/types.gen';
import { INFO } from './games';

/** How something is coloured: a class of `base.css`, or the usual text colour. */
export type Tone = 'gold' | 'muted' | '';

/** "50/50" or "75/25". Genshin raised its characters to 55% in version 5.0, and players still call it a 50/50. */
export const oddsName = (odds: number): string => (odds === 55 ? '50/50' : `${odds}/${100 - odds}`);

/** What a 5★ was, in the words and colours of every page. The mark says the same without colour. */
export interface OutcomeWords { text: string; tone: Tone; mark: 'check' | 'close' | 'dot' | 'unknown' }

/** `odds` is `featured_odds` of the pool it came from. null when there was nothing to win or lose. */
export function outcomeWords(outcome: PullOutcome | null, odds: number | null): OutcomeWords | null {
  const at = odds === null ? '' : ` ${oddsName(odds)}`;
  if (outcome === 'win') return { text: `Won${at}`, tone: 'gold', mark: 'check' };
  if (outcome === 'loss') return { text: `Lost${at}`, tone: 'muted', mark: 'close' };
  if (outcome === 'guaranteed') return { text: 'Guaranteed', tone: '', mark: 'dot' };
  return odds === null ? null : { text: 'Not known', tone: 'muted', mark: 'unknown' };
}

export interface GuaranteeWords {
  /** For a tab or a table: "Guaranteed", "50/50", "Not known yet". */
  short: string;
  sentence: string;
  tone: Tone;
  /** Why it is not known, for a person who asks. */
  why: string | null;
}

/**
 * Whether the next 5★ of a pool is the featured one. It never promises more than the saved pulls prove: people spend money
 * on this. null for a pool in which nothing is featured.
 */
export function guaranteeWords(game: GameId, pool: Pick<PoolPity, 'pool' | 'featured_odds' | 'guaranteed' | 'incomplete' | 'at_least' | 'five_stars'>): GuaranteeWords | null {
  if (pool.featured_odds === null) return null;
  const star = INFO[game].r5, odds = oddsName(pool.featured_odds);
  if (pool.guaranteed === false) return { short: odds, sentence: `Next ${star} is a ${odds}`, tone: '', why: null };
  if (pool.guaranteed) {
    // Two weapons are featured at once there, and the guarantee does not say which of them comes.
    if (game === 'genshin' && pool.pool === 'weapon') return { short: '1 of 2 guaranteed', sentence: 'One of the two is guaranteed', tone: 'gold', why: null };
    return { short: 'Guaranteed', sentence: `Next ${star} is guaranteed`, tone: 'gold', why: null };
  }
  // `incomplete` stays true for good. Only together with `at_least` are the missing pulls the newest ones.
  const reason = pool.incomplete && pool.at_least ? `Some of your pulls here are missing, and a ${star} may be among them.`
    : pool.five_stars === 0 ? `No ${star} is saved here yet, so nothing shows whether the one before was won or lost.`
      : `Nothing shows whether your last ${star} here was the featured one.`;
  return { short: 'Not known yet', sentence: `Not known yet if the next ${star} is guaranteed`, tone: 'muted', why: `${reason} Wishtory knows it again after your next ${star}.` };
}
