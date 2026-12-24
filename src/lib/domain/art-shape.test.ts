import { expect, test } from 'vitest';
import { artUrls, type Pictured } from './art';
import { artShape } from './art-shape';

const item = (game: string, id: string, kind: string, rarity = 5, paimon_key: string | null = null): Pictured => ({ game, id, kind, rarity, paimon_key });
const shapes = (i: Pictured) => artUrls(i).map(artShape);

test('the best picture of each item is large, and what steps in for it is known to be small', () => {
  expect(shapes(item('hk4e', '10000089', 'character', 5, 'furina'))).toEqual(['painting', 'painting', 'small', 'small']);
  expect(shapes(item('hkrpg', '1306', 'character'))).toEqual(['painting', 'small']);
  expect(shapes(item('nap', '1091', 'character'))).toEqual(['figure', 'small']);
  expect(shapes(item('hk4e', '15502', 'weapon', 5, 'amos_bow'))).toEqual(['thing', 'small', 'small']);
  expect(shapes(item('hkrpg', '23001', 'light_cone'))).toEqual(['thing']);
  expect(shapes(item('nap', '14109', 'weapon'))).toEqual(['small']); // a W-Engine exists as an icon only
});
