// What the list says in words.
import type { GameInfo } from '../../lib/domain/games';
import { plural } from '../../lib/domain/format';
import type { Gap, HistoryChoice } from '../../lib/domain/history';
import { dateLabel, dayLabel } from '../../lib/domain/time';

/** "Some Character pulls made between Mar 3 and May 9, 2026 are missing here." */
export function gapWords({ label, older, newer }: Pick<Gap, 'label' | 'older' | 'newer'>): string {
  if (newer === null) return `Some ${label} pulls made after ${dateLabel(older)} are missing here.`;
  if (newer.slice(0, 10) === older.slice(0, 10)) return `Some ${label} pulls made on ${dateLabel(newer)} are missing here.`;
  const from = older.slice(0, 4) === newer.slice(0, 4) ? dayLabel(older) : dateLabel(older);
  return `Some ${label} pulls made between ${from} and ${dateLabel(newer)} are missing here.`;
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
