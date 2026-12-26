import { tick } from 'svelte';

/**
 * Whether the last thing somebody did was with a key. Focus that is moved after a click shows no ring, so nobody knows where
 * it went: it must not land on something the next key would press or keep waiting.
 */
let byKey = true, keyAt = -Infinity;
/** The root says it too, for what the style sheets move: `:root.by-key`. */
const said = (key: boolean) => { byKey = key; globalThis.document?.documentElement.classList.toggle('by-key', key); };
globalThis.addEventListener?.('keydown', () => { keyAt = performance.now(); said(true); }, true);
globalThis.addEventListener?.('pointerdown', () => said(false), true);
export const lastByKey = (): boolean => byKey;
/** Whether what happens now is the answer to a key. It is there at once then: nothing moves or fades. What comes a second later is news. */
export const answersKey = (): boolean => byKey && performance.now() - keyAt < 1000;

/** The field somebody was in last, of each dialog that is open. */
export const fieldOf = new WeakMap<HTMLDialogElement, HTMLElement>();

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
 * For a message that can go while focus is in it, on its cross or on a button that settles it. Focus then goes on, instead of
 * back to the top of the window: to the next message in the same place, and after the last one back to the field of the dialog
 * it stood in, or to the page. It goes to the message and not to its cross, so that a key held down does not close one that
 * nobody has read. After a click it leaves the other messages alone.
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
    const next = byKey && [near, place].map((e) => e?.querySelector<HTMLElement>('[data-message]')).find((e) => e?.checkVisibility());
    if (next) return next.focus({ preventScroll: true });
    if (!dialog?.open) return focusPage();
    const field = fieldOf.get(dialog);
    field?.focus();
    if (!field?.matches(':focus-visible')) dialog.focus({ preventScroll: true });
  };
}
