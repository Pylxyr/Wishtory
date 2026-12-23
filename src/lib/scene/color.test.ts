import { describe, expect, it } from 'vitest';
import {
  atLuminance,
  brightnessLimit,
  contrast,
  fromLab,
  fromLch,
  hex,
  inkOf,
  lights,
  luminance,
  toLab,
  toLch
} from './color';
import type { RGB, SceneGame } from './types';

const GAMES: SceneGame[] = ['genshin', 'star_rail', 'zenless'];
const BG: Record<SceneGame, [string, string]> = {
  genshin: ['#0C1020', '#DFE8F4'],
  star_rail: ['#0A0918', '#E4E5F3'],
  zenless: ['#121310', '#E9EBE0']
};
/** Quiet and gold text, dark and light. */
const INK: Record<SceneGame, [string[], string[]]> = {
  genshin: [['#AEB2C4', '#F2BD4B'], ['#4D5162', '#704A00']],
  star_rail: [['#A6AAC6', '#F2BD4B'], ['#4D5162', '#704A00']],
  zenless: [['#ADB0A2', '#F2BD4B'], ['#50544A', '#704A00']]
};
const inksOf = (game: SceneGame, day: boolean) => INK[game][day ? 1 : 0].map((c) => hex(c)!);
const EXTREME: RGB[] = [
  [1, 0, 0],
  [1, 1, 0],
  [1, 1, 1],
  [0, 0, 1],
  [0, 1, 0],
  [0, 0, 0],
  [1, 0, 1],
  [0, 1, 1]
];

describe('colours', () => {
  it('go to OKLab and back', () => {
    for (const c of [...EXTREME, [0.2, 0.5, 0.7] as RGB]) fromLab(toLab(c)).forEach((v, i) => expect(v).toBeCloseTo(c[i], 3));
  });
  it('knows the contrast of black and white', () => {
    expect(contrast([0, 0, 0], [1, 1, 1])).toBeCloseTo(21, 5);
  });
  it('gives up colourfulness, not hue, when the screen cannot show a colour', () => {
    const [L, , h] = toLch(fromLch(0.6, 0.9, 2.5));
    expect(L).toBeCloseTo(0.6, 2);
    expect(h).toBeCloseTo(2.5, 1);
  });
  it('hits a wanted luminance from above and below', () => {
    for (const c of EXTREME) for (const y of [0.03, 0.2, 0.6]) expect(luminance(atLuminance(c, y))).toBeCloseTo(y, 3);
  });
  it('reads hex colours and refuses anything else', () => {
    expect(hex('#fff')).toEqual([1, 1, 1]);
    expect(hex('#0C1020')?.map((v) => Math.round(v * 255))).toEqual([12, 16, 32]);
    expect(hex('red')).toBeNull();
  });
});

describe('brightness limit', () => {
  it('keeps the faintest text at 4.5:1 or better', () => {
    for (const game of GAMES)
      for (const day of [false, true]) {
        const inks = inksOf(game, day),
          limit = brightnessLimit(inks, hex(BG[game][day ? 1 : 0])!, day);
        for (const y of inks.map(luminance))
          expect((Math.max(y, limit) + 0.05) / (Math.min(y, limit) + 0.05)).toBeGreaterThan(4.6);
      }
  });
  it('follows the strictest of several text colours, in whatever order they come', () => {
    const bg = hex('#FFFFFF')!,
      quiet = hex('#4D5162')!,
      gold = hex('#8A5A00')!;
    expect(brightnessLimit([quiet, gold], bg, true)).toBe(brightnessLimit([gold], bg, true));
    expect(brightnessLimit([gold, quiet], bg, true)).toBe(brightnessLimit([gold], bg, true));
    expect(brightnessLimit([gold], bg, true)).toBeGreaterThan(brightnessLimit([quiet], bg, true));
    const night = hex('#000000')!,
      pale = hex('#EEEEEE')!;
    expect(brightnessLimit([pale, quiet], night, false)).toBe(brightnessLimit([quiet], night, false));
  });
  it('keeps every flat ink inside it, whatever the art', () => {
    for (const game of GAMES)
      for (const day of [false, true])
        for (const a of EXTREME)
          for (const b of EXTREME) {
            const bg = hex(BG[game][day ? 1 : 0])!,
              inks = inksOf(game, day),
              limit = brightnessLimit(inks, bg, day);
            const l = lights([a, b], bg, [0.5, 0.6, 0.9], day);
            for (const c of [l.a, l.b])
              for (const s of [0.4, 1])
                for (const ink of inks) expect(contrast(inkOf(c, limit, day, s), ink)).toBeGreaterThan(4.5);
          }
  });
});

describe('lights', () => {
  const bg = hex('#0C1020')!,
    accent = hex('#E3CF9C')!;
  it('come from the art when there is some, else from the theme', () => {
    expect(lights(null, bg, accent, false)).toEqual(lights([], bg, accent, false));
    expect(
      lights(
        [
          [1, 0, 0],
          [0, 0, 1]
        ],
        bg,
        accent,
        false
      )
    ).not.toEqual(lights(null, bg, accent, false));
  });
  it('make a second one from a single colour', () => {
    const { a, b } = lights([[0.1, 0.3, 0.9]], bg, accent, false);
    expect(a).not.toEqual(b);
  });
  it('shade yellow to amber at night, where it would turn olive', () => {
    const [, , h] = toLch(lights([[1, 1, 0]], bg, accent, false).a);
    expect((h * 180) / Math.PI).toBeLessThan(80);
  });
  it('take broken input as no input', () => {
    expect(lights([[NaN, 0, 0]] as RGB[], bg, accent, false)).toEqual(lights(null, bg, accent, false));
  });
});
