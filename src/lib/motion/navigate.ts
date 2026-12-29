import { tick } from 'svelte';
import { answersKey } from '../ui/hand-on';
import { motionOn } from './preference';

/** What kind of move it is; `styles/transitions.css` animates each its own way, and each game in its own style. */
export type Move = 'game' | 'forward' | 'back';

/** The browser first takes a picture of the old page. Where that takes longer than this, the change is made without it. */
const PATIENCE_MS = 250;

let newest: ViewTransition | null = null;

/**
 * Makes a change to the page as a view transition, or at once where that is not possible or not wanted: what a key does
 * happens without movement. Resolves when
 * the page shows the change. A move made while another one is still playing cuts that one short, so nothing has to be
 * waited for.
 */
export async function navigate(change: () => void, move: Move = 'forward'): Promise<void> {
  if (typeof document === 'undefined' || !document.startViewTransition || document.hidden || !motionOn() || answersKey()) {
    change();
    return tick();
  }
  document.documentElement.dataset.move = move;
  const late = setTimeout(() => transition.skipTransition(), PATIENCE_MS);
  const transition = document.startViewTransition(async () => {
    clearTimeout(late);
    change();
    await tick();
  });
  newest = transition;
  transition.ready.catch(() => {}); // rejects when it is skipped or a later move cuts it short, which is fine
  void transition.finished.finally(() => {
    if (newest === transition) delete document.documentElement.dataset.move;
  });
  await transition.updateCallbackDone;
}
