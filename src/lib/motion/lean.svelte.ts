import { createContext } from 'svelte';
import type { Attachment } from 'svelte/attachments';
import { Spring } from 'svelte/motion';
import { motionOn } from './preference';

/** Where the pointer is, from -1 to 1 across the window. */
interface Lean { x: number; y: number }
const STILL: Lean = { x: 0, y: 0 };
const [leanOf, setLean, hasLean] = createContext<Spring<Lean>>();

/**
 * For a page, while it is set up: what `leans` on it follows the pointer, and rests when it has arrived or nothing may move.
 * Each writes where it stands on itself. A CSS variable on the page would do with less, but all that stands below inherits it,
 * and the browser would work out the styles of the whole page for every move.
 */
export function followPointer(): void {
  const lean = setLean(new Spring(STILL, { stiffness: 0.044, damping: 0.335 })); // half a second, and it overshoots by very little
  $effect(() => {
    if (!motionOn()) { void lean.set(STILL, { instant: true }); return; }
    const follow = ({ pointerType, clientX, clientY }: PointerEvent) => {
      if (pointerType === 'mouse') lean.target = { x: (clientX / innerWidth) * 2 - 1, y: (clientY / innerHeight) * 2 - 1 };
    };
    const rest = () => { lean.target = STILL; };
    addEventListener('pointermove', follow, { passive: true });
    document.addEventListener('pointerleave', rest);
    return () => { removeEventListener('pointermove', follow); document.removeEventListener('pointerleave', rest); };
  });
}

/** Set on something that leans toward the pointer, by so many px at the edge of the window; away from it if that is below 0. `from` is where it stands. */
export function leans(far: number, from = '0px'): Attachment<HTMLElement> | undefined {
  if (!hasLean()) return undefined; // on other pages the same picture keeps still
  const lean = leanOf();
  return (node) => {
    $effect(() => {
      const { x, y } = lean.current;
      node.style.translate = x || y ? `calc(${from} + ${x * far}px) ${y * far}px` : '';
    });
  };
}
