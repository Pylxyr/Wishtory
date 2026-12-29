import type { TransitionConfig } from 'svelte/transition';

/** Said to what Svelte takes away, with the click and before anybody sees it: whoever has focus in there hands it on now. */
export const LEAVES = 'leaves';

/** The longest of the times a style names: `100ms, 0.2s`. */
export const milliseconds = (times: string): number => Math.max(...times.split(',').map((time) => parseFloat(time) * (time.trim().endsWith('ms') ? 1 : 1000)));

/**
 * For what opens and closes and stands in an `{#if}` or an `{#each}`: `<div class="opens" transition:opens>`. The styles in
 * `styles/opens.css` move it, and this only keeps it in the window until they have let it go. For everybody but the eye it is gone
 * at once: Svelte makes it `inert`, and what it shows stays as it was. Opened again meanwhile, it is the same one and turns round.
 */
export const opens = (node: HTMLElement) => (now?: { direction: 'in' | 'out' }): TransitionConfig => {
  if (now?.direction !== 'out') {
    node.ariaHidden = null;
    return { duration: 0 };
  }
  node.dispatchEvent(new Event(LEAVES));
  node.ariaHidden = 'true';
  return { duration: milliseconds(getComputedStyle(node).transitionDuration) };
};

/** Closes a popover that is open, with the click. */
export const shut = (popover: HTMLElement): void => { if (popover.matches(':popover-open')) popover.hidePopover(); };
