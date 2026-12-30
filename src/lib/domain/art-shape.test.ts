import { expect, test } from 'vitest';
import { artUrls, iconUrls, type Pictured } from './art';
import { artShape, isRound, isWhole } from './art-shape';

const item = (game: string, id: string, kind: string, paimon_key: string | null = null): Pictured => ({ game, id, name: '', kind, rarity: 5, paimon_key });
const shapes = (i: Pictured) => artUrls(i).map(artShape);

test('the best picture of each item is large, and what steps in for it is known to be small', () => {
  expect(shapes(item('hk4e', '10000089', 'character', 'furina'))).toEqual(['painting', 'painting', 'small', 'small']);
  expect(shapes(item('hkrpg', '1306', 'character'))).toEqual(['painting', 'small']);
  expect(shapes(item('nap', '1091', 'character'))).toEqual(['figure', 'small', 'small']);
  expect(shapes(item('hk4e', '15502', 'weapon', 'amos_bow'))).toEqual(['thing', 'small', 'small']);
  expect(shapes(item('hkrpg', '23001', 'light_cone'))).toEqual(['thing']);
  expect(shapes(item('nap', '14109', 'weapon'))).toEqual(['thing', 'small']);
  expect(shapes(item('nap', '54001', 'bangboo'))).toEqual(['thing']);
});

test('the portraits of two games are round pictures, and nothing else is', () => {
  const round = (i: Pictured) => iconUrls(i).map(isRound);
  expect(round(item('hkrpg', '1306', 'character'))).toEqual([true]);
  expect(round(item('nap', '1091', 'character'))).toEqual([false, true]); // the wiki's has the game's own frame
  expect(round(item('hk4e', '10000089', 'character', 'furina'))).toEqual([false, false]);
  expect(round(item('hkrpg', '23001', 'light_cone'))).toEqual([false]);
  expect(round(item('nap', '14109', 'weapon'))).toEqual([false, false]);
});

test('only a Bangboo is a figure that a square place has to show whole', () => {
  const whole = (i: Pictured) => iconUrls(i).map(isWhole);
  expect(whole(item('nap', '54001', 'bangboo'))).toEqual([true]);
  expect([...whole(item('nap', '14109', 'weapon')), ...whole(item('nap', '1091', 'character'))]).not.toContain(true);
  expect(whole(item('hkrpg', '23001', 'light_cone'))).toEqual([false]);
});
