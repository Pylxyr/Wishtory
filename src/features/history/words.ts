// What the list says in words.
import type { HistoryHole } from '../../lib/backend/types.gen';
import type { Counter } from '../../lib/domain/dial';
import { groupDigits, plural } from '../../lib/domain/format';
import { aRank, type GameInfo } from '../../lib/domain/games';
import type { HistoryChoice, HistorySummary } from '../../lib/domain/history';
import { pullsTaken } from '../../lib/domain/pity';
import { dateLabel, dayLabel } from '../../lib/domain/time';

/** "Some Character pulls made between Mar 3 and May 9, 2026 are missing here." */
export function holeWords({ pool_label, from, to, rests_on_an_answer }: Pick<HistoryHole, 'pool_label' | 'from' | 'to' | 'rests_on_an_answer'>): string {
  const some = rests_on_an_answer ? 'Going by your answer about another time, some' : 'Some';
  return `${some} ${pool_label} pulls ${madeWhen(from, to)}are missing here.`;
}
function madeWhen(from: string | null, to: string | null): string {
  if (from === null) return to === null ? '' : `made before ${dateLabel(to)} `;
  if (to === null) return `made after ${dateLabel(from)} `;
  if (from.slice(0, 10) === to.slice(0, 10)) return `made on ${dateLabel(to)} `;
  return `made between ${from.slice(0, 4) === to.slice(0, 4) ? dayLabel(from) : dateLabel(from)} and ${dateLabel(to)} `;
}

/** How long ago the last 5★ or 4★ of a pool was, by its pulls; `seen` is whether one is saved at all. */
export function sinceWords(star: string, { pity, atLeast }: Counter, seen: boolean): string {
  if (pity === null) return `Not known how many since the last ${star}`;
  return `${pullsTaken(pity, atLeast)} ${seen ? `since the last ${star}` : `without ${aRank(star)}`}`;
}

/** What the chosen pools and the search hold; `matching` pulls do. A search by name says how many there are and nothing about luck. */
export function summaryWords(r5: string, { fives, pulls, average, runs, won, decided }: HistorySummary, matching: number): { title: string; lines: string[] } {
  const found = fives ? `${groupDigits(fives)} ${r5}` : `No ${r5}`, lines: string[] = [];
  if (average !== null) {
    const taken = Number(average.toFixed(1));
    lines.push(fives === 1 ? `It took ${plural(taken, 'pull')}` : `${taken} pulls each on average${runs < fives ? `, from ${plural(runs, 'complete run')}` : ''}`);
  }
  if (decided) lines.push(`${groupDigits(won)} of ${groupDigits(decided)} won`);
  return { title: pulls !== null ? `${found} in ${plural(pulls, 'pull')}` : fives ? found : plural(matching, 'pull'), lines };
}

/** Whether something narrows the list down besides the ranks, which are a lasting choice. */
export const narrowed = (choice: HistoryChoice): boolean => choice.tossed || choice.pool !== null || choice.query.trim() !== '';

/** Why nothing is listed, with every filter that is on; `hidden` pulls would be there with every rank shown. */
export function nothingWords(info: Pick<GameInfo, 'r5' | 'r4'>, choice: HistoryChoice, pool: string | undefined, hidden: number): { title: string; why: string } {
  const what = choice.tossed ? `${info.r5} that was won or lost` : { five: info.r5, four: `${info.r5} or ${info.r4}`, all: 'pull' }[choice.ranks];
  const query = choice.query.trim();
  const why = `No ${what}${pool ? ` from the ${pool}` : ''}${query ? ` has “${query}” in its name or its banner` : ' is saved'}.`;
  const rest = hidden ? ` ${plural(hidden, 'pull')} of a lower rank ${hidden === 1 ? 'is' : 'are'} hidden.` : '';
  return { title: 'Nothing to show', why: why + rest };
}
