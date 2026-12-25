import { rem } from '../../lib/state';

/**
 * Tells the size of an element in `rem`: before it is painted for the first time, and whenever it changes. The browser says it after
 * it has laid the page out by itself. To ask while the page is being built would make it do that twice, and a change of game
 * would miss a frame for it.
 */
export const sized = (tell: (width: number, height: number) => void) => (node: HTMLElement): (() => void) => {
  const observer = new ResizeObserver(([{ contentRect: { width, height } }]) => tell(width / rem.px, height / rem.px));
  observer.observe(node);
  return () => observer.disconnect();
};
