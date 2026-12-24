// The names under the art of a stage: as large as their places allow, on one line where that can be, and otherwise in lines
// that are broken here, so that the lines of one name begin at one edge and still stand under the middle of the figure.
import type { GameId } from '../../lib/backend/types.gen';

/** The width of a letter in the display face of a game, as a share of the type size: the most that any 5★ in the catalog needs. */
const LETTER: Record<GameId, number> = { genshin: 0.58, star_rail: 0.62, zenless: 0.63 };

/** The sizes of the tokens that a name can have, largest first, in rem. */
const SIZES = { h2: 1.4375, h3: 1.1875, body: 1, small: 0.875 };
export type Size = keyof typeof SIZES;

/** A name in at most so many lines, as even as its words allow. A dot between two parts ends a line and never begins one. */
export function linesOf(name: string, count: number): string[] {
  const words = name.replaceAll(' •', '\u00a0•').split(' ');
  if (count < 2 || words.length < 2) return [words.join(' ')];
  const ways = words.slice(1).map((_, i) => [words.slice(0, i + 1).join(' '), ...linesOf(words.slice(i + 1).join(' '), count - 1)]);
  const longest = (lines: string[]) => Math.max(...lines.map((line) => line.length));
  return ways.reduce((best, way) => (longest(way) < longest(best) ? way : best));
}

/**
 * How the names of a stage are set, all in one size and each in as few lines as that takes: `rooms` are the widths of their
 * places in rem, and `most` is the largest size there is height for. What fits nowhere is set small, in three lines.
 */
export function setNames(game: GameId, names: readonly string[], rooms: readonly number[], most: Size): { size: Size; lines: string[][] } {
  const sizes = Object.keys(SIZES) as Size[], from = sizes.indexOf(most);
  const set = (name: string, room: number, size: Size, most: number): string[] | undefined => [1, 2, 3].slice(0, most)
    .map((count) => linesOf(name, count)).find((lines) => lines.every((line) => line.length * LETTER[game] * SIZES[size] <= room));
  for (const most of [1, 2, 3]) {
    // To stay on one line a name gets smaller, but not smaller than the text beside it.
    for (const size of sizes.slice(from, most === 1 ? -1 : undefined)) {
      const lines = names.map((name, i) => set(name, rooms[i] ?? Infinity, size, most));
      if (lines.every((own) => own !== undefined)) return { size, lines };
    }
  }
  return { size: 'small', lines: names.map((name) => linesOf(name, 3)) };
}
