import { expect, test } from 'vitest';
import { fold, matcher } from './search';

const finds = (query: string, name: string) => matcher(query)(fold(name));

test('accents, case and punctuation do not matter', () => {
  expect(finds('LIONS roar', 'Lion’s Roar')).toBe(true);
  expect(finds("lion's", 'Lion’s Roar')).toBe(true);
  expect(finds('desiree', 'Désirée')).toBe(true);
  expect(finds('imbibitor dan', 'Dan Heng • Imbibitor Lunae')).toBe(true);
  expect(finds('жан', 'Жан')).toBe(true);
});

test('every word has to occur', () => {
  expect(finds('dan sunday', 'Dan Heng • Imbibitor Lunae')).toBe(false);
  expect(finds('  ', 'Anything')).toBe(true);
});
