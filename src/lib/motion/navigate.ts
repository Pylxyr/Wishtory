import { tick } from 'svelte';
import { motionOn } from './preference';

/** What kind of move it is; `styles/transitions.css` animates each its own way, and each game in its own style. */
export type Move = 'game' | 'forward' | 'back';

let newest: ViewTransition | null = null;

/**
 * Makes a change to the page as a view transition, or at once where that is not possible or not wanted. Resolves when
 * the page shows the change. A move made while another one is still playing cuts that one short, so nothing has to be
 * waited for.
 */
export async function navigate(move: Move, change: () => void): Promise<void> {
  if (typeof document === 'undefined' || !document.startViewTransition || document.hidden || !motionOn()) {
    change();
    return tick();
  }
  document.documentElement.dataset.move = move;
  const transition = document.startViewTransition(async () => {
    change();
    await tick();
  });
  newest = transition;
  transition.ready.catch(() => {}); // rejects when a later move cuts it short, which is fine
  void transition.finished.finally(() => {
    if (newest === transition) delete document.documentElement.dataset.move;
  });
  await transition.updateCallbackDone;
}
