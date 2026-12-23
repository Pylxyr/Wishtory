import type { Attachment } from 'svelte/attachments';

const places = new Map<string, number>();

/**
 * Brings a scrolling element back to where it was left: `{@attach rememberScroll('history|' + uid)}`. The key names
 * what is being scrolled. Places last until the window closes.
 */
export const rememberScroll = (key: string): Attachment<HTMLElement> => (node) => {
  node.scrollTop = places.get(key) ?? 0;
  const save = () => places.set(key, node.scrollTop);
  node.addEventListener('scroll', save, { passive: true });
  return () => node.removeEventListener('scroll', save);
};
