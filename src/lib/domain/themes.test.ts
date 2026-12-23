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
      expect(contrast(c.control, over(c.panel, c.bg)), 'the outline of a field').toBeGreaterThanOrEqual(3);
    });
  }
});

test('"Follow the game" is that game\'s own theme', () => {
  expect(GAMES.map((g) => themeFor(FOLLOW_GAME, g).id)).toEqual(['teyvat', 'astral', 'eridu']);
});

test('an unknown theme follows the game instead of failing', () => {
  expect(themeFor('from-a-newer-version', 'zenless').id).toBe('eridu');
});
