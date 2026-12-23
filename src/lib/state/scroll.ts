import type { Attachment } from 'svelte/attachments';
import { rem } from './rem';

/** In rem, so that a place is the same one after the window moved to a screen on which everything is larger. */
const places = new Map<string, number>();

/**
 * Brings a scrolling element back to where it was left: `{@attach rememberScroll('history|' + uid)}`. The key names
 * what is being scrolled. Places last until the window closes. It runs again, and so keeps the place, whenever a rem changes.
 */
export const rememberScroll = (key: string): Attachment<HTMLElement> => (node) => {
  const px = rem.px;
  node.scrollTop = (places.get(key) ?? 0) * px;
  const save = () => {
    // Where the browser rounded a place to whole pixels, it stays as it was: many small resizes would add up to a drift.
    if (Math.abs(node.scrollTop - (places.get(key) ?? 0) * px) >= 1) places.set(key, node.scrollTop / px);
  };
  node.addEventListener('scroll', save, { passive: true });
  return () => node.removeEventListener('scroll', save);
};
