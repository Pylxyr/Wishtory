import { tick } from 'svelte';
import { LEAVES } from './opens';

/**
 * Whether the last thing somebody did was with a key. Focus that is moved after a click shows no ring, so nobody knows where
 * it went: it must not land on something the next key would press or keep waiting.
 */
let byKey = true, keyAt = -Infinity, forgets: ReturnType<typeof setTimeout>;
/** What happens within this time is the answer to a key. What comes later is news. */
const ANSWER_MS = 1000;
const answered = (key: boolean) => globalThis.document?.documentElement.classList.toggle('by-key', key);
globalThis.addEventListener?.('keydown', () => {
  byKey = true;
  keyAt = performance.now();
  clearTimeout(forgets);
  answered(true);
  forgets = setTimeout(answered, ANSWER_MS, false);
}, true);
globalThis.addEventListener?.('pointerdown', () => { byKey = false; answered(false); }, true);
export const lastByKey = (): boolean => byKey;
/** Whether what happens now is the answer to a key. It is there at once then: nothing moves or fades. The style sheets ask `:root.by-key`. */
export const answersKey = (): boolean => byKey && performance.now() - keyAt < ANSWER_MS;

/** What a click presses: the words beside a box press the box. */
function pressedBy({ target }: Event): Element | null {
  const at = target instanceof Element ? target.closest('button, a, input, select, textarea, label') ?? target : null;
  return at instanceof HTMLLabelElement ? at.control ?? at : at;
}
let firstOn: Element | null = null;
globalThis.addEventListener?.('click', (e) => { if (e.detail < 2) firstOn = pressedBy(e); }, true);
/**
 * Whether a click was meant for what it lands on. The second one of a double click was not, when the first one has brought
 * something else under the pointer: the next message, a dialog, or a button of it that has moved.
 */
export const aimed = (click: MouseEvent): boolean => click.detail < 2 || pressedBy(click) === firstOn;

/** The field somebody was in last, of each dialog that is open. */
export const fieldOf = new WeakMap<HTMLDialogElement, HTMLElement>();

/** Puts focus on the page itself, for when what had it is gone and nothing beside it can take it. */
export const focusPage = (): void => document.getElementById('page')?.focus({ preventScroll: true });

/**
 * For what takes its own place away, a key that opens another game or page and a button in a page that opens another one: focus
 * that was in the page is in the new one afterwards, on what says there that it takes it (`data-takes-focus`), otherwise on the
 * page itself. What is drawn later than its page takes it when it comes, if the focus still rests on the page and nobody has
 * pressed anything since. The rail and the tabs stay, and keep the focus: they have no use for this.
 */
export async function carryFocus(open: () => Promise<unknown>): Promise<void> {
  const within = document.getElementById('page')?.contains(document.activeElement);
  const pressed = new AbortController();
  // A key that is still held down says so again and again, which is no new press.
  const press = (e: Event) => { if (!(e instanceof KeyboardEvent && e.repeat)) pressed.abort(); };
  if (within) for (const type of ['keydown', 'pointerdown']) addEventListener(type, press, { capture: true, signal: pressed.signal });
  await open();
  const page = document.getElementById('page');
  // Where nothing was opened the focus is where it was, and a page that has a field for it has put it there.
  if (!within || !page || document.activeElement !== document.body) return pressed.abort();
  focusPage();
  if (pressed.signal.aborted) return;
  const take = () => {
    const taker = page.querySelector<HTMLElement>('[data-takes-focus]');
    if (!taker) return;
    if (document.activeElement === page) taker.focus({ preventScroll: true });
    pressed.abort();
  };
  const drawn = new MutationObserver(take);
  pressed.signal.addEventListener('abort', () => drawn.disconnect());
  drawn.observe(page, { childList: true, subtree: true });
  take();
}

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
  const on = async () => {
    if (!inside) return;
    inside = false;
    await tick(); // the next message may only be drawn now
    const now = document.activeElement; // still in this one, as long as it can be seen
    if (now && now !== document.body && !node.contains(now)) return;
    const next = byKey && [near, place].map((e) => e?.querySelector<HTMLElement>('[data-message]:not([inert])')).find((e) => e?.checkVisibility());
    if (next) return next.focus({ preventScroll: true });
    if (!dialog?.open) return focusPage();
    const field = fieldOf.get(dialog);
    field?.focus();
    if (!field?.matches(':focus-visible')) dialog.focus({ preventScroll: true });
  };
  const leaves = ({ target }: Event) => { if (target instanceof Node && target.contains(node)) void on(); }; // or the list it stands in
  document.addEventListener(LEAVES, leaves, true);
  return () => {
    document.removeEventListener(LEAVES, leaves, true);
    return on();
  };
}
