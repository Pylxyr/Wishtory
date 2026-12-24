import { tick } from 'svelte';

/** Puts focus on the page itself, for when what had it is gone and nothing beside it can take it. */
export const focusPage = (): void => document.getElementById('page')?.focus({ preventScroll: true });

/**
 * Gives focus back to a button once what it opened has closed. A button in a list that has closed as well cannot take it:
 * then it goes to the button that opens that list. If both are gone, the page takes it.
 */
export function giveBack(to: Element | null): void {
  const list = to?.closest('[popover]:not(:popover-open)');
  const button = list ? document.querySelector(`[popovertarget="${list.id}"]`) : to;
  if (button instanceof HTMLElement && button.isConnected) button.focus(); else focusPage();
}

/**
 * For a message that can go while focus is in it, on its cross or on a button that settles it. Focus then goes on to the
 * next message in the same place, and after the last one to the dialog it stood in or the page, instead of back to the top of
 * the window. It goes to the message and not to its cross, so that a key held down does not close one that nobody has read.
 */
export function handOn(node: HTMLElement): () => Promise<void> {
  const near = node.parentElement, place = node.closest('[data-messages]'), dialog = node.closest('dialog');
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
    if (next) next.focus({ preventScroll: true }); else if (dialog?.open) dialog.focus({ preventScroll: true }); else focusPage();
  };
}
