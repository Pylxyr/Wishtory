/** Kept free around a popover, and between it and what it belongs to. */
const EDGE = 8, GAP = 8;
const inside = (start: number, size: number, room: number) => `${Math.max(EDGE, Math.min(start, room - size - EDGE))}px`;

/**
 * Puts a popover next to the element it belongs to: centred `below` it, `below-end` with the right edges lined up, or to
 * its `right`. It stays inside the window, and goes above when there is no room below.
 */
export function place(popover: HTMLElement, owner: HTMLElement, at: 'below' | 'below-end' | 'right'): void {
  const near = owner.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = popover; // the real size, also while it is growing into view
  const right = at === 'right' ? near.right + GAP : at === 'below-end' ? near.right - width : near.left + (near.width - width) / 2;
  const below = near.bottom + GAP + height > innerHeight - EDGE ? near.top - GAP - height : near.bottom + GAP;
  popover.style.left = inside(right, width, innerWidth);
  popover.style.top = inside(at === 'right' ? near.top + (near.height - height) / 2 : below, height, innerHeight);
}
