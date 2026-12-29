import type { Attachment } from 'svelte/attachments';
import { rem } from './rem';

/** What was scrolled here before. Something new stands at its top by itself, and to say so would make the browser lay out the whole page now. */
const scrolled = new WeakSet<HTMLElement>();
/** In rem, so that a place is the same one after the window moved to a screen on which everything is larger. */
const places = new Map<string, number>();

/**
 * Brings a scrolling element back to where it was left: `{@attach rememberScroll('history|' + uid)}`. The key names
 * what is being scrolled. Places last until the window closes. It runs again, and so keeps the place, whenever a rem changes.
 * Content that arrives later is waited for, until somebody does something else first.
 */
export const rememberScroll = (key: string): Attachment<HTMLElement> => (node) => {
  const px = rem.px, place = (places.get(key) ?? 0) * px;
  /** Where this has put it so far, while the content is still too short; null once the place was reached or given up. */
  let put: number | null = null;
  const watching = new AbortController();

  function restore() {
    node.scrollTop = place;
    put = node.scrollTop;
    if (place - put < 1) finish();
  }
  function finish() {
    put = null;
    watching.abort();
  }
  function waitForContent() {
    const grown = new ResizeObserver(() => { if (put !== null) restore(); });
    const watch = () => { for (const child of node.children) grown.observe(child); };
    const added = new MutationObserver(watch);
    watch();
    added.observe(node, { childList: true });
    const { signal } = watching;
    signal.addEventListener('abort', () => { grown.disconnect(); added.disconnect(); });
    for (const act of ['pointerdown', 'wheel', 'keydown'] as const) addEventListener(act, finish, { capture: true, passive: true, signal });
  }
  function save() {
    const at = node.scrollTop;
    if (put !== null) {
      // Not moved, or only because the content became shorter: that says nothing about where somebody wants to be.
      if (Math.abs(at - put) < 1 || at >= node.scrollHeight - node.clientHeight - 1) { put = at; return; }
      finish();
    }
    // Where the browser rounded a place to whole pixels, it stays as it was: many small resizes would add up to a drift.
    if (Math.abs(at - (places.get(key) ?? 0) * px) >= 1) places.set(key, at / px);
  }

  if (place || scrolled.has(node)) restore();
  scrolled.add(node);
  if (put !== null) waitForContent();
  node.addEventListener('scroll', save, { passive: true });
  return () => {
    finish();
    node.removeEventListener('scroll', save);
  };
};
