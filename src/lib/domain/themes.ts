import type { GameId } from '../backend/types.gen';
import { blend } from './colour';
import { INFO } from './games';

/** The hand-picked colours of a theme in one brightness; `palette` works out the rest. */
interface Base { bg: string; accent: string; text: string; muted: string }
export interface Theme { id: string; name: string; dark: Base; light: Base }

/** The theme that changes with the game on screen. */
export const FOLLOW_GAME = 'game';

const theme = (id: string, name: string, dark: [string, string, string, string], light: [string, string, string, string]): Theme => {
  const base = ([bg, accent, text, muted]: [string, string, string, string]): Base => ({ bg, accent, text, muted });
  return { id, name, dark: base(dark), light: base(light) };
};

/** The three games' own looks first, then the colour themes. Each row: base, accent, text, quiet text. */
export const THEMES: readonly Theme[] = [
  theme('teyvat', 'Teyvat', ['#0c1020', '#e3cf9c', '#f1eee6', '#aeb2c4'], ['#dfe8f4', '#38568c', '#1a1c26', '#4d5162']),
  theme('astral', 'Astral', ['#0a0918', '#8ad7ff', '#eef1fa', '#a6aac6'], ['#e4e5f3', '#4a4fd1', '#1a1c26', '#4d5162']),
  theme('eridu', 'New Eridu', ['#121310', '#d6f633', '#f4f5ee', '#adb0a2'], ['#e9ebe0', '#4d6a00', '#1c1e17', '#50544a']),
  theme('default', 'Graphite', ['#0d1015', '#5aa2ff', '#e9edf2', '#a3acba'], ['#e6eaf0', '#1f5fd0', '#161b22', '#4a5462']),
  theme('ocean', 'Ocean', ['#091418', '#3dc6e8', '#e8f1f4', '#9fb1b8'], ['#dfecf1', '#0a6581', '#121e23', '#445962']),
  theme('forest', 'Forest', ['#0a1510', '#4fd08c', '#e9f3ee', '#a0b3a9'], ['#e0eee6', '#0f673a', '#122019', '#465a50']),
  theme('sunset', 'Sunset', ['#180e0a', '#ff8a57', '#f6ede9', '#c0aca3'], ['#f5e8e2', '#a83e0b', '#261712', '#645047']),
  theme('rose', 'Rose', ['#180b11', '#ff7fab', '#f7ebf0', '#c2a8b2'], ['#f5e4eb', '#a81f57', '#26131b', '#644c56']),
  theme('violet', 'Violet', ['#0f0b1a', '#a990ff', '#efecf8', '#b0a9c4'], ['#eae6f7', '#5a35c8', '#1b1628', '#544d68']),
  theme('mono', 'Mono', ['#101113', '#e4e8ee', '#eff0f2', '#abaeb4'], ['#e9eaec', '#1b2330', '#17191c', '#505358'])
];

/** Every colour of the interface: one CSS custom property each, `panel2` as `--panel-2`. */
export interface Palette {
  bg: string;
  /** Nearly opaque, so the backdrop shows through a little; `panel2` is the solid step above it (fields, hovered rows). */
  panel: string; panel2: string;
  /** Hairlines, and the outlines of things that can be clicked or typed in. */
  line: string; control: string;
  text: string; muted: string; accent: string; accentInk: string;
  /**
   * Meaning, not decoration: gold is 5★ and purple 4★ in every game and theme. Gold is at least as strong as `muted` on
   * `bg`, so it can stand on the bare backdrop; `accent` and `purple` cannot in every theme.
   */
  gold: string; purple: string; ok: string; err: string;
  /** Gold as a sign and a surface, which may shine: 3:1 is enough there. On a light look `gold` itself, for words, is bronze. */
  goldBright: string;
}

const MEANING = {
  dark: { gold: '#f2bd4b', goldBright: '#f2bd4b', purple: '#b48cf2', ok: '#55d39b', err: '#ff8585' },
  light: { gold: '#6f4900', goldBright: '#b57500', purple: '#6a3fc4', ok: '#0f6644', err: '#ab2222' }
};
/** How opaque a panel is, as the two hexadecimal digits CSS wants after a colour. */
const PANEL_ALPHA = 'eb';

/** The theme an id stands for. An id nobody knows (from a newer version, say) follows the game. */
export const themeFor = (id: string, game: GameId): Theme =>
  THEMES.find((t) => t.id === id) ?? THEMES.find((t) => t.id === INFO[game].themeId)!;

export function palette(themeId: string, dark: boolean, game: GameId): Palette {
  const { bg, accent, text, muted } = themeFor(themeId, game)[dark ? 'dark' : 'light'];
  const lifted = blend(bg, '#ffffff', dark ? 0.045 : 0.6);
  return {
    bg, accent, text, muted, panel: lifted + PANEL_ALPHA, panel2: blend(bg, dark ? text : '#ffffff', dark ? 0.1 : 0.85),
    line: blend(bg, text, 0.15), control: blend(bg, text, 0.5), accentInk: bg, ...MEANING[dark ? 'dark' : 'light']
  };
}
