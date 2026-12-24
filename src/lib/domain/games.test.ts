import { expect, test } from 'vitest';
import { copyLabel, GAMES, INFO, rankLabel } from './games';

test('each game speaks its own words', () => {
  expect(GAMES.map((g) => INFO[g].wish)).toEqual(['Wish', 'Warp', 'Signal Search']);
  expect(GAMES.map((g) => rankLabel(g, 5))).toEqual(['5★', '5★', 'S-Rank']);
  expect(GAMES.map((g) => rankLabel(g, 4))).toEqual(['4★', '4★', 'A-Rank']);
  expect(GAMES.map((g) => copyLabel(g, 'character', 3)?.name)).toEqual(['Constellation 2', 'Eidolon 2', 'Mindscape 2']);
});

test('copies become the level they are worth, and what is left over', () => {
  expect(copyLabel('genshin', 'character', 1)).toEqual({ short: 'C0', name: 'Constellation 0', level: 0, most: 6, spare: 0 });
  expect(copyLabel('star_rail', 'character', 9)).toEqual({ short: 'E6', name: 'Eidolon 6', level: 6, most: 6, spare: 2 });
  expect(copyLabel('star_rail', 'weapon', 1)).toEqual({ short: 'S1', name: 'Superimposition 1', level: 1, most: 5, spare: 0 });
  expect(copyLabel('genshin', 'weapon', 6)).toEqual({ short: 'R5', name: 'Refinement 5', level: 5, most: 5, spare: 1 });
  expect(copyLabel('zenless', 'bangboo', 4)).toBeNull();
});

test('a W-Engine has Overclock and no letter: one copy is the first of five', () => {
  expect(copyLabel('zenless', 'weapon', 1)).toEqual({ short: 'Overclock 1', name: 'Overclock 1', level: 1, most: 5, spare: 0 });
  expect(copyLabel('zenless', 'weapon', 7)).toMatchObject({ name: 'Overclock 5', spare: 2 });
});
