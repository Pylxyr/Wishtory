import { expect, test } from 'vitest';
import { lastUpTo } from './rising';

test('finds the heading above a row', () => {
  expect([-1, 0, 4, 5, 99].map((v) => lastUpTo([0, 5, 9], v))).toEqual([-1, 0, 0, 1, 2]);
  expect(lastUpTo([], 3)).toBe(-1);
});
