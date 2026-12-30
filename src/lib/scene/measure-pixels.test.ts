import { describe, expect, it } from 'vitest';
import { toLch } from './color';
import { measurePixels, opaqueBox } from './measure-pixels';
import type { RGB } from './types';

type Paint = (x: number, y: number) => [number, number, number, number];
/** A picture from a function of its own pixel positions; values 0..1. */
function picture(w: number, h: number, paint: Paint) {
  const d = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++)
      d.set(
        paint(x, y).map((v) => Math.round(v * 255)),
        (y * w + x) * 4
      );
  return d;
}
const NONE: [number, number, number, number] = [0, 0, 0, 0];
const hue = (c: RGB) => ((toLch(c)[2] * 180) / Math.PI + 360) % 360;
const apart = (a: number, b: number) => Math.min(Math.abs(a - b), 360 - Math.abs(a - b));

describe('opaque box', () => {
  const box = (w: number, h: number, inside: (x: number, y: number) => number) =>
    opaqueBox(
      Float32Array.from({ length: w * h }, (_, i) => inside(i % w, Math.floor(i / w))),
      w,
      h
    );

  it('is the part with something in it, as shares of the picture', () => {
    expect(box(100, 50, (x, y) => (x >= 20 && x < 70 && y >= 10 && y < 45 ? 1 : 0))).toEqual({ x0: 0.2, y0: 0.2, x1: 0.7, y1: 0.9 });
  });
  it('covers a picture without holes completely', () => {
    expect(box(30, 40, () => 1)).toEqual({ x0: 0, y0: 0, x1: 1, y1: 1 });
  });
  it('passes over single stray pixels and near-invisible haze', () => {
    const b = box(100, 100, (x, y) =>
      x >= 40 && x < 60 && y >= 40 && y < 60 ? 1 : (x === 3 && y === 90) || (x === 97 && y === 2) ? 1 : 0.1
    );
    expect(b).toEqual({ x0: 0.4, y0: 0.4, x1: 0.6, y1: 0.6 });
  });
  it('goes on to the end of a tip that gets thinner than that', () => {
    const blade = (x: number, y: number) => (y >= 10 && y < 60 && x >= 48 && x < 52) || (x === 50 && y >= 60 && y < 70) || (x === 50 && y === 90) ? 1 : 0;
    expect(box(100, 100, blade)).toEqual({ x0: 0.48, y0: 0.1, x1: 0.52, y1: 0.7 });
  });
  it('still finds something one pixel wide', () => {
    expect(box(50, 50, (x, y) => (x === 25 && y === 25 ? 1 : 0))).toEqual({ x0: 0.5, y0: 0.5, x1: 0.52, y1: 0.52 });
  });
  it('is null for an empty picture', () => {
    expect(box(20, 20, () => 0)).toBeNull();
  });
});

describe('main colours', () => {
  it('finds two flat colours, the stronger first', () => {
    const a = measurePixels(
      picture(60, 60, (x) => (x < 40 ? [0.1, 0.3, 0.9, 1] : [0.9, 0.2, 0.15, 1])),
      60,
      60
    )!;
    expect(apart(hue(a.hues[0]), hue([0.1, 0.3, 0.9]))).toBeLessThan(4);
    expect(apart(hue(a.hues[1]), hue([0.9, 0.2, 0.15]))).toBeLessThan(4);
  });
  it('prefers a small vivid colour to large grey, white and black areas', () => {
    const a = measurePixels(
      picture(80, 80, (x, y) =>
        y < 30 ? [0.95, 0.95, 0.95, 1] : y < 55 ? [0.05, 0.05, 0.06, 1] : x < 70 ? [0.5, 0.5, 0.5, 1] : [0.1, 0.7, 0.5, 1]
      ),
      80,
      80
    )!;
    expect(apart(hue(a.hues[0]), hue([0.1, 0.7, 0.5]))).toBeLessThan(6);
  });
  it('does not take skin for the main colour', () => {
    const a = measurePixels(
      picture(60, 60, (x) => (x < 40 ? [0.98, 0.86, 0.78, 1] : [0.3, 0.2, 0.7, 1])),
      60,
      60
    )!;
    expect(apart(hue(a.hues[0]), hue([0.3, 0.2, 0.7]))).toBeLessThan(6);
  });
  it('ignores what cannot be seen', () => {
    const a = measurePixels(
      picture(60, 60, (x) => (x < 30 ? [0.1, 0.3, 0.9, 1] : [1, 0, 0, 0.3])),
      60,
      60
    )!;
    for (const h of a.hues) expect(apart(hue(h), hue([0.1, 0.3, 0.9]))).toBeLessThan(8);
  });
  it('joins shades around a full turn of the hue circle', () => {
    const a = measurePixels(
      picture(60, 60, (x) => (x % 2 ? [0.85, 0.1, 0.32, 1] : [0.85, 0.1, 0.26, 1])),
      60,
      60
    )!;
    expect(apart(hue(a.hues[0]), hue([0.85, 0.1, 0.29]))).toBeLessThan(6);
  });
  it('gives a neutral pair for a picture without colour', () => {
    const a = measurePixels(
      picture(40, 40, (x) => [x / 40, x / 40, x / 40, 1]),
      40,
      40
    )!;
    for (const h of a.hues) expect(toLch(h)[1]).toBeLessThan(0.01);
  });
  it('always answers with colours in range', () => {
    let s = 7;
    const r = () => (s = (s * 16807) % 2147483647) / 2147483647;
    const a = measurePixels(
      picture(50, 50, () => [r(), r(), r(), r()]),
      50,
      50
    )!;
    for (const v of a.hues.flat()) {
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThanOrEqual(1);
    }
  });
  it('is null for an empty picture', () => {
    expect(
      measurePixels(
        picture(20, 20, () => NONE),
        20,
        20
      )
    ).toBeNull();
  });
});

describe('painting or cutout', () => {
  const figure: Paint = (x, y) => (Math.hypot((x - 64) / 22, (y - 64) / 56) < 1 && (x + y) % 9 > 2 ? [0.3, 0.4, 0.8, 1] : NONE);
  it('a figure with a clean outline is a cutout', () => {
    expect(measurePixels(picture(128, 128, figure), 128, 128)!.kind).toBe('cutout');
  });
  it('a full picture is a painting', () => {
    expect(
      measurePixels(
        picture(128, 64, (x) => [x / 128, 0.4, 0.5, 1]),
        128,
        64
      )!.kind
    ).toBe('painting');
  });
  it('scenery that fades out softly is a painting', () => {
    const soft: Paint = (x, y) => [0.4, 0.5, 0.7, Math.max(0, Math.min(1, 1.6 - Math.hypot(x - 64, y - 64) / 34))];
    expect(measurePixels(picture(128, 128, soft), 128, 128)!.kind).toBe('painting');
  });
});
