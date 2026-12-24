import { tick } from 'svelte';

/** Puts focus on the page itself, for when what had it is gone and nothing beside it can take it. */
export const focusPage = (): void => document.getElementById('page')?.focus({ preventScroll: true });

/**
 * For a message that can go while focus is in it, on its cross or on a button that settles it. Focus then goes on to the
 * next message in the same place, and to the page after the last one, instead of back to the top of the window. It goes to
 * the message and not to its cross, so that a key held down does not close one that nobody has read.
 */
export function handOn(node: HTMLElement): () => Promise<void> {
  const near = node.parentElement, place = node.closest('[data-messages]');
  let inside = false;
  const came = () => { inside = true; };
  // When a focused element is removed, one browser says that focus has left it and another does not. Both mean the same here.
  const left = () => queueMicrotask(() => { if (node.isConnected) inside = node.contains(document.activeElement); });
  node.addEventListener('focusin', came);
  node.addEventListener('focusout', left);
  return async () => {
    if (!inside) return;
    await tick(); // the next message may only be drawn now
    if (document.activeElement && document.activeElement !== document.body) return;
    const next = [near, place].map((e) => e?.querySelector<HTMLElement>('[data-message]')).find((e) => e?.checkVisibility());
    if (next) next.focus({ preventScroll: true }); else focusPage();
  };
}
