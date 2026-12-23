import type { Attachment } from 'svelte/attachments';
import { groupDigits } from '../domain/format';
import { motionOn } from './preference';

interface Options { digits?: number; ms?: number }

/**
 * Counts a number up from zero when it appears, and from the old value when it changes:
 * `<b {@attach countUp(() => pool.pity)}></b>`. The element must be otherwise empty.
 */
export const countUp = (value: () => number, { digits = 0, ms = 700 }: Options = {}): Attachment<HTMLElement> => (node) => {
  let shown = 0;
  const show = (v: number) => {
    shown = v;
    node.textContent = digits ? v.toFixed(digits) : groupDigits(Math.round(v));
  };
  $effect(() => {
    const from = shown, to = value();
    if (!motionOn() || from === to) return show(to);
    let frame = 0, begin = 0;
    const step = (now: number) => {
      begin ||= now;
      const k = Math.min(1, (now - begin) / ms);
      show(from + (to - from) * (1 - (1 - k) ** 3));
      if (k < 1) frame = requestAnimationFrame(step);
    };
    show(from);
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  });
};
