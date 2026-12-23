import { rem } from '../state/rem';

/**
 * Puts a popover next to the element it belongs to: centred `below` it, `below-end` with the right edges lined up, or to
 * its `right`. It stays inside the window, and goes above when there is no room below.
 */
export function place(popover: HTMLElement, owner: HTMLElement, at: 'below' | 'below-end' | 'right'): void {
  const near = owner.getBoundingClientRect(), free = rem.px / 2; // kept clear around the popover, and between the two
  const inside = (start: number, size: number, room: number) => `${Math.max(free, Math.min(start, room - size - free))}px`;
  const { offsetWidth: width, offsetHeight: height } = popover; // the real size, also while it is growing into view
  const right = at === 'right' ? near.right + free : at === 'below-end' ? near.right - width : near.left + (near.width - width) / 2;
  const below = near.bottom + free + height > innerHeight - free ? near.top - free - height : near.bottom + free;
  popover.style.left = inside(right, width, innerWidth);
  popover.style.top = inside(at === 'right' ? near.top + (near.height - height) / 2 : below, height, innerHeight);
}
