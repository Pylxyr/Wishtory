import type { SceneCall } from './types';

type Listener = (call: SceneCall) => void;
const listeners = new Set<Listener>();

/** Used by Backdrop.svelte only. */
export function listen(l: Listener): () => void {
  listeners.add(l);
  return () => listeners.delete(l);
}

/** The moments the page can ask of the backdrop. Without a backdrop, or with motion off, nothing happens. */
export const scene = {
  /** A game was opened. About 0.9 s. */
  pulse() {
    for (const l of listeners) l(['pulse']);
  },
  /** Gold bursts from a point of the window, in CSS pixels as in a pointer event. About 1.6 s. */
  burst(x: number, y: number) {
    for (const l of listeners) l(['burst', x / Math.max(1, innerWidth), y / Math.max(1, innerHeight)]);
  }
};
