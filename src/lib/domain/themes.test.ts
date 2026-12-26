import { describe, expect, test } from 'vitest';
import { blend, contrast } from './colour';
import { GAMES } from './games';
import { FOLLOW_GAME, palette, themeFor, THEMES } from './themes';

const solid = (colour: string) => colour.slice(0, 7);
/** What is seen when a panel lies over a backdrop of this colour. */
const over = (panel: string, behind: string) => blend(behind, solid(panel), parseInt(panel.slice(7), 16) / 255);

describe('every theme is readable', () => {
  for (const theme of THEMES) for (const dark of [true, false]) {
    test(`${theme.name}, ${dark ? 'dark' : 'light'}`, () => {
      const c = palette(theme.id, dark, 'genshin');
      // The worst a dimmed backdrop can put behind a panel: a bright patch in the dark, a dark patch in the light.
      const surfaces = { bg: c.bg, panel: over(c.panel, c.bg), 'panel over a bright patch': over(c.panel, dark ? '#8fa0d0' : '#707a88'), 'panel-2': c.panel2 };
      for (const [name, surface] of Object.entries(surfaces)) for (const ink of ['text', 'muted', 'accent', 'gold', 'purple', 'ok', 'err'] as const)
        expect(contrast(c[ink], surface), `${ink} on ${name}`).toBeGreaterThanOrEqual(4.5);
      // The live backdrop leaves room for the faintest text that stands straight on it, which is muted.
      expect(contrast(c.gold, c.bg), 'gold on the bare backdrop, beside muted').toBeGreaterThanOrEqual(contrast(c.muted, c.bg));
      expect(contrast(c.accentInk, c.accent), 'the label of a filled button').toBeGreaterThanOrEqual(4.5);
      expect(contrast(c.accentInk, blend(c.accent, c.text, 0.1)), 'and under the pointer').toBeGreaterThanOrEqual(4.5);
      expect(contrast(c.accent, blend(over(c.panel, c.bg), c.text, 0.08)), 'a link in a row under the pointer').toBeGreaterThanOrEqual(4.5);
      expect(contrast(c.control, over(c.panel, c.bg)), 'the outline of a field').toBeGreaterThanOrEqual(3);
      // Gold as a sign (the ticks of a dial, the frame of a 5★) must be seen; only words need the darker one.
      for (const [name, surface] of Object.entries(surfaces).filter(([name]) => name !== 'panel over a bright patch'))
        expect(contrast(c.goldBright, surface), `the gold of signs on ${name}`).toBeGreaterThanOrEqual(3);
      expect(contrast(c.goldBright, '#000000'), 'and shines: no darker than it has to be').toBeGreaterThanOrEqual(5);
    });
  }
});

/** Where a colour lies on the wheel, in degrees. */
function hue(colour: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(colour.slice(i, i + 2), 16)), most = Math.max(r, g, b), range = most - Math.min(r, g, b);
  return range && 60 * (most === r ? ((g - b) / range + 6) % 6 : most === g ? (b - r) / range + 2 : (r - g) / range + 4);
}

test('an accent is purple only where the owner chose it, in the themes of 0.8', () => {
  const purple = THEMES.flatMap((t) => [t.dark.accent, t.light.accent].filter((c) => hue(c) >= 235 && hue(c) <= 300).map((c) => `${t.name} ${c}`));
  expect(purple).toEqual(['Astral #4a4fd1', 'Violet #a990ff', 'Violet #5a35c8']);
});

test('"Follow the game" is that game\'s own theme', () => {
  expect(GAMES.map((g) => themeFor(FOLLOW_GAME, g).id)).toEqual(['teyvat', 'astral', 'eridu']);
});

test('an unknown theme follows the game instead of failing', () => {
  expect(themeFor('from-a-newer-version', 'zenless').id).toBe('eridu');
});
