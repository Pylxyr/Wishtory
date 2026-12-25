// The names under the art of a stage: as large as their places allow, on one line where that can be, and otherwise in lines
// that are broken here, so that the lines of one name begin at one edge and still stand under the middle of the figure.
import type { GameId } from '../../lib/backend/types.gen';

/** The width of a letter in the display face of a game, as a share of the type size: the most that any 5★ in the catalog needs. */
const LETTER: Record<GameId, number> = { genshin: 0.58, star_rail: 0.62, zenless: 0.63 };

/** The tokens for the size of a name, largest first, with their rem. */
const SIZES = [{ size: 'h2', rem: 1.4375 }, { size: 'h3', rem: 1.1875 }, { size: 'body', rem: 1 }, { size: 'small', rem: 0.875 }] as const;
export type Size = (typeof SIZES)[number]['size'];

/** A name in at most so many lines, as even as its words allow. A dot between two parts ends a line and never begins one. */
export function linesOf(name: string, count: number): string[] {
  const words = name.replaceAll(' •', '\u00a0•').split(' ');
  if (count < 2 || words.length < 2) return [words.join(' ')];
  const ways = words.slice(1).map((_, i) => [words.slice(0, i + 1).join(' '), ...linesOf(words.slice(i + 1).join(' '), count - 1)]);
  const longest = (lines: string[]) => Math.max(...lines.map((line) => line.length));
  return ways.reduce((best, way) => (longest(way) < longest(best) ? way : best));
}

/**
 * How the names of a stage are set, all in one size and each in as few lines as that takes: `room` is the width of its place in
 * rem, and `largest` is the largest size there is height for. What fits nowhere is set small, in three lines.
 */
export function setNames(
  game: GameId, places: readonly { name: string; room: number }[], largest: Size
): { size: Size; lines: string[][] } {
  const from = SIZES.findIndex(({ size }) => size === largest);
  for (const most of [1, 2, 3]) {
    // To stay on one line a name gets smaller, but not smaller than the text beside it.
    for (const { size, rem } of SIZES.slice(from, most === 1 ? -1 : undefined)) {
      const lines = places.map(({ name, room }) => [1, 2, 3].slice(0, most)
        .map((count) => linesOf(name, count)).find((all) => all.every((line) => line.length * LETTER[game] * rem <= room)));
      if (lines.every((own) => own !== undefined)) return { size, lines };
    }
  }
  return { size: 'small', lines: places.map(({ name }) => linesOf(name, 3)) };
}
