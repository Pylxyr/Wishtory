import { describe, expect, it } from 'vitest';
import { contrast, hex, luminance } from './color';
import { GOLD, THEMES } from './demo/themes';
import { Director } from './director';
import { paintPixels } from './still';
import { softPicture } from './still-fields';
import type { Look, RGB, SceneGame } from './types';

const GAMES: SceneGame[] = ['genshin', 'star_rail', 'zenless'];
const ART: (RGB[] | null)[] = [
  null,
  [
    [0.18, 0.45, 0.88],
    [0.51, 0.35, 0.8]
  ],
  [
    [1, 1, 0],
    [1, 1, 1]
  ],
  [
    [1, 0, 0],
    [0, 1, 1]
  ],
  [
    [0, 0, 0],
    [0, 0, 1]
  ],
  [
    [0, 1, 0],
    [1, 0, 1]
  ]
];
const W = 256,
  H = 160;

function look(game: SceneGame, day: boolean, hues: RGB[] | null, heat: number): Look {
  const { bg, accent, muted } = THEMES[game],
    d = day ? 1 : 0;
  return {
    game,
    day,
    hues,
    heat,
    dim: 0,
    motion: false,
    bg: hex(bg[d])!,
    accent: hex(accent[d])!,
    ink: [hex(muted[d])!, hex(GOLD[d])!]
  };
}
function frame(l: Look, aspect = W / H, height = 800) {
  const director = new Director();
  director.kind = { game: l.game, day: l.day };
  director.setLook(l, true);
  return director.frame(aspect, height);
}

describe.each(GAMES)('the still picture of %s', (game) => {
  it.each([
    ['dark', false],
    ['light', true]
  ])('keeps quiet and gold text readable on every pixel, %s', (_, day) => {
    const px = new Uint8ClampedArray(W * H * 4);
    let worst = Infinity;
    for (const hues of ART)
      for (const heat of [0, 0.5, 1]) {
        const l = look(game, day, hues, heat);
        paintPixels(frame(l), px, W, H, 1.2);
        let least = 1,
          most = 0;
        for (let i = 0; i < px.length; i += 4) {
          const y = luminance([px[i] / 255, px[i + 1] / 255, px[i + 2] / 255]);
          if (y < least) least = y;
          if (y > most) most = y;
        }
        for (const ink of l.ink) {
          const y = luminance(ink);
          worst = Math.min(worst, day ? (least + 0.05) / (y + 0.05) : (y + 0.05) / (most + 0.05));
        }
      }
    expect(worst).toBeGreaterThan(4.5);
  });

  it('is a picture at every shape of window, with nothing undefined in it', () => {
    for (const day of [false, true])
      for (const [w, h] of [
        [64, 18],
        [40, 40],
        [27, 48]
      ]) {
        const soft = softPicture(frame(look(game, day, null, 0.4), w / h), w, h);
        expect(soft.every(Number.isFinite)).toBe(true);
        expect(new Set(soft).size).toBeGreaterThan(w * h);
      }
  });

  it('turns to gold as pity nears', () => {
    for (const day of [false, true]) {
      const warmth = (heat: number) => {
        const px = new Uint8ClampedArray(W * H * 4);
        paintPixels(frame(look(game, day, ART[1], heat)), px, W, H, 1.2);
        let sum = 0;
        for (let i = 0; i < px.length; i += 4) if (px[i] > px[i + 2] + 24 && px[i + 1] > px[i + 2]) sum++;
        return sum / (W * H);
      };
      const cold = warmth(0),
        half = warmth(0.5),
        hot = warmth(1);
      expect(hot).toBeGreaterThan(half);
      expect(hot - cold).toBeGreaterThan(0.06);
    }
  });
});

it('the gold the demo writes with is as dark as the quiet text by day, so that it costs the scene nothing', () => {
  const white: RGB = [1, 1, 1];
  for (const game of GAMES) expect(contrast(hex(GOLD[1])!, white)).toBeGreaterThanOrEqual(contrast(hex(THEMES[game].muted[1])!, white));
});

it.each(['genshin', 'star_rail'] as SceneGame[])('gold at night is amber, never olive, in %s', (game) => {
  const px = new Uint8ClampedArray(W * H * 4),
    greens: number[] = [];
  paintPixels(frame(look(game, false, ART[1], 1)), px, W, H, 1.2);
  // Green against red in every glowing pixel without blue. From about .55 on, a colour this dark is read as olive.
  for (let i = 0; i < px.length; i += 4) if (px[i] > 70 && px[i + 2] < px[i] * 0.3) greens.push(px[i + 1] / px[i]);
  expect(greens.length).toBeGreaterThan(W * H * 0.001);
  expect(greens.sort((a, b) => a - b)[Math.floor(greens.length * 0.98)]).toBeLessThan(0.55);
});
