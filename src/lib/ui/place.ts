import { rem } from '../state/rem';

const within = (value: number, least: number, most: number) => Math.max(least, Math.min(value, most));

/** Says where a popover opens from: the middle of its button, or as near to that as it reaches. The styles move it from there. */
export function opensFrom(popover: HTMLElement, owner: HTMLElement, at: { left: number; top: number; width: number; height: number }): void {
  const near = owner.getBoundingClientRect();
  popover.style.setProperty('--from-x', `${within(near.left + near.width / 2 - at.left, 0, at.width)}px`);
  popover.style.setProperty('--from-y', `${within(near.top + near.height / 2 - at.top, 0, at.height)}px`);
}

/**
 * Puts a popover next to the element it belongs to: centred `below` it, `below-end` with the right edges lined up, or to
 * its `right`. It stays inside the window, and goes above when there is no room below. Called before the popover is shown, so
 * that nobody sees it anywhere else, and again when something has moved.
 */
export function place(popover: HTMLElement, owner: HTMLElement, at: 'below' | 'below-end' | 'right'): void {
  const near = owner.getBoundingClientRect(), free = rem.px / 2; // kept clear around the popover, and between the two
  const inside = (start: number, size: number, room: number) => Math.max(free, Math.min(start, room - size - free));
  const closed = !popover.checkVisibility(); // one that is on its way out is still there to be measured
  if (closed) Object.assign(popover.style, { display: 'block', visibility: 'hidden', transition: 'none' });
  const { offsetWidth: width, offsetHeight: height } = popover; // the real size, also while it is growing into view
  const right = at === 'right' ? near.right + free : at === 'below-end' ? near.right - width : near.left + (near.width - width) / 2;
  const below = near.bottom + free + height > innerHeight - free ? near.top - free - height : near.bottom + free;
  const left = inside(right, width, innerWidth), top = inside(at === 'right' ? near.top + (near.height - height) / 2 : below, height, innerHeight);
  Object.assign(popover.style, { left: `${left}px`, top: `${top}px` });
  opensFrom(popover, owner, { left, top, width, height });
  if (!closed) return;
  Object.assign(popover.style, { display: '', visibility: '' });
  void popover.offsetWidth; // the browser has to see it closed again, or it would not begin at the beginning
  popover.style.transition = '';
}
