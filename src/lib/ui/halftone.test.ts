import { expect, test } from 'vitest';
import { dotsOf } from './halftone';

const print = (dark: boolean, ...pixels: number[][]) => dotsOf(new Uint8ClampedArray(pixels.flat()), Math.sqrt(pixels.length), dark);
const WHITE = [255, 255, 255, 255], BLACK = [0, 0, 0, 255], GOLD = [200, 160, 40, 255], NOTHING = [200, 160, 40, 0];

test('light makes the large dots on a dark page, and shadow on a light one', () => {
  const [bright, , , shade] = print(true, WHITE, GOLD, GOLD, BLACK), [paper, , , ink] = print(false, WHITE, GOLD, GOLD, BLACK);
  expect(bright.r).toBeGreaterThan(shade.r);
  expect(ink.r).toBeGreaterThan(paper.r);
  // Never so large that a picture becomes one patch of colour.
  expect(bright.r).toBeLessThan(0.6);
});

test('where the picture is empty there is no dot, and at its soft edge a smaller one', () => {
  expect(print(true, NOTHING, NOTHING, GOLD, NOTHING)).toHaveLength(1);
  const [full, half] = print(true, GOLD, [200, 160, 40, 128], NOTHING, NOTHING);
  expect(half.r).toBeCloseTo(full.r / 2, 1);
});

test('a dot has the colour of its place, and on a dark page a shadow is lifted off it', () => {
  expect(print(true, GOLD)[0].color).toBe('rgb(200 160 40)');
  expect(print(true, [10, 20, 45, 255])[0].color).toBe('rgb(27 53 120)');
  expect(print(false, [10, 20, 45, 255])[0].color).toBe('rgb(10 20 45)');
});

test('every second row stands between the dots of the one above it', () => {
  const [first, , below] = print(true, GOLD, GOLD, GOLD, GOLD);
  expect([first.x, first.y, below.x, below.y]).toEqual([0.25, 0.5, 0.75, 1.5]);
});
