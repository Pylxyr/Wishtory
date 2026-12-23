import { MediaQuery } from 'svelte/reactivity';
import { palette, type Palette } from '../domain/themes';
import { motionOn } from '../motion/preference';
import { prefs } from './prefs.svelte';
import { session } from './session.svelte';

const systemDark = new MediaQuery('(prefers-color-scheme: dark)', true);

/** The colours in use, worked out from the theme, the brightness and the game on screen. */
class Theme {
  dark = $derived(prefs.mode === 'system' ? systemDark.current : prefs.mode === 'dark');
  colours = $derived<Palette>(palette(prefs.themeId, this.dark, session.game));

  /** Hands the look to the style sheets: colours as custom properties, the rest as `data-` attributes on the root. */
  paint(): void {
    const root = document.documentElement;
    for (const [name, value] of Object.entries(this.colours)) root.style.setProperty(`--${name.replace(/[A-Z]|\d/g, (c) => `-${c.toLowerCase()}`)}`, value);
    root.dataset.game = session.game;
    root.dataset.mode = this.dark ? 'dark' : 'light';
    root.dataset.motion = motionOn() ? 'on' : 'off';
  }
}
export const theme = new Theme();
