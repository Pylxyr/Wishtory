import { motionOn } from '../motion/preference';
import { answersKey } from './hand-on';
import { milliseconds } from './opens';

/**
 * For a list whose entries come and go by themselves (`opens`). One that leaves gives its room away at once and fades where it
 * stood; the others go from where they are to their new place. Call `before` ahead of a change and `after` once the page has it.
 */
export function roomFor(entries: () => HTMLElement[]) {
  let stood = new Map<HTMLElement, DOMRect>();
  const moving = new WeakMap<HTMLElement, Animation>();
  return {
    before(): void { stood = new Map(entries().map((e) => [e, e.getBoundingClientRect()])); },
    /** `slides` is off where the box around them changes with them: there they stand at their new place at once. */
    after(slides: boolean): void {
      const now = entries();
      for (const e of now) {
        const was = stood.get(e);
        if (!e.inert) e.style.cssText = ''; // wanted again before it had left
        else if (was && !e.style.position) {
          Object.assign(e.style, { position: 'fixed', zIndex: '-1', margin: '0', left: `${was.left}px`, top: `${was.top}px`, width: `${was.width}px`, height: `${was.height}px` });
          e.style.top = `${2 * was.top - e.getBoundingClientRect().top}px`; // it may have been on its way up
        }
      }
      if (!slides || !motionOn() || answersKey()) return;
      const stay = now.filter((e) => !e.inert && stood.has(e));
      for (const e of stay) moving.get(e)?.cancel(); // how far it had come is in `stood`
      const far = stay.map((e) => stood.get(e)!.top - e.getBoundingClientRect().top);
      for (const [i, e] of stay.entries()) if (Math.abs(far[i]) >= 1) {
        const tokens = getComputedStyle(e);
        moving.set(e, e.animate({ transform: [`translateY(${far[i]}px)`, 'none'] }, { duration: milliseconds(tokens.getPropertyValue('--calm')), easing: tokens.getPropertyValue('--ease-in-out') }));
      }
    }
  };
}
