import { expect, test } from 'vitest';
import { dialTicks } from '../domain/dial';
import { dialMarks, MARKS, tickShape } from './dial-shapes';

const rates = Array.from({ length: 90 }, (_, i) => (i < 73 ? 0.006 : Math.min(1, 0.006 + 0.06 * (i - 72))));
const drawn = (shape: string) => shape.match(/M/g)?.length ?? 0;

test('every pull is one tick, in the colour of what it is', () => {
  const marks = (pity: number | null, saved = 0) => { const all = dialMarks('genshin', dialTicks(rates, pity, { fours: [3, 12], saved })); return MARKS.map((mark) => `${mark} ${drawn(all[mark])}`).join(', '); };
  expect(marks(76)).toBe('rest 0, soft 14, near 0, near soft 0, lit 71, lit soft 3, lit four 2');
  expect(marks(70, 10)).toBe('rest 0, soft 10, near 3, near soft 7, lit 68, lit soft 0, lit four 2');
  expect(marks(null, 10)).toBe('rest 73, soft 17, near 0, near soft 0, lit 0, lit soft 0, lit four 0');
});

test('a pull stands where it is in the run, and the one of a 4★ reaches further in', () => {
  const marks = dialMarks('star_rail', dialTicks(rates, 5, { fours: [4] }));
  expect(marks.lit).toBe([0, 1, 2, 4].map((i) => tickShape('star_rail', i, 90, rates[i])).join(''));
  expect(marks['lit four']).toBe(tickShape('star_rail', 3, 90, rates[3], true));
  const nearest = (shape: string) => Math.min(...[...shape.matchAll(/[ML](\S+) (-?[\d.]+)/g)].map(([, x, y]) => Math.hypot(+x, +y)));
  expect(nearest(marks['lit four'])).toBeLessThan(nearest(marks.lit) - 5);
});
