// What the wall and the stage say in words.
import type { GameId, ItemKind } from '../../lib/backend/types.gen';
import type { Arrival, CollectionChoice, Cost } from '../../lib/domain/collection';
import { plural } from '../../lib/domain/format';
import { copyLabel, type GameInfo } from '../../lib/domain/games';
import { pullsTaken } from '../../lib/domain/pity';
import { dateLabel } from '../../lib/domain/time';

/** How many stand on the shelves of a rank: "17", or "3 of 17" when a filter leaves some out. `whole` says it to somebody who hears it. */
export function shelfWords(rank: string, shown: number, all: number): { count: string; whole: string } {
  return shown < all ? { count: `${shown} of ${all}`, whole: `${shown} of your ${all} at ${rank} ${shown === 1 ? 'is' : 'are'} shown.` } : { count: String(all), whole: `You have ${all} at ${rank}.` };
}

/** Whether something is left out. How the wall is sorted leaves nothing out. */
export const narrowed = ({ kind, rank, query }: CollectionChoice): boolean => kind !== 'all' || rank !== 'all' || query.trim() !== '';

/** Why the wall is empty, with every filter that is on: "No 5★ weapon named “qi”". */
export function nothingWords(info: Pick<GameInfo, 'r5' | 'r4' | 'kinds'>, { kind, rank, query }: CollectionChoice): string {
  const what = [rank === 'all' ? '' : rank === 5 ? info.r5 : info.r4, kind === 'all' ? '' : info.kinds[kind].replace(/s$/, '')].filter(Boolean).join(' ');
  const wanted = query.trim();
  return `${what ? `No ${what}` : 'Nobody and nothing'} ${wanted ? `named “${wanted}”` : 'yet'}`;
}

/** "214 pulls" "for 3 copies". Where nobody can know there is no sum, and `rest` says of which copy. */
export function costWords(cost: Cost, came: readonly Pick<Arrival, 'time'>[]): { sum: string | null; rest: string } {
  if (cost.kind === 'minimum') return { sum: `At least ${plural(cost.pulls, 'pull')}`, rest: '' };
  if (cost.kind === 'known') return { sum: pullsTaken(cost.pulls), rest: came.length > 1 ? `for ${came.length} copies` : '' };
  const { which: [one, ...others] } = cost, all = came.length;
  const what = all === 1 ? 'it' : others.length + 1 === all ? 'they' : others.length ? `${others.length + 1} of the ${all}`
    : one === all - 1 ? 'the first one' : `the one from ${dateLabel(came[one].time)}`;
  return { sum: null, rest: `What ${what} cost is not known` };
}

function copies(game: GameId, kind: ItemKind, count: number, from: string): string {
  const label = copyLabel(game, kind, count);
  if (!label) return (count === 1 ? 'One copy' : plural(count, 'copy', 'copies')) + from;
  return `${label.name}${from}${label.spare ? `, and ${label.spare} more` : ''}`;
}

/** "Constellation 2", "Superimposition 5, and 2 more"; a Bangboo has copies and no level. */
export const copyWords = (game: GameId, kind: ItemKind, count: number): string => copies(game, kind, count, '');

/** The same where it stands alone. In the game it can be more, and nobody should think that it was counted wrong. */
export const levelWords = (game: GameId, kind: ItemKind, count: number): string => copies(game, kind, count, ' from your pulls');

/** What the counts leave out, for the head of the wall. */
export const countedWords = (game: GameId): { long: string; short: string } => ({
  long: `Counts saved pulls, not what came free from ${game === 'genshin' ? 'events, shops or a Stella Fortuna' : 'events or shops'}.`,
  short: 'From your pulls only, without free copies.'
});
