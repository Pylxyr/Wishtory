import { innerHeight, innerWidth } from 'svelte/reactivity/window';

/**
 * How many pixels one `rem` is at the moment: 16 up to a 1080p window, more in a larger one (`styles/base.css`). Only for
 * what has to be worked out in pixels, such as a scroll position; everything else says `rem` in CSS and needs no code.
 * What reads it runs again when the window's size changes it.
 */
export const rem = {
  get px(): number {
    void innerWidth.current; void innerHeight.current;
    return parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
  }
};
