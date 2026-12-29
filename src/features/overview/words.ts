// What this page says in words. Each of them says no more than the saved pulls prove.
import type { FiveStar, GameId, Gap, PoolPity, PullPlan } from '../../lib/backend/types.gen';
import type { TimedBanner } from '../../lib/domain/banners';
import { counterOf } from '../../lib/domain/dial';
import { groupDigits, percent, plural } from '../../lib/domain/format';
import { INFO } from '../../lib/domain/games';
import { outcomeWords, type OutcomeWords } from '../../lib/domain/outcome';
import { FOUR_STAR_PITY, inSoftPity } from '../../lib/domain/pity';
import { duration, gapWords, momentLabel } from '../../lib/domain/time';

export { shortPool } from '../../lib/domain/games';

const MINUTE = 60_000, HOUR = 60 * MINUTE, DAY = 24 * HOUR;

/** "13 d", "1 d 5 h", "5 h", "24 m": as exact as it is urgent, and never more than it is. */
function roughly(ms: number): string {
  const days = Math.floor(ms / DAY), hours = Math.floor((ms % DAY) / HOUR);
  if (days >= 2) return `${days} d`;
  if (days === 1) return hours ? `1 d ${hours} h` : '1 d';
  return hours > 0 ? `${hours} h` : ms >= MINUTE ? `${Math.floor(ms / MINUTE)} m` : 'under a minute';
}
export const timeLeft = (ms: number): string => `${roughly(ms)} left`;

/** The stage has room for more: "13 d 11 h left", "5 h 24 m left". Minutes only count on the last day. */
export const stageTime = (ms: number): string => `${ms < DAY ? duration(ms) : duration(ms).replace(/( 0 h)? \d+ m$/, '')} left`;

/** Until when that is on the clock of this PC: "until 18:59 today", "until Fri, Jan 9, 18:59". */
export function untilWords(end: number, now: number): string {
  const label = momentLabel(end), clock = label.split(', ')[1], day = new Date(now);
  for (const word of ['today', 'tomorrow']) {
    if (new Date(end).toDateString() === day.toDateString()) return `until ${clock} ${word}`;
    day.setDate(day.getDate() + 1);
  }
  return `until ${new Date(end).toLocaleString('en-US', { weekday: 'short' })}, ${label}`;
}

/** null for a pool without soft pity. */
export function softPityWords(pool: PoolPity): string | null {
  if (pool.soft_pity === null) return null;
  if (inSoftPity(pool)) return 'In soft pity';
  const { pity, atLeast } = counterOf(pool);
  if (pity === null || (pool.total === 0 && pool.at_least)) return `Soft pity from pull ${pool.soft_pity}`;
  return `Soft pity in ${pool.soft_pity - pity}${atLeast ? ' at most' : ''}`;
}

const MARKS: OutcomeWords['mark'][] = ['check', 'close', 'dot', 'unknown'];

/** What the marks under these 5★ mean, "won 50/50", "lost", "guaranteed": only those that are there, and the odds once. */
export function markWords(fives: readonly Pick<FiveStar, 'outcome'>[], odds: number | null): OutcomeWords[] {
  const marked = fives.map((five) => outcomeWords(five.outcome, odds));
  const there = MARKS.flatMap((mark) => marked.find((words) => words?.mark === mark) ?? []);
  const won = there.some(({ mark }) => mark === 'check');
  return there.map((words) => ({ ...words, text: won && words.mark === 'close' ? 'lost' : words.text.toLowerCase() }));
}

/** A sentence about pulls that are missing, among those the counter would count. */
type Told = {
  text: string;
  /** What the person has said about this time, which they can take back; null where they were not asked. */
  gap: Gap | null;
  /** An import can bring what is missing. */
  importHelps: boolean;
};

/** What is said about pulls that are missing, or may be, among those the counter would count. */
export type MissingPulls = {
  /** Only the person can know, and they have not said it yet. `text` says the same without a question. */
  asked: { gap: Gap; question: string; text: string } | null;
  /** What stands below that: what the saved pulls show by themselves, or the answers the counter runs across, newest first. */
  told: Told[];
};

/** null where the counter is right and stands on no answer. */
export function missingPulls(pool: PoolPity, now: number): MissingPulls | null {
  if (pool.total === 0) return null;
  // The counter goes back to the newest time that is not answered with `nothing`, and across those that are.
  // It never goes back past the last 5★, so an older time does not touch it.
  const lastFive = pool.recent_fives[0]?.time ?? '', since = pool.gaps.filter((gap) => gap.to > lastFive);
  const open = since.filter((gap) => gap.missing !== 'nothing').at(-1);
  const crossed: Told[] = since.slice(open ? since.indexOf(open) + 1 : 0).reverse()
    .map((gap) => ({ text: `You said you made no pulls ${gapWords(gap, now)}.`, gap, importHelps: false }));
  if (!pool.at_least) return crossed.length ? { asked: null, told: crossed } : null;
  if (open) {
    const when = gapWords(open, now);
    if (open.missing === null) return { asked: { gap: open, question: `Did you pull ${when}?`, text: `Pulls ${when} may be missing.` }, told: crossed };
    return { asked: null, told: [...crossed, { text: `Pulls ${when} are missing, so only later ones are counted.`, gap: open, importHelps: true }] };
  }
  // The saved pulls show by themselves that some are missing. Nobody knows when those were made.
  const text = pool.incomplete ? 'Some of your pulls here are missing, so only the ones after them are counted.' : 'Only the pulls that are certain are counted, so you may be further.';
  return { asked: null, told: [{ text, gap: null, importHelps: pool.incomplete }, ...crossed] };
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

/** How many pulls make it certain, from what is saved. The worst is counted, so it is never more than this. */
export function sureWords(plan: PullPlan, saved: number | null): string {
  const most = plan.cdf.length - 1, more = most - (saved ?? 0);
  if (saved === null) return `${plural(most, 'pull makes', 'pulls make')} it certain`;
  if (more > 0) return `${more} more ${more === 1 ? 'makes' : 'make'} it certain`;
  return more ? `At least ${groupDigits(-more)} to spare` : 'Just enough to be certain';
}
