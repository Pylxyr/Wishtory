import type { Attachment } from 'svelte/attachments';

export interface Tip {
  text: string;
  /** The shortcut that does the same, as it is written on the keys: "Ctrl+R". */
  keys?: string;
  side: 'below' | 'right';
  /** It is news and not a description, and whoever shows it has it read out. */
  now: boolean;
  owner: HTMLElement;
}

/** The pointer rests this long before a first tooltip shows, and has this long to move onto the tooltip itself. */
const REST_MS = 400, LEAVE_MS = 120;

/** The one tooltip there is at a time. `Tooltip.svelte` draws it. */
class Tips {
  shown = $state.raw<Tip | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;

  show(tip: Tip, wait = 0): void { this.#next(tip, this.shown ? 0 : wait); } // from one button to the next there is nothing left to wait for
  hide(wait = 0): void { this.#next(null, wait); }
  /** Stays while the pointer is on the tooltip, so that it can be read enlarged or copied. */
  keep(): void { clearTimeout(this.#timer); }

  /** Always a moment later: focus also moves while Svelte is changing the page, when nothing else may change. */
  #next(tip: Tip | null, wait: number) {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.#set(tip), wait);
  }
  #set(tip: Tip | null) {
    if (tip && !tip.owner.isConnected) tip = null; // gone while the pointer was still resting on it
    this.shown?.owner.removeAttribute('aria-describedby');
    // A tooltip that only repeats the name would be read out twice.
    if (tip && !tip.now && tip.text !== tip.owner.ariaLabel) tip.owner.setAttribute('aria-describedby', 'tooltip');
    this.shown = tip;
  }
}
export const tips = new Tips();

/**
 * Gives a button a tooltip: `<button {@attach tip('Genshin Impact', { keys: 'Ctrl+1' })}>`. It shows under the pointer and
 * at once for the keyboard, and goes with Escape or a click. It is never the name of the button: that is its text or its
 * `aria-label`. An `IconButton` has one already. No text, no tooltip. With `now` it is there as soon as it is attached.
 */
export const tip = (text: string | null | undefined, { keys, side = 'below', now = false }: { keys?: string; side?: Tip['side']; now?: boolean } = {}): Attachment<HTMLElement> => (owner) => {
  if (!text) return;
  const mine: Tip = { text, keys, side, now, owner };
  if (keys) owner.setAttribute('aria-keyshortcuts', keys.replace('Ctrl', 'Control'));
  const on = {
    pointerenter: (e: PointerEvent) => { if (e.pointerType !== 'touch') tips.show(mine, REST_MS); },
    pointerleave: () => tips.hide(LEAVE_MS),
    focus: () => { if (owner.matches(':focus-visible')) tips.show(mine); },
    blur: () => tips.hide(),
    click: () => tips.hide()
  };
  for (const [name, run] of Object.entries(on)) owner.addEventListener(name, run as EventListener);
  if (now) tips.show(mine);
  return () => {
    for (const [name, run] of Object.entries(on)) owner.removeEventListener(name, run as EventListener);
    if (tips.shown?.owner === owner) tips.hide();
  };
};
