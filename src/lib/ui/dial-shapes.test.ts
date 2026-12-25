import { expect, test } from 'vitest';
import { dialTicks } from '../domain/dial';
import { dialMarks, MARKS, tickShape } from './dial-shapes';

const rates = Array.from({ length: 90 }, (_, i) => (i < 73 ? 0.006 : Math.min(1, 0.006 + 0.06 * (i - 72))));
const drawn = (shape: string) => shape.match(/M/g)?.length ?? 0;

test('every pull is one tick, in the colour of what it is', () => {
  const marks = dialMarks('genshin', dialTicks(rates, 76, [3, 12]));
  expect(MARKS.map((mark) => [mark, drawn(marks[mark])])).toEqual([['rest', 0], ['soft', 14], ['lit', 71], ['lit soft', 3], ['lit four', 2]]);
  const none = dialMarks('zenless', dialTicks(rates, null));
  expect(MARKS.map((mark) => drawn(none[mark]))).toEqual([73, 17, 0, 0, 0]);
});

test('a pull stands where it is in the run, and the one of a 4★ reaches further in', () => {
  const marks = dialMarks('star_rail', dialTicks(rates, 5, [4]));
  expect(marks.lit).toBe([0, 1, 2, 4].map((i) => tickShape('star_rail', i, 90, rates[i])).join(''));
  expect(marks['lit four']).toBe(tickShape('star_rail', 3, 90, rates[3], true));
  const nearest = (shape: string) => Math.min(...[...shape.matchAll(/[ML](\S+) (-?[\d.]+)/g)].map(([, x, y]) => Math.hypot(+x, +y)));
  expect(nearest(marks['lit four'])).toBeLessThan(nearest(marks.lit) - 5);
});
